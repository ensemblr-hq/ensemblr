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
    final_waits: u8,
    due: Instant,
}

/// Native child cursors; empty when native subagents are disabled.
#[derive(Debug)]
pub(super) struct Children {
    enabled: bool,
    polls: HashMap<String, Poll>,
}

impl Children {
    /// Creates polling state controlled by `enabled`.
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            polls: HashMap::new(),
        }
    }
    /// Returns the next deadline, or none when no child runs.
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.polls.values().map(|poll| poll.due).min()
    }
    /// Registers children exposed by the translator after notifications are processed.
    fn sync(&mut self, children: &[crate::translate::Child]) {
        if !self.enabled {
            return;
        }
        self.polls
            .retain(|id, _| children.iter().any(|child| &child.subagent_id == id));
        for child in children {
            self.polls
                .entry(child.subagent_id.clone())
                .or_insert_with(|| Poll {
                    cursor: None,
                    empty: 0,
                    failures: 0,
                    final_waits: 0,
                    due: Instant::now() + Duration::from_secs(2),
                });
            if child.result_ready
                && let Some(poll) = self.polls.get_mut(&child.subagent_id)
            {
                poll.due = Instant::now();
            }
        }
    }
}

impl MuseSession {
    /// Updates child deadlines from the translator's known running children.
    pub(super) fn sync_children(&mut self) {
        let children = self.translator.children();
        if !self.children.enabled {
            for child in children.iter().filter(|child| child.result_ready) {
                self.ready
                    .extend(self.translator.child_ended(&child.subagent_id));
            }
        }
        self.children.sync(&children);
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

    /// Ends child `id` after bounded failures, reporting missing results as a failure.
    fn end_unreadable_child(&mut self, id: &str) {
        if !self.child_results.contains(id) {
            let events = self.translator.notification("item/completed", &json!({"sessionId":self.id.to_string(),"item":{"kind":"subagentResult","subagentId":id,"resultStatus":"failed","text":"Child result unavailable after the final read deadline"}}));
            self.ready.extend(events);
        }
        self.ready.extend(self.translator.child_ended(id));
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
                    self.end_unreadable_child(&child.subagent_id);
                    self.children.polls.remove(&child.subagent_id);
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
        if child.result_ready && reply.get("nextCursor").is_none_or(Value::is_null) {
            if !self.child_results.contains(&child.subagent_id) {
                poll.final_waits = poll.final_waits.saturating_add(1);
                if poll.final_waits < 3 {
                    return;
                }
                self.end_unreadable_child(&child.subagent_id);
            }
            self.ready
                .extend(self.translator.child_ended(&child.subagent_id));
            self.children.polls.remove(&child.subagent_id);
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
