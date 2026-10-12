//! The one client both UIs use to talk to the daemon (ADR 0003).
//!
//! The Linux UI and the `concierge` CLI link this crate directly. The Mac
//! app reaches it through `concierge-ffi`. Behaviour that is not
//! presentation belongs in the daemon, not here and not in a UI (ADR 0002).
//!
//! A [`Client`] holds one connection to the daemon and opens it again when
//! it drops: the next call reconnects. A call already in flight when the
//! connection drops fails with [`ClientError::Disconnected`] and isn't
//! retried, because the daemon may have acted on it.
//!
//! [`Client::attach`] is how a view follows a Task: the history up to now,
//! then a [`TaskSubscription`] with everything after, nothing twice and
//! nothing missed. A subscription outlives a dropped connection: it reports
//! [`TaskEvent::Disconnected`], then reconnects by itself and starts over
//! with [`TaskEvent::Resubscribed`]. One whose reader falls 1024 updates
//! behind is dropped and opened again the same way.

pub mod claude;
mod client;
mod computer_use;
mod connection;
mod error;
pub mod report;
mod size;
mod subscription;

pub use client::{Client, DefaultsWithModels};
pub use concierge_protocol::{
    AnsweredQuestion, AuthMethod, Author, AutomationInfo, AutomationSpec, ClaudeAccount,
    ClaudeCheck, ClaudeOptions, ClaudeStatus, CommandOption, ComputerUseState, ConnectorChangeSpec,
    ConnectorInfo, ConnectorScope, ConnectorStatus, ConnectorTool, ConnectorsReport,
    ConsentRequest, ContextWindowUsage, Diagnostics, Entry, EntryId, EntryKind, Failure,
    FailureKind, FileMatch, GrantAvailability, GrantStatus, HistoryCursor, HistoryPage, LogSink,
    ModelOption, NamedConnectorSetting, NetworkSettings, NewTaskDefaults, NoticeRemedy, OutputInfo,
    OverlayInfo, PROTOCOL_VERSION, PermissionAnswer, PermissionPrompt, Place, ProjectInfo,
    Question, QuestionAnswer, QuestionOption, QuestionPrompt, QuestionReply, QuestionResolution,
    RECOMMENDED, Resolution, RunCause, RunInfo, RunOutcome, RunState, SearchHit, ServerException,
    ServerHosts, SignInMethod, SignInProgress, SnippetPart, SocketPathError, StorageItem,
    StorageItemKind, StorageKind, StorageReport, StorageTotals, StorageUsage, Support,
    TaskDirectories, TaskInfo, TaskState, TaskStatus, TaskStorage, TrashOutcome, TrashRefusal,
    TriggerSpec, TurnOutcome, Update, WebhookInfo, default_socket_path, plain_label,
};
pub use error::ClientError;
pub use size::readable_size;
pub use subscription::{
    ComputerUseEvent, ComputerUseSubscription, TaskEvent, TaskListEvent, TaskListSubscription,
    TaskSubscription,
};
