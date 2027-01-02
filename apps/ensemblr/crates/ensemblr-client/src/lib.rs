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
//! When there is no socket, [`connect_or_start`] starts the daemon through
//! its channel's launchd agent in a macOS app bundle, or as a detached child
//! elsewhere, and connects once it answers. The child gets this process's
//! channel-specific variables and no other channel's `ENSEMBLR_*` ones.
//!
//! Phase 10's review requests are in `review`: three more subscriptions
//! ([`Client::subscribe_changes`], [`Client::subscribe_review`],
//! [`Client::subscribe_checks`]), each a [`Feed`] that reconnects the same
//! way.
//!
//! Phase 11's requests are in `agent`: modes, plans, checkpoints, linked
//! directories, and the compute queue, which
//! [`Client::subscribe_queue`] follows as a [`QueueFeed`].
//!
//! Phase 12's requests are in `control`: confirmations, the server's
//! status, and the control subscription, which [`Client::subscribe_control`]
//! follows as a [`ControlFeed`].
//!
//! Phase 15's requests and their wire types are in [`settings`]: the
//! config, the root, the setup checks, the palette, Open in and new
//! Projects.
//!
//! [`Client::subscribe_workspaces`] follows every summary, Sessions'
//! included, [`Client::subscribe_workspace`] one Workspace's detail and
//! [`Client::subscribe_session`] one Session in full, so a client pays only
//! for what it shows (ADR 0108), and [`Client::subscribe_terminal`] the
//! rows of a terminal on screen (phase 9). A subscription outlives a dropped
//! connection: it reports `Disconnected`, then reconnects by itself and
//! starts over with `Resubscribed`. One whose reader falls 1024 updates
//! behind is dropped and opened again the same way.

pub mod across;
mod agent;
pub mod automation;
mod blob;
mod chat_tab;
mod client;
mod connection;
mod control;
mod dial;
mod dictation;
mod error;
pub mod fleet;
mod folder;
pub mod integrations;
mod media;
mod memory;
pub mod move_workspace;
mod moves;
mod repo_settings;
mod review;
mod session;
pub mod settings;
mod start;
mod subscription;
mod terminals;
mod upload;
mod worktree;

pub use agent::{Linked, QueueFeed, Restored};
pub use automation::{ForgeLabels, RunLog};
pub use chat_tab::FileMatches;
pub use client::{Archived, Changed, Client};
pub use control::{ControlEvent, ControlFeed};
pub use dial::{
    Askpass, Dial, DialError, Dialing, FallbackDial, FleetDial, PipeFailure, Reader, SocketDial,
    SshDial, SshTarget, TunnelFailure, WebHost, Writer, ssh_control_dir, web_host,
};
pub use ensemblr_protocol::SavedSummary;
pub use ensemblr_protocol::pipe::{self, Banner};
pub use ensemblr_protocol::start::StartRefusal;
#[cfg(feature = "test-support")]
pub use ensemblr_protocol::testing;
pub use ensemblr_protocol::{
    ARCHIVE_CHECK_REASON, AutomationFailure, AutomationHost, AutomationList, AutomationRunView,
    AutomationView, GiveUpScope, LeftOut, LeftOutReason, MachineGiveUp, MachineRef, PickedUp,
    PickedUpState, PickupIssue, PickupLinks, PickupNotice, PickupReport, PickupRepository,
    PickupStatus, RepositoryHost, RunOutcome, ShownMachines, StartProblem, Stopping,
};
pub use ensemblr_protocol::{
    ActivityBrief, BackgroundKind, BackgroundOutput, BackgroundStatus, BackgroundTask,
    BackgroundTaskView, GoalCapability, GoalChange, GoalStatus, GoalView, LiveStatus,
    SessionActivity, SessionCapabilities, StopProblem, TaskUsage,
};
pub use ensemblr_protocol::{
    AgentFailure, CheckpointInfo, CheckpointPreview, JobDetail, JobHistory, JobState, JobUsage,
    JobView, PastOutcome, PastRun, PlanAnswer,
};
pub use ensemblr_protocol::{
    AttachmentProblem, AttachmentSource, BranchInfo, Capture, ChangeTotals, ContextUsage,
    ContinueAt, DaemonMetrics, DaemonStatus, Failure, FileChange, FileMatch, FileStatus, ForgeInfo,
    ForkedBecause, GhCommand, GitCommand, GlabCommand, HarnessInfo, IndexState, IssueInfo,
    IssuePage, KeptBecause, LAST_LINE_MAX, LineCounts, LiveBlock, LiveKind, McpServerInfo,
    NewSession, NewWorkspace, Notice, PROTOCOL_VERSION, PendingApproval, PendingQuestion,
    ProblemKind, ProjectInfo, PullRequestInfo, PullRequestState, QuestionAnswer, QuestionReply,
    QueuedMessage, Readiness, RefreshSkip, ReplyProblem, ResumeProblem, SEARCH_MAX, SessionChange,
    SessionDetail, SessionProblem, SessionSetting, SessionState, SessionSummary, SessionView,
    SetupState, SlashCommandInfo, SourceRequest, Taken, TimelinePage, TimelinePrompt, VersionFit,
    WatchProblem, WatchState, WorkState, WorkspaceDetail, WorkspacePickup, WorkspaceSummary,
    WorktreeSummary, places,
};
pub use ensemblr_protocol::{
    BLOB_CHUNK_MAX, BlobChunk, BlobFailure, BlobHash, BlobPlace, BlobStat, FolderEntry,
    FolderEntryKind, FolderFailure, FolderListing, UploadFailure, UploadStarted,
};
pub use ensemblr_protocol::{BlockReason, Media, MediaProblem};
pub use ensemblr_protocol::{
    ChangeList, ChangesProblem, ChecksView, ChecksWant, CommentView, CommitInfo, ConflictDiff,
    ConflictKind, ConflictList, DiffKey, DirEntry, DirEntryKind, DirListing, DiscardPreview,
    DiscardScope, DiscardToken, DocumentSelection, FileDiff, FileRef, GitOperation, GitStatusView,
    GithubThreads, HunkWords, LineWords, MergeRefusal, NewComment, PushRejection, RefreshFailure,
    RefreshProblem, ReviewFailure, ReviewGh, ReviewGit, ReviewView, SideText, TextAnswer, TextMeta,
    TextRef,
};
pub use ensemblr_protocol::{
    ConciergeNotification, ConfirmationKind, ControlFailure, ControlStatus, ControlUpdate,
    FocusPanel, FocusTarget, OpenView, PendingConfirmation, WorkOnIssue,
};
pub use ensemblr_protocol::{
    DictationProblem, DictationStatus, ModelStatus, SpeechModel, SpeechModelId,
};
pub use ensemblr_protocol::{
    Dock, Running, StartTerminal, TerminalFailure, TerminalInfo, TerminalOp,
};
pub use ensemblr_protocol::{
    DraftProblem, Memory, MemoryDraft, MemoryFailure, MemoryGroup, MemoryId, MemoryInfo,
    MemoryKind, MemoryList, MemoryPlace, SavedBy,
};
pub use ensemblr_protocol::{
    FleetFailure, FleetList, FleetMember, FleetView, HostnameProblem, Listen, ListenSetting,
    MachineKey, Removal,
};
pub use ensemblr_protocol::{
    MoveBusy, MoveCheck, MoveFailure, MoveManifest, MovePrepared, MoveState, PendingArrival,
};
pub use ensemblr_socket::retry_from;
pub use error::{ClientError, Older};
pub use memory::{MemoryEvent, MemoryFeed};
pub use review::{
    ActionSent, ChangesFeed, ChecksFeed, Discarded, Documents, Feed, FeedEvent, FilesFeed,
    Resolved, ReviewFeed,
};
pub use start::{connect_or_start, daemon_program, own_executable};
pub use subscription::{
    SessionEvent, SessionSubscription, WorkspaceEvent, WorkspaceSubscription, WorkspacesEvent,
    WorkspacesSubscription,
};
pub use terminals::{TerminalEvent, TerminalSubscription};
pub use worktree::{WorktreeCut, WorktreeMerged};

mod updates;
pub use updates::{
    PackageManager, UpdateBlocked, UpdateFeed, UpdatePolicy, UpdateProgress, UpdateRestart,
    UpdateSnapshot, UpdateState,
};
