//! The one client the Ensemblr app and the `ensemblr` CLI talk to the
//! daemon through (ADR 0105; Concierge ADR 0003). Nothing else speaks
//! `ensemblr-protocol`, so this crate re-exports the wire's types its
//! callers need.
//!
//! A [`Client`] holds one connection to the daemon and opens it again when
//! it drops: the next call reconnects. A call already in flight when the
//! connection drops fails with [`ClientError::Disconnected`] and isn't
//! retried, because the daemon may have acted on it.
//!
//! When there is no socket, [`connect_or_start`] starts the daemon itself,
//! detached, with this process's `ENSEMBLR_NEXT_*` variables and no other
//! `ENSEMBLR_*` one, and connects once it answers.
//!
//! [`Client::subscribe_workspaces`] follows every summary, Sessions'
//! included, [`Client::subscribe_workspace`] one Workspace's detail and
//! [`Client::subscribe_session`] one Session in full, so a client pays only
//! for what it shows (ADR 0108), and [`Client::subscribe_terminal`] the
//! rows of a terminal on screen (phase 9). A subscription outlives a dropped
//! connection: it reports `Disconnected`, then reconnects by itself and
//! starts over with `Resubscribed`. One whose reader falls 1024 updates
//! behind is dropped and opened again the same way.

mod client;
mod connection;
mod error;
mod session;
mod start;
mod subscription;
mod terminals;

pub use client::{Archived, Changed, Client};
pub use ensemblr_protocol::{
    Capture, ChangeTotals, ContextUsage, DaemonMetrics, DaemonStatus, Failure, FileChange,
    FileStatus, GhCommand, GitCommand, HarnessInfo, KeptBecause, LAST_LINE_MAX, LineCounts,
    LiveBlock, LiveKind, McpServerInfo, NewSession, NewWorkspace, Notice, PROTOCOL_VERSION,
    PendingApproval, PendingQuestion, PlanUsage, PlanWindow, ProjectInfo, QuestionAnswer,
    QuestionReply, QueuedMessage, Readiness, RefreshSkip, ReplyProblem, ResumeProblem,
    SessionChange, SessionDetail, SessionState, SessionSummary, SessionView, SetupState,
    SlashCommandInfo, SourceRequest, TimelinePage, WatchProblem, WatchState, WorkState,
    WorkspaceDetail, WorkspaceSummary, places,
};
pub use ensemblr_protocol::{Dock, StartTerminal, TerminalFailure, TerminalInfo, TerminalOp};
pub use error::ClientError;
pub use start::{connect_or_start, daemon_program};
pub use subscription::{
    SessionEvent, SessionSubscription, WorkspaceEvent, WorkspaceSubscription, WorkspacesEvent,
    WorkspacesSubscription,
};
pub use terminals::{TerminalEvent, TerminalSubscription};
