//! Cursor-based polling only while native child work is running.

use super::{MuseSession, REQUEST_TIMEOUT};
use ensemblr_harness::SessionError;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::Duration;
use tokio::time::Instant;

/// Returns the numeric suffix of a Muse view cursor, never comparing it lexically.
pub(super) fn cursor_sequence(cursor: &str) -> Option<u64> {
    cursor.rsplit(':').next()?.parse().ok()
}

/// A child's next page and adaptive polling interval.
#[derive(Debug)]
struct Poll {
    cursor: Option<String>,
    empty: u8,
    failures: u8,
    ready: bool,
    drained: bool,
    idle_since: Option<Instant>,
    grace: Duration,
    due: Instant,
}

/// Native child cursors; empty when native subagents are disabled.
#[derive(Debug)]
pub(super) struct Children {
    enabled: bool,
    busy: bool,
    polls: HashMap<String, Poll>,
}

impl Children {
    /// Creates polling state controlled by `enabled`.
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            busy: false,
            polls: HashMap::new(),
        }
    }
    /// Returns the next deadline, or none when no child runs.
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.polls
            .values()
            .filter_map(|poll| {
                if poll.drained {
                    poll.idle_since.map(|since| since + poll.grace)
                } else {
                    Some(poll.due)
                }
            })
            .min()
    }
    /// Pauses outcome grace while `busy`, preserving the remaining idle duration.
    fn set_busy(&mut self, busy: bool) {
        self.busy = busy;
        for poll in self.polls.values_mut() {
            if busy {
                if let Some(since) = poll.idle_since.take() {
                    poll.grace = poll.grace.saturating_sub(since.elapsed());
                }
            } else if poll.drained && poll.ready && poll.idle_since.is_none() {
                poll.idle_since = Some(Instant::now());
            }
        }
    }

    /// Settles the read of child `id` and starts grace only while the parent is idle.
    fn drained(&mut self, id: &str) {
        if let Some(poll) = self.polls.get_mut(id) {
            poll.drained = true;
            if !self.busy {
                poll.idle_since = Some(Instant::now());
            }
        }
    }

    /// Registers children exposed by the translator after notifications are processed.
    fn sync(&mut self, children: &[crate::translate::Child]) {
        self.polls
            .retain(|id, _| children.iter().any(|child| &child.subagent_id == id));
        for child in children {
            self.polls
                .entry(child.subagent_id.clone())
                .or_insert_with(|| Poll {
                    cursor: None,
                    empty: 0,
                    failures: 0,
                    ready: false,
                    drained: !self.enabled || child.session_id.is_empty(),
                    idle_since: None,
                    grace: Duration::from_secs(5),
                    due: Instant::now() + Duration::from_secs(2),
                });
            if let Some(poll) = self.polls.get_mut(&child.subagent_id) {
                if child.result_ready && !poll.ready {
                    poll.ready = true;
                    poll.failures = 0;
                    if !poll.drained {
                        poll.due = Instant::now();
                    }
                }
                if poll.drained && child.result_ready && !self.busy && poll.idle_since.is_none() {
                    poll.idle_since = Some(Instant::now());
                }
            }
        }
    }
}

impl MuseSession {
    /// Updates child deadlines from the translator's known running children.
    pub(super) fn sync_children(&mut self) {
        let children = self.translator.children();
        for child in children.iter().filter(|child| {
            child.result_ready && (!self.children.enabled || child.session_id.is_empty())
        }) {
            self.ready
                .extend(self.translator.child_ended(&child.subagent_id));
        }
        self.children.set_busy(
            self.turn.is_some()
                || self.turn_reply.is_some()
                || self.compact.is_some()
                || !self.queued.is_empty()
                || self.translator.turn_id().is_some(),
        );
        self.children.sync(&self.translator.children());
    }

    /// Schedules one due child page without awaiting it; replies survive cancelled event polls.
    pub(super) fn poll_children(&mut self) {
        if self.page_reply.is_some() {
            return;
        }
        for child in self.translator.children() {
            let Some(poll) = self.children.polls.get_mut(&child.subagent_id) else {
                continue;
            };
            if poll.drained {
                if poll
                    .idle_since
                    .is_some_and(|since| Instant::now() >= since + poll.grace)
                {
                    self.ready
                        .extend(self.translator.child_unavailable(&child.subagent_id));
                    self.children.polls.remove(&child.subagent_id);
                }
                continue;
            }
            if poll.due > Instant::now() {
                continue;
            }
            poll.due = Instant::now() + Duration::from_secs(5);
            let params = match &poll.cursor {
                Some(cursor) => json!({"sessionId":child.session_id,"cursor":cursor,"limit":1000}),
                None => json!({"sessionId":child.session_id,"limit":1000}),
            };
            match self.request("view/page", params, REQUEST_TIMEOUT) {
                Ok(reply) => self.page_reply = Some(Box::pin(async move { (child, reply.await) })),
                Err(error) => self.finish_page(&child, Err(error)),
            }
            break;
        }
    }

    /// Applies a child page `result`, retaining the last observed cursor and bounded failure retries.
    pub(super) fn finish_page(
        &mut self,
        child: &crate::translate::Child,
        result: Result<Value, SessionError>,
    ) {
        let Some(poll) = self.children.polls.get_mut(&child.subagent_id) else {
            return;
        };
        let reply = match result {
            Ok(reply) => {
                poll.failures = 0;
                reply
            }
            Err(error) => {
                tracing::warn!(%error, "Muse child page failed");
                poll.failures = poll.failures.saturating_add(1);
                poll.due = Instant::now() + Duration::from_secs(5);
                if child.result_ready && poll.failures >= 3 {
                    self.ready
                        .extend(self.translator.child_ended(&child.subagent_id));
                    self.children.drained(&child.subagent_id);
                }
                return;
            }
        };
        let events = reply
            .get("events")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        poll.cursor = reply
            .get("nextCursor")
            .filter(|cursor| !cursor.is_null())
            .or_else(|| {
                events
                    .last()
                    .and_then(|event| event.pointer("/params/viewCursor"))
            })
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| poll.cursor.clone());
        poll.empty = if events.is_empty() {
            poll.empty.saturating_add(1)
        } else {
            0
        };
        poll.due = Instant::now() + Duration::from_secs(if poll.empty >= 3 { 5 } else { 2 });
        for event in &events {
            if event.get("method").and_then(Value::as_str) == Some("item/completed")
                && let Some(item) = event.pointer("/params/item")
            {
                self.ready
                    .extend(self.translator.child_item(&child.subagent_id, item));
            }
        }
        if !child.result_ready {
            if let Some(poll) = self.children.polls.get_mut(&child.subagent_id)
                && poll.ready
            {
                poll.due = Instant::now();
            }
            return;
        }
        if child.result_ready {
            if reply
                .get("nextCursor")
                .is_some_and(|cursor| !cursor.is_null())
            {
                if let Some(poll) = self.children.polls.get_mut(&child.subagent_id) {
                    poll.due = Instant::now();
                }
            } else {
                self.ready
                    .extend(self.translator.child_ended(&child.subagent_id));
                self.children.drained(&child.subagent_id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn polling_is_absent_without_running_native_children() {
        let children = Children::new(true);
        assert_eq!(children.deadline(), None);
        let mut disabled = Children::new(false);
        disabled.sync(&[crate::translate::Child {
            subagent_id: "child".into(),
            session_id: "session".into(),
            result_ready: false,
        }]);
        assert_eq!(disabled.deadline(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn running_child_gets_two_second_deadline_and_result_ready_is_due_now() {
        let mut children = Children::new(true);
        let child = crate::translate::Child {
            subagent_id: "child".into(),
            session_id: "session".into(),
            result_ready: false,
        };
        children.sync(std::slice::from_ref(&child));
        assert_eq!(
            children.deadline(),
            Some(Instant::now() + Duration::from_secs(2))
        );
        children.sync(&[crate::translate::Child {
            result_ready: true,
            ..child
        }]);
        assert_eq!(children.deadline(), Some(Instant::now()));
    }
}

#[cfg(test)]
mod completion_tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn repeated_ready_preserves_retry_deadline() {
        let mut children = Children::new(true);
        let child = crate::translate::Child {
            subagent_id: "a".into(),
            session_id: "s".into(),
            result_ready: true,
        };
        children.sync(std::slice::from_ref(&child));
        let retry = Instant::now() + Duration::from_secs(5);
        children.polls.get_mut("a").unwrap().due = retry;
        children.sync(std::slice::from_ref(&child));
        assert_eq!(children.deadline(), Some(retry));
    }
    #[tokio::test(start_paused = true)]
    async fn grace_counts_idle_time_and_suspends_for_sixty_seconds_of_parent_work() {
        let mut children = Children::new(true);
        let child = crate::translate::Child {
            subagent_id: "a".into(),
            session_id: "s".into(),
            result_ready: true,
        };
        children.sync(std::slice::from_ref(&child));
        children.drained("a");
        tokio::time::advance(Duration::from_secs(2)).await;
        children.set_busy(true);
        assert_eq!(children.deadline(), None);
        tokio::time::advance(Duration::from_secs(60)).await;
        children.sync(std::slice::from_ref(&child));
        assert_eq!(children.deadline(), None);
        children.set_busy(false);
        assert_eq!(
            children.deadline(),
            Some(Instant::now() + Duration::from_secs(3))
        );
        children.sync(std::slice::from_ref(&child));
        assert_eq!(
            children.deadline(),
            Some(Instant::now() + Duration::from_secs(3))
        );
    }
    #[tokio::test]
    async fn final_drain_follows_cursors_and_read_errors_keep_their_retry_deadlines() {
        let (process, stdout) = super::super::tests::process().await;
        let launched = super::super::launch::Launched {
            stdin: process.line_sender().unwrap(),
            process,
            stdout,
            gate: crate::gate::Gate::default(),
            next_id: 1,
            unread: Vec::new(),
            user_data_home: None,
        };
        let mut session = MuseSession::launched(
            launched,
            &ensemblr_harness::SpawnSettings::new("/work/notes"),
            super::super::fresh_id(),
        );
        session.children = Children::new(true);
        session.translator.notification("item/completed", &json!({"item":{"itemId":"spawn", "kind":"toolCall", "tool":"subagent_spawn", "args":"{}", "visibleOutput":r#"{"subagent_id":"a"}"#}}));
        session.translator.notification("item/updated", &json!({"item":{"itemId":"task", "kind":"subagent", "subagentId":"a", "childSessionId":"s", "controlStatus":"running"}}));
        session.sync_children();
        let before_ready = session.translator.children().remove(0);
        let ready = json!({"item":{"itemId":"task", "kind":"subagent", "subagentId":"a", "childSessionId":"s", "controlStatus":"resultReady"}});
        session.translator.notification("item/updated", &ready);
        session.sync_children();
        session.finish_page(&before_ready, Ok(json!({"events":[], "nextCursor":null})));
        assert!(!session.children.polls["a"].drained);
        let child = session.translator.children().remove(0);
        session.finish_page(&child, Ok(json!({"events":[], "nextCursor":"v18:s:20"})));
        assert_eq!(
            session.children.polls["a"].cursor.as_deref(),
            Some("v18:s:20")
        );
        assert!(!session.children.polls["a"].drained);
        for attempt in 1..=3 {
            let start = Instant::now();
            session.finish_page(&child, Err(SessionError::Refused("read failed".into())));
            let due = session.children.polls["a"].due;
            assert!(due >= start + Duration::from_secs(5));
            session.translator.notification("item/updated", &ready);
            session.sync_children();
            assert_eq!(session.children.polls["a"].due, due);
            assert_eq!(session.children.polls["a"].drained, attempt == 3);
        }
        assert!(session.ready.is_empty());
        session.children.polls.get_mut("a").unwrap().grace = Duration::ZERO;
        session.poll_children();
        assert!(
            matches!(session.ready.pop_front(), Some(ensemblr_harness::Event::Background(ensemblr_harness::Background::Ended(task))) if task.outcome == ensemblr_harness::BackgroundOutcome::Failed)
        );
        assert!(session.ready.is_empty());
        assert_eq!(session.children.deadline(), None);
        ensemblr_harness::Session::stop(&mut session).await.unwrap();
    }

    #[tokio::test]
    async fn a_ready_child_without_a_session_expires_without_a_page_request() {
        for enabled in [true, false] {
            let (process, stdout) = super::super::tests::process().await;
            let launched = super::super::launch::Launched {
                stdin: process.line_sender().unwrap(),
                process,
                stdout,
                gate: crate::gate::Gate::default(),
                next_id: 1,
                unread: Vec::new(),
                user_data_home: None,
            };
            let mut session = MuseSession::launched(
                launched,
                &ensemblr_harness::SpawnSettings::new("/work/notes"),
                super::super::fresh_id(),
            );
            session.children = Children::new(enabled);
            session.translator.notification(
                "item/completed",
                &json!({"item":{
                    "itemId":"spawn", "kind":"toolCall", "tool":"subagent_spawn",
                    "args":"{}", "visibleOutput":r#"{"subagent_id":"a"}"#,
                }}),
            );
            session.translator.notification(
                "item/updated",
                &json!({"item":{
                    "itemId":"task", "kind":"subagent", "subagentId":"a",
                    "controlStatus":"running",
                }}),
            );
            assert_eq!(session.translator.children().len(), 0);
            session.translator.notification(
                "item/updated",
                &json!({"item":{
                    "itemId":"task", "kind":"subagent", "subagentId":"a",
                    "controlStatus":"resultReady",
                }}),
            );
            let start = Instant::now();
            session.sync_children();
            assert!(session.children.polls["a"].drained);
            assert!(session.children.deadline().unwrap() >= start + Duration::from_secs(5));
            session.poll_children();
            assert!(session.page_reply.is_none());
            assert_eq!(session.next_id, 1);
            session.children.polls.get_mut("a").unwrap().grace = Duration::ZERO;
            session.poll_children();
            assert!(
                matches!(session.ready.pop_front(), Some(ensemblr_harness::Event::Background(ensemblr_harness::Background::Ended(task))) if task.outcome == ensemblr_harness::BackgroundOutcome::Failed)
            );
            assert!(session.ready.is_empty());
            session.sync_children();
            session.poll_children();
            assert_eq!(session.children.deadline(), None);
            assert!(session.page_reply.is_none());
            assert_eq!(session.next_id, 1);
            ensemblr_harness::Session::stop(&mut session).await.unwrap();
        }
    }
}
