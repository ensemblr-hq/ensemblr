//! Session feeds (phase 5; phase 6 extends them): what the daemon holds of
//! each Session for its clients, and the clients that follow one in full.
//!
//! A [`SessionFeed`] keeps a Session's summary, the tail of its timeline
//! and the blocks still being written, never its whole transcript (ADR
//! 0108). The Session's actor changes it, and each change goes to the feed's
//! [`Watcher`]s, the subscribers that follow the Session in full:
//!
//! - A watcher keeps the changes it hasn't sent yet, merging consecutive
//!   appends to one block. A publisher only locks it and adds to it; it
//!   never awaits a client.
//! - [`deliver`], one task per watcher, sends them at most once per
//!   [`FRAME`], the first change after a quiet spell at once. While nothing
//!   is pending it waits for a notification, never on a timer.
//! - A watcher whose pending changes pass [`PENDING_BYTES`] or
//!   [`PENDING_CHANGES`], or whose client's queue is full, drops them and
//!   gets one `SessionResync` instead, built under the feed's lock: it holds
//!   every change dropped, and the changes after it build on it, so nothing
//!   is sent twice or lost.
//!
//! The summary reaches every summaries subscriber through the [`Hub`], the
//! latest value: a change that alters it tells the hub once, until the hub
//! reads it again ([`SessionFeed::read_summary`]). A change of nothing but
//! the last line or the context tells it as quiet,
//! which the hub sends at most every [`super::QUIET`]; any other, such as
//! the state, goes the next frame (phase 6). A watcher's `Detail` changes
//! keep only the latest one pending.
//!
//! Locks: a feed's, then a watcher's. The hub takes a feed's under its own,
//! so a publisher never holds a feed's while it tells the hub.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_core::PermissionMode;
#[cfg(test)]
use ensemblr_core::message::PromptId;
use ensemblr_core::text_generation;
use ensemblr_core::timeline::{EntryKind, TimelineEntry};
use ensemblr_core::{SessionId, SessionRecord, WorkspaceId};
use ensemblr_protocol::{
    ActivityBrief, LAST_LINE_MAX, LiveBlock, LiveKind, LiveStatus, SessionActivity, SessionChange,
    SessionDetail, SessionState, SessionSummary, SessionView, Update,
};
use tokio::sync::Notify;
use tokio::time::{Instant, sleep_until};

use super::{FRAME, Hub};
use crate::outbox::{Delivery, Subscriber};
use crate::sessions::at_rest;
use crate::sessions::takes::Takes;
use crate::state::lock;

/// The most a watcher's pending changes may weigh before it gets a resync
/// instead.
pub(crate) const PENDING_BYTES: usize = 256 * 1024;
/// The most changes a watcher may have pending before it gets a resync
/// instead.
pub(crate) const PENDING_CHANGES: usize = 512;
/// The most entries a feed keeps; older ones are in the store (phase 8
/// pages them).
const TAIL_ENTRIES: usize = 64;
/// The most a feed's entries may weigh, as their JSON.
const TAIL_BYTES: usize = 256 * 1024;
/// The most of a tool call's input a live block shows while it streams; a
/// `Write` of a big file would otherwise grow every view of the Session.
const LIVE_INPUT_BYTES: usize = 256 * 1024;
/// What a change that carries no text counts for in a watcher's pending
/// bytes.
const CHANGE_BYTES: usize = 64;
/// The longest a watcher whose client stays behind waits between tries.
const BEHIND_MAX: Duration = Duration::from_millis(256);

/// One Session as the daemon publishes it. Shared between the hub, the
/// Session's actor and its watchers' tasks.
#[derive(Debug)]
pub(crate) struct SessionFeed {
    id: SessionId,
    workspace: WorkspaceId,
    /// Serializes editing the queue with a sender's claim.
    pub(crate) queue_claimed: Mutex<bool>,
    /// The messages taken from its queue to edit, locked after the claim.
    pub(crate) takes: Mutex<Takes>,
    feed: Mutex<Feed>,
}

#[derive(Debug)]
struct Feed {
    /// The Session's summary as it is now.
    summary: SessionSummary,
    /// What it waits on and offers, as it is now.
    detail: SessionDetail,
    /// How the hub has been told the summary changed since it last read
    /// it.
    told: Altered,
    /// The latest entries and their weight, oldest first.
    tail: VecDeque<(TimelineEntry, usize)>,
    tail_bytes: usize,
    /// Entries left the tail, or were there before the daemon started.
    earlier: bool,
    /// The blocks being written, oldest first.
    live: Vec<Live>,
    watchers: Vec<Arc<Watcher>>,
}

/// Writes into `summary` everything it takes from the Session's `record`:
/// what a new feed starts with, and what a kept one takes again each time its
/// record changes.
fn take_record(summary: &mut SessionSummary, record: &SessionRecord) {
    summary.harness = record.harness;
    summary.model.clone_from(&record.model);
    summary.thinking.clone_from(&record.thinking);
    summary.name.clone_from(&record.name);
    summary.rank.clone_from(&record.rank);
    summary.modes = record.modes;
    summary.closed_at = record.closed_at.filter(|_| record.closed);
    summary.depth = record.lineage.depth;
    summary.parent = record.lineage.parent.filter(|_| record.lineage.depth > 0);
    summary.worktree.clone_from(&record.worktree);
    summary.started_by_automation = record
        .lineage
        .automation
        .filter(|_| record.lineage.depth == 0);
}

/// The state a Session in `now` shows once its record is `record`: `Closed`
/// when it is closed; at rest ([`at_rest`]) when no actor runs a turn in it
/// (`Closed`, `Idle` or `AwaitingPlanReview`); else `now`, which is the
/// actor's.
fn recorded_state(now: SessionState, record: &SessionRecord) -> SessionState {
    if record.closed {
        return SessionState::Closed;
    }
    match now {
        SessionState::Closed | SessionState::Idle | SessionState::AwaitingPlanReview => {
            at_rest(record)
        }
        running => running,
    }
}

/// How a change altered a Session's summary, least first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Altered {
    /// Not at all.
    #[default]
    Nothing,
    /// Only its last line or context: it can wait.
    Quietly,
    /// Anything else: its state, unread count, name, queue.
    Loudly,
}

impl Altered {
    /// How `after` differs from `before`. A new field is loud unless listed as quiet.
    fn between(before: &SessionSummary, after: &SessionSummary) -> Self {
        let SessionSummary {
            id,
            workspace,
            harness,
            model,
            thinking,
            name,
            state,
            unread,
            last_line,
            queued,
            context,
            rank,
            modes,
            closed_at,
            depth,
            parent,
            worktree,
            activity,
            problem,
            continue_at,
            unresponsive_since,
            started_by_automation,
        } = after;
        if (
            id, workspace, harness, model, thinking, name, state, unread, queued,
        ) != (
            &before.id,
            &before.workspace,
            &before.harness,
            &before.model,
            &before.thinking,
            &before.name,
            &before.state,
            &before.unread,
            &before.queued,
        ) || rank != &before.rank
            || modes != &before.modes
            || closed_at != &before.closed_at
            || depth != &before.depth
            || parent != &before.parent
            || worktree != &before.worktree
            || activity != &before.activity
            || problem != &before.problem
            || continue_at != &before.continue_at
            || unresponsive_since != &before.unresponsive_since
            || started_by_automation != &before.started_by_automation
        {
            Self::Loudly
        } else if (last_line, context) != (&before.last_line, &before.context) {
            Self::Quietly
        } else {
            Self::Nothing
        }
    }

    const fn quietly(changed: bool) -> Self {
        if changed {
            Self::Quietly
        } else {
            Self::Nothing
        }
    }
}

/// A block being written.
#[derive(Debug)]
struct Live {
    block: LiveBlock,
    /// Where its last line starts in its text, so finding the last line
    /// costs the delta, not the block.
    line: usize,
}

impl SessionFeed {
    /// A feed with an empty timeline for Session `id` of `workspace`, showing
    /// `record` in `state`. `earlier` says older entries may be in the store,
    /// as for a Session recorded before the daemon started.
    pub(crate) fn new(
        id: SessionId,
        workspace: WorkspaceId,
        record: SessionRecord,
        state: SessionState,
        earlier: bool,
    ) -> Self {
        let mut summary =
            SessionSummary::new(id, workspace, record.harness, record.model.clone(), state);
        take_record(&mut summary, &record);
        let detail = SessionDetail {
            branch_of: record.branch_of,
            plan: record.plan,
            ..SessionDetail::default()
        };
        Self {
            id,
            workspace,
            queue_claimed: Mutex::default(),
            takes: Mutex::default(),
            feed: Mutex::new(Feed {
                summary,
                detail,
                told: Altered::Nothing,
                tail: VecDeque::new(),
                tail_bytes: 0,
                earlier,
                live: Vec::new(),
                watchers: Vec::new(),
            }),
        }
    }

    /// The Session.
    pub(crate) const fn id(&self) -> SessionId {
        self.id
    }

    /// Its Workspace.
    pub(crate) const fn workspace(&self) -> WorkspaceId {
        self.workspace
    }

    /// The Session's summary as it is now.
    pub(crate) fn summary(&self) -> SessionSummary {
        lock(&self.feed).summary.clone()
    }

    /// What the Session waits on and offers, as it is now.
    pub(crate) fn detail(&self) -> SessionDetail {
        lock(&self.feed).detail.clone()
    }

    /// The summary, for the hub: the next change to it tells the hub again.
    pub(crate) fn read_summary(&self) -> SessionSummary {
        let mut feed = lock(&self.feed);
        feed.told = Altered::Nothing;
        feed.summary.clone()
    }

    /// A live block starts.
    pub(crate) fn begin(&self, hub: &Hub, block: u32, kind: LiveKind) {
        self.change(hub, |feed| {
            for watcher in &feed.watchers {
                let begin = SessionChange::Begin {
                    block,
                    kind: kind.clone(),
                };
                watcher.push(begin, CHANGE_BYTES);
            }
            feed.live.push(Live {
                block: LiveBlock {
                    block,
                    kind,
                    text: String::new(),
                },
                line: 0,
            });
            Altered::Nothing
        });
    }

    /// `text` is added to live block `block`. A block that isn't live
    /// takes nothing.
    pub(crate) fn append(&self, hub: &Hub, block: u32, text: &str) {
        self.change(hub, |feed| {
            let Some(live) = feed
                .live
                .iter_mut()
                .rev()
                .find(|live| live.block.block == block)
            else {
                return Altered::Nothing;
            };
            let input = matches!(live.block.kind, LiveKind::ToolInput { .. });
            if input && live.block.text.len() >= LIVE_INPUT_BYTES {
                // Its entry brings the input, cut, once the call is made.
                return Altered::Nothing;
            }
            let start = live.block.text.len();
            live.block.text.push_str(text);
            if let Some(newline) = text.rfind('\n') {
                live.line = start + newline + 1;
            }
            for watcher in &feed.watchers {
                watcher.push_append(block, text);
            }
            if input {
                return Altered::Nothing;
            }
            let written = live.block.text.get(live.line..).unwrap_or_default().trim();
            let found = if written.is_empty() {
                last_line(&live.block.text)
            } else {
                Some(cut(written))
            };
            Altered::quietly(set_last_line(&mut feed.summary.last_line, found))
        });
    }

    /// `entry` joins the timeline, ending live block `completes`. `bytes`
    /// is what it weighs, as its JSON.
    pub(crate) fn entry(
        &self,
        hub: &Hub,
        entry: TimelineEntry,
        completes: Option<u32>,
        bytes: usize,
    ) {
        self.change(hub, |feed| {
            if let Some(block) = completes {
                feed.live.retain(|live| live.block.block != block);
            }
            let changed = match &entry.kind {
                EntryKind::Text { text, .. } | EntryKind::Thinking { text, .. } => {
                    set_last_line(&mut feed.summary.last_line, last_line(text))
                }
                _ => false,
            };
            for watcher in &feed.watchers {
                let change = SessionChange::Entry {
                    entry: entry.clone(),
                    completes,
                };
                watcher.push(change, bytes);
            }
            feed.keep(entry, bytes);
            Altered::quietly(changed)
        });
    }

    /// Shows what `record` says: every summary field [`take_record`] maps,
    /// the branch point, the plan, and the state a record decides
    /// ([`recorded_state`]). A watcher gets the summary and the detail in
    /// one batch, so none sees a plan decided by one and waiting by the
    /// other.
    pub(crate) fn follow(&self, hub: &Hub, record: &SessionRecord) {
        self.change(hub, |feed| {
            let summary = feed.summary.clone();
            let detail = feed.detail.clone();
            take_record(&mut feed.summary, record);
            feed.summary.state = recorded_state(feed.summary.state, record);
            feed.detail.branch_of.clone_from(&record.branch_of);
            feed.detail.plan.clone_from(&record.plan);
            let altered = Altered::between(&summary, &feed.summary);
            let detailed = feed.detail != detail;
            if altered != Altered::Nothing || detailed {
                for watcher in &feed.watchers {
                    watcher.add(|changes| {
                        let mut bytes = 0;
                        if altered != Altered::Nothing {
                            changes.push(feed.summary_change());
                            bytes += feed.summary_bytes();
                        }
                        if detailed {
                            bytes += replace_detail(changes, &feed.detail);
                        }
                        bytes
                    });
                }
            }
            altered
        });
    }

    /// The Permission mode its Workspace runs in. The same mode clones and
    /// tells nothing.
    pub(crate) fn set_mode(&self, mode: PermissionMode) {
        if lock(&self.feed).detail.mode != mode {
            self.update_detail(|detail| detail.mode = mode);
        }
    }

    /// The Session's state changed.
    pub(crate) fn set_state(&self, hub: &Hub, state: SessionState) {
        self.update_summary(hub, |summary| summary.state = state);
    }

    /// Changes the Session's summary as `change` says: its model, name,
    /// queue length, unread count, usage, anything but the last line,
    /// which the entries and live blocks set. A change that alters it goes
    /// to every watcher and tells the hub, quietly if it altered only the
    /// usage (phase 6).
    pub(crate) fn update_summary(&self, hub: &Hub, change: impl FnOnce(&mut SessionSummary)) {
        self.change(hub, |feed| {
            let before = feed.summary.clone();
            change(&mut feed.summary);
            let altered = Altered::between(&before, &feed.summary);
            if altered == Altered::Nothing {
                return altered;
            }
            feed.publish_summary();
            altered
        });
    }

    /// Stores `activity` for full views and sends its own delta. Only changes
    /// to the brief or the silence timestamp wake subscribers to Session summaries.
    pub(crate) fn update_activity(&self, hub: &Hub, activity: SessionActivity) {
        self.change(hub, |feed| {
            if feed.detail.activity == activity {
                return Altered::Nothing;
            }
            let brief = ActivityBrief {
                background: u16::try_from(activity.background.len()).unwrap_or(u16::MAX),
                goal: activity.goal.as_ref().map(|goal| goal.status.clone()),
                stale: activity.stale,
            };
            let unresponsive_since = match &activity.status {
                Some(LiveStatus::Unresponsive { since }) => Some(*since),
                _ => None,
            };
            let summary_changed = feed.summary.activity != brief
                || feed.summary.unresponsive_since != unresponsive_since;
            feed.detail.activity = activity;
            if summary_changed {
                feed.summary.activity = brief;
                feed.summary.unresponsive_since = unresponsive_since;
                feed.publish_summary();
            }
            if !feed.watchers.is_empty() {
                let bytes = activity_bytes(&feed.detail.activity);
                for watcher in &feed.watchers {
                    watcher.push(SessionChange::Activity(feed.detail.activity.clone()), bytes);
                }
            }
            if summary_changed {
                Altered::Loudly
            } else {
                Altered::Nothing
            }
        });
    }

    /// Changes what the Session waits on and offers as `change` says. A
    /// change that alters it goes to every watcher, replacing one still
    /// pending there; the summaries never carry it (phase 6).
    pub(crate) fn update_detail(&self, change: impl FnOnce(&mut SessionDetail)) {
        let mut feed = lock(&self.feed);
        let before = feed.detail.clone();
        change(&mut feed.detail);
        if feed.detail == before {
            return;
        }
        for watcher in &feed.watchers {
            watcher.push_detail(&feed.detail);
        }
    }

    /// The turn ended: blocks no entry completed, an interrupted turn's
    /// say, go. A client drops its own once the Session stops running.
    pub(crate) fn end_turn(&self) {
        lock(&self.feed).live.clear();
    }

    /// Whether the timeline's tail holds the user's prompt sent as
    /// `prompt_id`: a send that failed after the actor recorded it.
    #[cfg(test)]
    pub(crate) fn has_prompt(&self, prompt_id: PromptId) -> bool {
        lock(&self.feed).tail.iter().any(|(entry, _)| {
            matches!(&entry.kind, EntryKind::UserPrompt { prompt_id: Some(id), .. } if *id == prompt_id)
        })
    }

    /// The Session stopped: its tail is let go, and a client pages it from
    /// the store as it does a Session recorded before the daemon started.
    pub(crate) fn release_tail(&self) {
        let mut feed = lock(&self.feed);
        feed.tail = VecDeque::new();
        feed.tail_bytes = 0;
        feed.earlier = true;
    }

    /// Adds a watcher for `subscriber`, and answers the view it starts
    /// from. Changes after it go to the watcher.
    pub(crate) fn watch(&self, subscriber: Subscriber) -> (Arc<Watcher>, SessionView) {
        let mut feed = lock(&self.feed);
        let watcher = Arc::new(Watcher::new(subscriber));
        feed.watchers.push(Arc::clone(&watcher));
        (watcher, feed.view())
    }

    /// Removes the watchers whose subscriber is `leaving`, and ends their
    /// tasks. Whether there was one.
    pub(crate) fn unwatch(&self, leaving: impl Fn(&Subscriber) -> bool) -> bool {
        let mut feed = lock(&self.feed);
        let before = feed.watchers.len();
        feed.watchers.retain(|watcher| {
            let stays = !leaving(&watcher.subscriber);
            if !stays {
                watcher.end();
            }
            stays
        });
        before != feed.watchers.len()
    }

    /// Runs `change` under the feed's lock, then tells the hub if it
    /// altered the summary more than the hub has been told since it last
    /// read it.
    fn change(&self, hub: &Hub, change: impl FnOnce(&mut Feed) -> Altered) {
        let tell = {
            let mut guard = lock(&self.feed);
            let feed = &mut *guard;
            let altered = change(feed);
            if altered > feed.told {
                feed.told = altered;
                altered
            } else {
                Altered::Nothing
            }
        };
        match tell {
            Altered::Nothing => {}
            Altered::Quietly => hub.session_quietly_changed(self.id),
            Altered::Loudly => hub.session_changed(self.id),
        }
    }

    /// Sends `watcher` the feed as it is now, under the feed's lock.
    fn resync(&self, watcher: &Watcher) -> Flushed {
        let feed = lock(&self.feed);
        let view = Box::new(feed.view());
        let mut pending = lock(&watcher.pending);
        match watcher.subscriber.send(Update::SessionResync { view }) {
            Delivery::Sent => {
                *pending = Pending::Clean;
                Flushed::Resynced
            }
            Delivery::Full => Flushed::Behind,
            Delivery::Closed => Flushed::Gone,
        }
    }
}

impl Feed {
    /// Queues the current summary for every watcher of this Session.
    fn publish_summary(&self) {
        for watcher in &self.watchers {
            watcher.push(self.summary_change(), self.summary_bytes());
        }
    }

    /// The change that carries the current summary.
    fn summary_change(&self) -> SessionChange {
        SessionChange::Summary {
            summary: self.summary.clone(),
        }
    }

    /// What [`Self::summary_change`] weighs against a watcher's bounds.
    fn summary_bytes(&self) -> usize {
        CHANGE_BYTES + self.summary.last_line.len()
    }

    fn view(&self) -> SessionView {
        SessionView {
            summary: self.summary.clone(),
            detail: self.detail.clone(),
            entries: self.tail.iter().map(|(entry, _)| entry.clone()).collect(),
            live: self.live.iter().map(|live| live.block.clone()).collect(),
            earlier: self.earlier,
        }
    }

    /// Adds `entry` to the tail, dropping the oldest past its bounds.
    fn keep(&mut self, entry: TimelineEntry, bytes: usize) {
        self.tail.push_back((entry, bytes));
        self.tail_bytes += bytes;
        while self.tail.len() > TAIL_ENTRIES
            || (self.tail_bytes > TAIL_BYTES && self.tail.len() > 1)
        {
            if let Some((_, gone)) = self.tail.pop_front() {
                self.tail_bytes -= gone;
                self.earlier = true;
            }
        }
    }
}

/// Estimates the pending queue cost of the strings in an activity delta.
fn activity_bytes(activity: &SessionActivity) -> usize {
    let goal = activity.goal.as_ref().map_or(0, |goal| {
        goal.objective.len() + goal.last_reason.as_ref().map_or(0, String::len)
    });
    CHANGE_BYTES
        + goal
        + activity
            .background
            .iter()
            .map(|row| {
                let task = &row.task;
                CHANGE_BYTES
                    + task.id.len()
                    + task.description.len()
                    + [&task.call, &task.command, &task.last_tool, &task.summary]
                        .into_iter()
                        .flatten()
                        .map(String::len)
                        .sum::<usize>()
            })
            .sum::<usize>()
}

/// The last line of `text` with something on it, trimmed and cut to
/// [`LAST_LINE_MAX`] characters.
fn last_line(text: &str) -> Option<&str> {
    text.rsplit('\n')
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(cut)
}

/// The start of `line`, at most [`LAST_LINE_MAX`] characters. A summary
/// shows the start of the line, so it stops changing once the line is
/// that long.
fn cut(line: &str) -> &str {
    text_generation::cut(line, LAST_LINE_MAX).trim_end()
}

/// Sets `last_line` to `line` if there is one; whether that changed it.
fn set_last_line(last_line: &mut String, line: Option<&str>) -> bool {
    match line {
        Some(line) if line != last_line => {
            last_line.clear();
            last_line.push_str(line);
            true
        }
        _ => false,
    }
}

/// A subscriber that follows one Session in full.
#[derive(Debug)]
pub(crate) struct Watcher {
    subscriber: Subscriber,
    pending: Mutex<Pending>,
    /// Something became pending, or the watcher ended.
    wake: Notify,
    ended: AtomicBool,
    /// How many times its task woke, for the no-timer test.
    #[cfg(test)]
    wakes: std::sync::atomic::AtomicU64,
}

/// What a watcher hasn't sent yet.
#[derive(Debug, Default)]
enum Pending {
    /// Nothing.
    #[default]
    Clean,
    /// These changes, weighing `bytes`.
    Changes {
        changes: Vec<SessionChange>,
        bytes: usize,
    },
    /// More than it may keep: a resync replaces them.
    Resync,
}

/// What a flush did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flushed {
    /// There was nothing to send.
    Nothing,
    /// The pending changes went.
    Sent,
    /// A resync went.
    Resynced,
    /// The client's queue was full; a resync goes next.
    Behind,
    /// The client has gone.
    Gone,
}

/// `detail` is the latest: a `Detail` change still pending in `changes`
/// goes, and this one joins the end, after everything it may reflect.
/// Answers the weight added, none when it took another's place.
fn replace_detail(changes: &mut Vec<SessionChange>, detail: &SessionDetail) -> usize {
    let pending = changes
        .iter()
        .rposition(|change| matches!(change, SessionChange::Detail { .. }));
    if let Some(pending) = pending {
        changes.remove(pending);
    }
    changes.push(SessionChange::Detail {
        detail: Box::new(detail.clone()),
    });
    if pending.is_some() { 0 } else { CHANGE_BYTES }
}

impl Watcher {
    fn new(subscriber: Subscriber) -> Self {
        Self {
            subscriber,
            pending: Mutex::default(),
            wake: Notify::new(),
            ended: AtomicBool::new(false),
            #[cfg(test)]
            wakes: std::sync::atomic::AtomicU64::new(0),
        }
    }

    fn end(&self) {
        self.ended.store(true, Ordering::Release);
        self.wake.notify_one();
    }

    fn has_ended(&self) -> bool {
        self.ended.load(Ordering::Acquire)
    }

    /// Adds `text` to block `block`, merged into the last change when that
    /// appends to the same block.
    fn push_append(&self, block: u32, text: &str) {
        self.add(|changes| {
            if let Some(SessionChange::Append {
                block: last,
                text: merged,
            }) = changes.last_mut()
                && *last == block
            {
                merged.push_str(text);
            } else {
                changes.push(SessionChange::Append {
                    block,
                    text: text.to_owned(),
                });
            }
            text.len()
        });
    }

    fn push(&self, change: SessionChange, bytes: usize) {
        self.add(|changes| {
            changes.push(change);
            bytes
        });
    }

    /// Queues `detail` in place of any still pending ([`replace_detail`]).
    fn push_detail(&self, detail: &SessionDetail) {
        self.add(|changes| replace_detail(changes, detail));
    }

    /// Adds to the pending changes with `add`, which answers what it added
    /// weighs, turning them into a resync past the bounds, and wakes the
    /// task when they were clean.
    fn add(&self, add: impl FnOnce(&mut Vec<SessionChange>) -> usize) {
        let mut pending = lock(&self.pending);
        let wake = match &mut *pending {
            Pending::Resync => false,
            Pending::Clean => {
                let mut changes = Vec::new();
                let bytes = add(&mut changes);
                *pending = if bytes > PENDING_BYTES {
                    Pending::Resync
                } else {
                    Pending::Changes { changes, bytes }
                };
                true
            }
            Pending::Changes {
                changes,
                bytes: total,
            } => {
                *total += add(changes);
                if *total > PENDING_BYTES || changes.len() > PENDING_CHANGES {
                    *pending = Pending::Resync;
                }
                false
            }
        };
        drop(pending);
        if wake {
            self.wake.notify_one();
        }
    }

    /// Sends what is pending: the changes, or a resync from `feed`.
    pub(crate) fn flush(&self, feed: &SessionFeed) -> Flushed {
        {
            let mut pending = lock(&self.pending);
            match std::mem::take(&mut *pending) {
                Pending::Clean => return Flushed::Nothing,
                Pending::Changes { changes, .. } => {
                    return match self.subscriber.send(Update::SessionChanges { changes }) {
                        Delivery::Sent => Flushed::Sent,
                        // The changes are gone with the update: a resync
                        // holds them.
                        Delivery::Full => {
                            *pending = Pending::Resync;
                            Flushed::Behind
                        }
                        Delivery::Closed => Flushed::Gone,
                    };
                }
                Pending::Resync => *pending = Pending::Resync,
            }
        }
        feed.resync(self)
    }
}

/// Sends `watcher` what becomes pending for it, at most once per
/// [`FRAME`], until it ends or its client goes. While its client's queue
/// stays full it tries again ever more slowly, up to [`BEHIND_MAX`] apart,
/// so a stalled client doesn't cost a resync's view every frame.
/// `resynced` counts each resync.
pub(crate) async fn deliver(watcher: Arc<Watcher>, feed: Arc<SessionFeed>, resynced: impl Fn()) {
    let mut last: Option<Instant> = None;
    let mut wait = FRAME;
    loop {
        watcher.wake.notified().await;
        #[cfg(test)]
        watcher.wakes.fetch_add(1, Ordering::Relaxed);
        if let Some(last) = last {
            sleep_until(last + wait).await;
        }
        if watcher.has_ended() {
            return;
        }
        last = Some(Instant::now());
        let flushed = watcher.flush(&feed);
        wait = if flushed == Flushed::Behind {
            watcher.wake.notify_one();
            (wait * 2).min(BEHIND_MAX)
        } else {
            FRAME
        };
        match flushed {
            Flushed::Resynced => resynced(),
            Flushed::Gone => return,
            Flushed::Nothing | Flushed::Sent | Flushed::Behind => {}
        }
    }
}

#[cfg(test)]
mod tests;
