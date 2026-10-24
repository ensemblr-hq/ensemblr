//! What a timeline row shows (phase 8): the seam between Builder A's list
//! and Builder B's renderers (`ui::chat::timeline::row`).
//!
//! Rows are one per top-level entry that stands on its own, plus three
//! sentinels. These entries get no row of their own and complete another's
//! instead ([`EntryRow::followers`]): a `ToolResult` its `ToolCall`'s (by
//! call id); a `SubagentEnded` its `SubagentStarted`'s; an
//! `ApprovalAnswered` or `ApprovalWithdrawn` its `ApprovalRequested`'s, a
//! `QuestionAnswered` its `QuestionAsked`'s (by request id); a turn's
//! later `TaskList`s its first one's, which shows the latest. A `TodoWrite`
//! call and its result show as that task list alone. A Subagent's own
//! entries (`parent_call`) are its card's [`EntryRow::steps`].

use std::sync::Arc;

use ensemblr_core::message::Message;
use ensemblr_core::timeline::TimelineEntry;

/// One row of a tab's timeline.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Row {
    /// Older entries are loading above: the first row while the window
    /// doesn't start at the first entry.
    LoadingOlder,
    /// One top-level entry and what completed it.
    Entry(Arc<EntryRow>),
    /// A message the user sent that the daemon hasn't recorded yet, shown
    /// at once (Concierge ADR 0052's pattern); the daemon's prompt replaces
    /// it, or the composer takes it back when the daemon refuses it.
    Pending {
        /// The composer's id for it.
        id: u64,
        /// What was sent.
        message: Message,
    },
    /// The blocks the Harness is still writing: the last row, while there
    /// are any (`state::chat::timeline::SessionTimeline::live`).
    Live,
}

/// One top-level entry with what completed it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EntryRow {
    /// The entry the row stands for.
    pub(crate) entry: TimelineEntry,
    /// The later entries that complete it, in order.
    pub(crate) followers: Vec<TimelineEntry>,
    /// A Subagent's own entries, in order, as far as the window holds
    /// them.
    pub(crate) steps: Vec<TimelineEntry>,
}
