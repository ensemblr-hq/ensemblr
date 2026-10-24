//! How the daemon describes Sessions: the summary every client follows,
//! the changes a Session's own subscribers get, coalesced per frame, and
//! what one starts from or catches up with (ADR 0108).

use ensemblr_core::timeline::{TimelineEntry, TurnFailure};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use serde::{Deserialize, Serialize};

/// The longest [`SessionSummary::last_line`], in characters.
pub const LAST_LINE_MAX: usize = 120;

/// A Session as every client sees it, on screen or not: its state, unread
/// count and last line (ADR 0108).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSummary {
    /// Its id.
    pub id: SessionId,
    /// Its Workspace.
    pub workspace: WorkspaceId,
    /// Its Harness.
    pub harness: HarnessId,
    /// The model id it was opened with.
    pub model: Option<String>,
    /// What it is doing.
    pub state: SessionState,
    /// How many entries arrived since the user last read it. Phase 5
    /// leaves it 0; phase 6 records reading.
    pub unread: u32,
    /// The last line of what it said, at most [`LAST_LINE_MAX`]
    /// characters.
    pub last_line: String,
}

/// What a Session is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SessionState {
    /// Its Harness is starting.
    Starting,
    /// A turn runs.
    Running,
    /// A turn waits for the user to answer a permission request.
    AwaitingApproval,
    /// No turn runs; it takes a message.
    Idle,
    /// Its last turn failed, or its Harness exited. A Session whose
    /// Harness is still there takes a message again.
    Failed {
        /// Why.
        failure: TurnFailure,
    },
}

/// One change to a Session, for its subscribers. A frame carries a list
/// of them, in order; consecutive appends to one block arrive merged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionChange {
    /// A live block starts: text the Harness is still writing.
    Begin {
        /// Its number, unique in the Session.
        block: u32,
        /// What it holds.
        kind: LiveKind,
    },
    /// More of a live block.
    Append {
        /// The block.
        block: u32,
        /// What it adds.
        text: String,
    },
    /// An entry was added to the timeline.
    Entry {
        /// The entry.
        entry: TimelineEntry,
        /// The live block it replaces, which ends with it.
        completes: Option<u32>,
    },
    /// The Session's summary changed.
    Summary {
        /// The summary as it is now.
        summary: SessionSummary,
    },
}

/// What a live block holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LiveKind {
    /// Answer text.
    Text,
    /// Thinking.
    Thinking,
    /// A tool call's input, as JSON being written.
    ToolInput {
        /// The call's id.
        call: String,
        /// The tool.
        tool: String,
    },
}

/// A live block as it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveBlock {
    /// Its number.
    pub block: u32,
    /// What it holds.
    pub kind: LiveKind,
    /// Its text so far.
    pub text: String,
}

/// A Session as a subscriber starts from, or catches up with after it
/// fell behind (`session_resync`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionView {
    /// Its summary.
    pub summary: SessionSummary,
    /// The latest entries the daemon holds in memory, oldest first.
    pub entries: Vec<TimelineEntry>,
    /// The blocks still being written, oldest first.
    pub live: Vec<LiveBlock>,
    /// Whether older entries exist than `entries` holds; phase 8 pages
    /// them from the store.
    pub earlier: bool,
}

/// What the daemon has done since it started: counters a client reads
/// twice and subtracts (the bench, ADR 0108).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaemonMetrics {
    /// Events read from Harnesses.
    pub events_in: u64,
    /// Of those, text, thinking and tool-input deltas.
    pub deltas_in: u64,
    /// Timeline entries written to the store.
    pub entries_stored: u64,
    /// Store transactions that wrote them.
    pub store_commits: u64,
    /// Store transactions that failed.
    pub store_failures: u64,
    /// Update frames written to clients.
    pub frames_out: u64,
    /// Bytes of those frames.
    pub bytes_out: u64,
    /// Session subscribers that fell behind and got a resync.
    pub resyncs: u64,
    /// Sessions with a Harness running now.
    pub sessions: u64,
}
