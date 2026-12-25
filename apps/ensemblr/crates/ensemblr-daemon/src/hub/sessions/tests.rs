//! The Session feeds: merging, bounds, resyncs, the summary's last line
//! and the watcher's frames under paused time.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use ensemblr_core::plan::{PlanRecord, PlanState};
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq, TurnFailure};
use ensemblr_core::{HarnessId, SessionId, SessionRecord};
use ensemblr_protocol::{
    LiveKind, QueuedMessage, ServerFrame, SessionChange, SessionState, SessionView, Update,
};
use tokio::sync::mpsc;

use super::{Flushed, Pending, SessionFeed, deliver, recorded_state};
use crate::hub::Hub;
use crate::hub::tests::{subscriber, workspace_id};
use crate::state::lock;

fn session() -> SessionId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap()
}

fn feed() -> Arc<SessionFeed> {
    Arc::new(SessionFeed::new(
        session(),
        workspace_id(1),
        SessionRecord::opened(HarnessId::Fake, Some("fake/e2e".to_owned())),
        SessionState::Running,
        false,
    ))
}

fn text(seq: u64, text: &str) -> TimelineEntry {
    TimelineEntry {
        seq: TimelineSeq(seq),
        turn: 1,
        at: 0,
        parent_call: None,
        kind: EntryKind::Text {
            text: text.to_owned(),
            incomplete: false,
        },
    }
}

/// Drains `received` into updates, panicking if the feed yields a response or terminal frame.
fn updates(received: &mut mpsc::Receiver<ServerFrame>) -> Vec<Update> {
    std::iter::from_fn(|| received.try_recv().ok())
        .map(|frame| match frame {
            ServerFrame::Update { update, .. } => update,
            ServerFrame::SubscriptionEnded { .. } | ServerFrame::Response { .. } => {
                panic!("a response from a feed")
            }
        })
        .collect()
}

fn changes(update: Update) -> Vec<SessionChange> {
    match update {
        Update::SessionChanges { changes } => changes,
        other => panic!("{other:?}"),
    }
}

#[test]
fn consecutive_appends_to_one_block_merge_into_one_change() {
    let (hub, feed) = (Hub::new(), feed());
    let (subscriber, mut received) = subscriber(1, 1, 8);
    let (watcher, _) = feed.watch(subscriber);

    feed.begin(&hub, 0, LiveKind::Text);
    feed.begin(&hub, 1, LiveKind::Thinking);
    feed.append(&hub, 0, "one ");
    feed.append(&hub, 0, "two");
    feed.append(&hub, 1, "a");
    feed.entry(&hub, text(1, "one two"), Some(0), 10);
    feed.append(&hub, 1, "b");
    feed.append(&hub, 1, "c");
    assert_eq!(watcher.flush(&feed), Flushed::Sent);

    let sent = changes(updates(&mut received).remove(0));
    let appends: Vec<_> = sent
        .iter()
        .filter_map(|change| match change {
            SessionChange::Append { block, text } => Some((*block, text.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(appends, [(0, "one two"), (1, "a"), (1, "bc")]);
    assert_eq!(sent.len(), 6, "{sent:?}");
}

#[test]
fn a_summary_or_detail_change_reaches_watchers_only_when_it_changes_something() {
    let (hub, feed) = (Hub::new(), feed());
    let (subscriber, mut received) = subscriber(1, 1, 8);
    let (watcher, _) = feed.watch(subscriber);

    feed.update_summary(&hub, |summary| summary.queued = 1);
    feed.update_summary(&hub, |summary| summary.queued = 1);
    let queued = QueuedMessage {
        prompt_id: None,
        message: ensemblr_core::message::Message::text("and the tests"),
        parked: false,
    };
    feed.update_detail(|detail| detail.queue.push(queued.clone()));
    feed.update_detail(|_| {});
    assert_eq!(watcher.flush(&feed), Flushed::Sent);

    let sent = changes(updates(&mut received).remove(0));
    assert!(
        matches!(&sent[..], [SessionChange::Summary { summary }, SessionChange::Detail { detail }]
            if summary.queued == 1 && detail.queue == [queued.clone()]),
        "{sent:?}"
    );
    assert_eq!(feed.detail().queue, [queued]);
}

#[test]
fn a_watcher_never_flushed_gets_a_resync_and_holds_no_backlog() {
    let (hub, feed) = (Hub::new(), feed());
    let (subscriber, _received) = subscriber(1, 1, 8);
    let (watcher, _) = feed.watch(subscriber);
    feed.begin(&hub, 0, LiveKind::Text);
    feed.begin(&hub, 1, LiveKind::Thinking);

    // Alternating blocks, so no two appends merge.
    for n in 0..100_000 {
        feed.append(&hub, n % 2, "x");
    }

    assert!(matches!(*lock(&watcher.pending), Pending::Resync));
    let feed_text = feed.summary().last_line;
    assert_eq!(feed_text.chars().count(), ensemblr_protocol::LAST_LINE_MAX);
}

#[test]
fn a_resync_and_the_changes_after_it_neither_repeat_nor_lose_text() {
    let (hub, feed) = (Hub::new(), feed());
    // Room for one frame: the second finds the queue full.
    let (subscriber, mut received) = subscriber(1, 1, 1);
    let (watcher, start) = feed.watch(subscriber);
    let mut seen = Folded::from(start);

    feed.begin(&hub, 0, LiveKind::Text);
    feed.append(&hub, 0, "a");
    assert_eq!(watcher.flush(&feed), Flushed::Sent);
    feed.append(&hub, 0, "b");
    assert_eq!(watcher.flush(&feed), Flushed::Behind);
    feed.append(&hub, 0, "c");
    seen.fold(updates(&mut received));
    assert_eq!(watcher.flush(&feed), Flushed::Resynced);
    feed.append(&hub, 0, "d");
    feed.entry(&hub, text(1, "abcd"), Some(0), 10);
    seen.fold(updates(&mut received));
    assert_eq!(watcher.flush(&feed), Flushed::Sent);
    seen.fold(updates(&mut received));

    assert_eq!(seen.completed, ["abcd"]);
    assert_eq!(seen.view.entries, [text(1, "abcd")]);
    assert_eq!(seen.view.live.len(), 0);
}

/// A client's view, folded from what it received.
struct Folded {
    view: SessionView,
    /// The text of each live block an entry completed.
    completed: Vec<String>,
}

impl From<SessionView> for Folded {
    fn from(view: SessionView) -> Self {
        Self {
            view,
            completed: Vec::new(),
        }
    }
}

impl Folded {
    fn fold(&mut self, updates: Vec<Update>) {
        for update in updates {
            match update {
                Update::SessionResync { view } => self.view = *view,
                Update::SessionChanges { changes } => {
                    for change in changes {
                        self.change(change);
                    }
                }
                other => panic!("{other:?}"),
            }
        }
    }

    /// Applies a Session update to the simulated subscriber's view.
    fn change(&mut self, change: SessionChange) {
        let live = &mut self.view.live;
        match change {
            SessionChange::Begin { block, kind } => live.push(ensemblr_protocol::LiveBlock {
                block,
                kind,
                text: String::new(),
            }),
            SessionChange::Append { block, text } => {
                let live = live.iter_mut().find(|live| live.block == block).unwrap();
                live.text.push_str(&text);
            }
            SessionChange::Entry { entry, completes } => {
                if let Some(position) = live.iter().position(|live| Some(live.block) == completes) {
                    self.completed.push(live.remove(position).text);
                }
                self.view.entries.push(entry);
            }
            SessionChange::Summary { summary } => self.view.summary = summary,
            SessionChange::Detail { detail } => self.view.detail = *detail,
            SessionChange::Activity(activity) => self.view.detail.activity = activity,
        }
    }
}

#[test]
fn the_summary_follows_the_start_of_the_last_line_written() {
    let (hub, feed) = (Hub::new(), feed());
    feed.begin(&hub, 0, LiveKind::Text);

    feed.append(&hub, 0, "First line.\n");
    assert_eq!(feed.summary().last_line, "First line.");
    feed.append(&hub, 0, "\n  ");
    assert_eq!(feed.summary().last_line, "First line.");
    feed.append(&hub, 0, " Second");
    assert_eq!(feed.summary().last_line, "Second");
    feed.begin(
        &hub,
        1,
        LiveKind::ToolInput {
            call: "call-1".to_owned(),
            tool: "Read".to_owned(),
        },
    );
    feed.append(&hub, 1, "{\"file\"");
    assert_eq!(feed.summary().last_line, "Second");
    feed.entry(&hub, text(1, "Sealed.\n\n"), None, 10);
    assert_eq!(feed.summary().last_line, "Sealed.");
}

#[test]
fn a_summary_change_tells_the_hub_once_until_it_reads_it() {
    let hub = Hub::new();
    let feed = feed();
    hub.put_session(Arc::clone(&feed));
    let (summaries, mut received) = subscriber(1, 1, 8);
    hub.subscribe_summaries(summaries);
    feed.begin(&hub, 0, LiveKind::Text);

    for word in ["one", " two", " three"] {
        feed.append(&hub, 0, word);
    }
    feed.set_state(&hub, SessionState::Idle);
    hub.flush();

    let sent = updates(&mut received);
    let [Update::SessionsChanged { sessions }] = &sent[..] else {
        panic!("{sent:?}");
    };
    assert_eq!(sessions.len(), 1);
    assert_eq!(
        (sessions[0].state, sessions[0].last_line.as_str()),
        (SessionState::Idle, "one two three")
    );
    feed.append(&hub, 0, " four");
    hub.flush();
    assert_eq!(updates(&mut received).len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_watcher_with_nothing_pending_sleeps_without_a_timer() {
    let (hub, feed) = (Hub::new(), feed());
    let (subscriber, mut received) = subscriber(1, 1, 8);
    let (watcher, _) = feed.watch(subscriber);
    let task = tokio::spawn(deliver(Arc::clone(&watcher), Arc::clone(&feed), || {}));

    feed.begin(&hub, 0, LiveKind::Text);
    feed.append(&hub, 0, "a");
    tokio::time::sleep(Duration::from_secs(3600)).await;

    assert_eq!(updates(&mut received).len(), 1);
    assert_eq!(watcher.wakes.load(Ordering::Relaxed), 1);
    assert!(feed.unwatch(|_| true));
    tokio::time::timeout(Duration::from_secs(1), task)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test(start_paused = true)]
async fn the_first_change_after_a_quiet_spell_goes_at_once_and_the_next_a_frame_later() {
    let (hub, feed) = (Hub::new(), feed());
    let (subscriber, mut received) = subscriber(1, 1, 8);
    let (watcher, _) = feed.watch(subscriber);
    tokio::spawn(deliver(Arc::clone(&watcher), Arc::clone(&feed), || {}));
    feed.begin(&hub, 0, LiveKind::Text);
    tokio::task::yield_now().await;
    assert_eq!(updates(&mut received).len(), 1);

    feed.append(&hub, 0, "a");
    tokio::task::yield_now().await;
    assert_eq!(updates(&mut received).len(), 0);
    tokio::time::sleep(super::FRAME * 2).await;
    assert_eq!(updates(&mut received).len(), 1);
    feed.unwatch(|_| true);
}

#[test]
fn the_tail_keeps_the_latest_entries() {
    let (hub, feed) = (Hub::new(), feed());

    for seq in 1..=100 {
        feed.entry(&hub, text(seq, "x"), None, 10);
    }

    let (_watcher, view) = feed.watch(subscriber(1, 1, 1).0);
    assert_eq!(view.entries.len(), super::TAIL_ENTRIES);
    assert_eq!(view.entries[0].seq, TimelineSeq(37));
    assert!(view.earlier);
}

#[test]
fn a_streaming_tool_input_stops_growing_past_its_bound() {
    let (hub, feed) = (Hub::new(), feed());
    let kind = LiveKind::ToolInput {
        call: "call-1".to_owned(),
        tool: "Write".to_owned(),
    };
    feed.begin(&hub, 1, kind);
    let chunk = "x".repeat(64 * 1024);

    for _ in 0..64 {
        feed.append(&hub, 1, &chunk);
    }

    let (_watcher, view) = feed.watch(subscriber(1, 1, 1).0);
    let text = &view.live[0].text;
    assert!(
        text.len() < super::LIVE_INPUT_BYTES + chunk.len(),
        "{}",
        text.len()
    );
}

#[test]
fn a_released_tail_leaves_the_entries_to_the_store() {
    let (hub, feed) = (Hub::new(), feed());
    for seq in 1..=3 {
        feed.entry(&hub, text(seq, "x"), None, 10);
    }

    feed.release_tail();

    let (_watcher, view) = feed.watch(subscriber(1, 1, 1).0);
    assert_eq!(view.entries, Vec::new());
    assert!(view.earlier);
    assert_eq!(lock(&feed.feed).tail_bytes, 0);
}

#[tokio::test(start_paused = true)]
async fn a_watcher_whose_client_stays_behind_tries_ever_more_slowly() {
    let (hub, feed) = (Hub::new(), feed());
    // Room for one frame, which the first change takes.
    let (subscriber, mut received) = subscriber(1, 1, 1);
    let (watcher, _) = feed.watch(subscriber);
    tokio::spawn(deliver(Arc::clone(&watcher), Arc::clone(&feed), || {}));
    feed.begin(&hub, 0, LiveKind::Text);
    tokio::task::yield_now().await;

    feed.append(&hub, 0, "a");
    tokio::time::sleep(Duration::from_secs(2)).await;

    let wakes = watcher.wakes.load(Ordering::Relaxed);
    assert!(wakes < 20, "{wakes} tries in 2 s");
    assert_eq!(updates(&mut received).len(), 1);
    tokio::time::sleep(super::BEHIND_MAX * 2).await;
    let caught_up = updates(&mut received);
    assert!(
        matches!(&caught_up[..], [Update::SessionResync { view }] if view.live[0].text == "a"),
        "{caught_up:?}"
    );
    feed.unwatch(|_| true);
}

#[test]
fn only_the_latest_detail_stays_pending_after_what_it_reflects() {
    let (hub, feed) = (Hub::new(), feed());
    let (subscriber, mut received) = subscriber(1, 1, 8);
    let (watcher, _) = feed.watch(subscriber);
    let queued = |text: &str| QueuedMessage {
        prompt_id: None,
        message: ensemblr_core::message::Message::text(text),
        parked: false,
    };

    feed.update_detail(|detail| detail.queue.push(queued("one")));
    feed.entry(&hub, text(1, "x"), None, 10);
    feed.update_detail(|detail| detail.queue.push(queued("two")));
    feed.update_detail(|detail| {
        detail.queue.remove(0);
    });
    assert_eq!(watcher.flush(&feed), Flushed::Sent);

    let sent = changes(updates(&mut received).remove(0));
    assert!(
        matches!(&sent[..], [SessionChange::Entry { .. }, SessionChange::Detail { detail }]
            if detail.queue == [queued("two")]),
        "{sent:?}"
    );
}

#[test]
fn usage_alone_tells_the_hub_quietly_and_the_state_loudly() {
    let hub = Hub::new();
    let feed = feed();
    hub.put_session(Arc::clone(&feed));
    hub.flush();

    feed.update_summary(&hub, |summary| {
        summary.context = Some(ensemblr_protocol::ContextUsage {
            used: 83_351,
            window: 200_000,
        });
    });
    let quiet = {
        let state = hub.lock();
        (
            state.quiet.contains(&session()),
            state.loud.contains(&session()),
        )
    };
    feed.update_summary(&hub, |summary| summary.unread = 2);
    let loud = {
        let state = hub.lock();
        (
            state.quiet.contains(&session()),
            state.loud.contains(&session()),
        )
    };

    assert_eq!(quiet, (true, false));
    assert_eq!(loud, (false, true));
}

#[tokio::test(start_paused = true)]
async fn a_slow_subscriber_gets_a_gap_and_catches_up() {
    let (hub, feed) = (Hub::new(), feed());
    // Room for two frames, which the client doesn't read for a while.
    let (subscriber, mut received) = subscriber(1, 1, 2);
    let (watcher, start) = feed.watch(subscriber);
    let mut seen = Folded::from(start);
    let resyncs = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let counted = Arc::clone(&resyncs);
    tokio::spawn(deliver(
        Arc::clone(&watcher),
        Arc::clone(&feed),
        move || {
            counted.fetch_add(1, Ordering::Relaxed);
        },
    ));
    feed.begin(&hub, 0, LiveKind::Text);
    let mut written = String::new();

    for n in 0..200 {
        let word = format!("w{n} ");
        feed.append(&hub, 0, &word);
        written.push_str(&word);
        tokio::time::sleep(super::FRAME).await;
        // The client reads nothing for 150 frames, then keeps up.
        if n >= 150 {
            seen.fold(updates(&mut received));
        }
    }
    feed.entry(&hub, text(1, &written), Some(0), 10);
    tokio::time::sleep(super::BEHIND_MAX * 2).await;
    seen.fold(updates(&mut received));

    // One gap, and after it nothing repeated or lost.
    assert_eq!(resyncs.load(Ordering::Relaxed), 1);
    assert_eq!(seen.completed, [written.clone()]);
    assert_eq!(seen.view.entries, [text(1, &written)]);
    assert_eq!(seen.view.live.len(), 0);
    assert!(matches!(*lock(&watcher.pending), Pending::Clean));
    feed.unwatch(|_| true);
}

#[test]
fn a_feed_knows_a_prompt_its_actor_recorded() {
    let (hub, feed) = (Hub::new(), feed());
    let id = |n| ensemblr_core::message::PromptId::from_uuid(uuid::Uuid::from_u128(n));
    let prompt = TimelineEntry {
        kind: EntryKind::UserPrompt {
            text: "b".to_owned(),
            steered: false,
            tokens: Vec::new(),
            tray: Vec::new(),
            linked: Vec::new(),
            checkpoint: None,
            prompt_id: Some(id(2)),
            continued_by: None,
        },
        ..text(1, "")
    };

    feed.entry(&hub, prompt, None, 10);

    assert!(feed.has_prompt(id(2)));
    assert!(!feed.has_prompt(id(3)));
}

#[test]
fn a_record_sets_the_state_only_at_rest() {
    let open = SessionRecord::opened(HarnessId::Fake, None);
    let closed = SessionRecord {
        closed: true,
        ..open.clone()
    };
    let planning = SessionRecord {
        plan: Some(PlanRecord {
            path: "plans/one.md".to_owned(),
            title: "One".to_owned(),
            revision: 1,
            state: PlanState::Pending,
        }),
        ..open.clone()
    };
    let failed = SessionState::Failed {
        failure: TurnFailure::NotSignedIn,
    };
    for (now, record, then) in [
        (SessionState::Running, &open, SessionState::Running),
        (SessionState::Running, &planning, SessionState::Running),
        (SessionState::Starting, &open, SessionState::Starting),
        (failed, &open, failed),
        (failed, &closed, SessionState::Closed),
        (SessionState::Running, &closed, SessionState::Closed),
        (SessionState::Closed, &open, SessionState::Idle),
        (
            SessionState::Idle,
            &planning,
            SessionState::AwaitingPlanReview,
        ),
        (SessionState::AwaitingPlanReview, &open, SessionState::Idle),
    ] {
        assert_eq!(recorded_state(now, record), then, "{now:?} {record:?}");
    }
}
