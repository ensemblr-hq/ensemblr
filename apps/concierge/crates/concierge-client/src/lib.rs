//! The one client both UIs use to talk to the daemon (ADR 0003).
//!
//! The app, on Linux and macOS, and the `concierge` CLI link this crate
//! directly (ADR 0063). Behaviour that is not presentation belongs in the
//! daemon, not here and not in a UI (ADR 0002).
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
pub mod harness;
mod machines;
pub mod report;
mod server;
mod subscription;

pub use client::{Client, DefaultsWithModels, RunNow, SendOutcome};
pub use concierge_protocol::{
    AccountEntry, AccountKeyRequest, AccountKeyStatus, AccountMachine, AccountMove, AccountThing,
    AccountsStatus, AgentSettings, Answer, AnswerId, AnsweredQuestion, AuthMethod, Author,
    AutomationInfo, AutomationSpec, BlockReason, ClaudeAccount, ClaudeCheck, ClaudeOptions,
    ClaudeStatus, Collaborator, CollaboratorKey, CommandOption, ComputerUseState, ConciergeSkill,
    ConnectorChangeSpec, ConnectorInfo, ConnectorScope, ConnectorStatus, ConnectorTool,
    ConnectorsReport, ConsentRequest, ContextWindowUsage, Diagnostics, EnsemblrBridge,
    EnsemblrLinkOwner, EnsemblrLinks, EnsemblrProjectInfo, EnsemblrState, Entry, EntryCause,
    EntryId, EntryKind, Failure, FailureKind, FileMatch, FixAction, Fixes, FolderPlace,
    FolderTarget, GrantAvailability, GrantStatus, HarnessCheck, HarnessFix, HarnessModels,
    HarnessSkill, HarnessSkills, HarnessStatus, HeldMessage, HistoryCursor, HistoryPage,
    InstallProgress, InstallWay, InstructionsPreview, LogSink, Media, MediaProblem, MediaSettings,
    MemoryFile, ModelOption, MuseContributorMode, NamedConnectorSetting, NativeSubagents,
    NetworkSettings, NewTask, NewTaskDefaults, NoticeRemedy, OutputInfo, OverlayInfo,
    PROTOCOL_VERSION, PendingSignIn, PermissionAnswer, PermissionPrompt, Place, ProjectInfo,
    ProjectMemory, ProjectOutput, PromptAgent, PublishedCopy, Question, QuestionAnswer,
    QuestionOption, QuestionPrompt, QuestionReply, QuestionResolution, RECOMMENDED, ReachPlace,
    ReachWarning, Resolution, RunCause, RunInfo, RunMachinesSpec, RunOutcome, RunState,
    RunningSubagent, SearchHit, ServerException, ServerHosts, SetupCheck, Sharing, SignInCode,
    SignInMethod, SignInProgress, SkillsList, SnippetPart, SocketPathError, StorageItem,
    StorageItemKind, StorageKind, StorageReport, StorageTotals, StorageUsage, Support, SyncStatus,
    THIS_MACHINE, TaskDirectories, TaskInfo, TaskState, TaskStatus, TaskStorage, TrashOutcome,
    TrashRefusal, TriggerSpec, TurnOutcome, Update, WaitingChange, WebhookInfo,
    account_choice_word, default_socket_path, failed_turn_message, parse_account_choice,
    plain_label, turn_failed_notice,
};
pub use ensemblr_base::{ClaudeSignInFailure, readable_size};
pub use ensemblr_socket::retry_from;
pub use error::ClientError;
pub use machines::{list_names, run_machines_note, run_now_asked};
pub use server::server_host;
pub use subscription::{
    ComputerUseEvent, ComputerUseSubscription, TaskEvent, TaskListEvent, TaskListSubscription,
    TaskSubscription,
};

mod updates;
pub use updates::{
    PackageManager, UpdateBlocked, UpdateFeed, UpdatePolicy, UpdateProgress, UpdateRestart,
    UpdateSnapshot, UpdateState,
};
