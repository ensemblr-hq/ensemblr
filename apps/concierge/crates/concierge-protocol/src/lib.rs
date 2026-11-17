//! The wire protocol between the daemon and its clients over the local
//! socket (ADR 0003).
//!
//! Internal: only `concierge-daemon` and `concierge-client` depend on this
//! crate. A UI never speaks the protocol itself; it goes through
//! `concierge-client`, so the protocol has one implementation per side.
//!
//! ADR 0012 sets the encoding: each message is one frame, a 4-byte
//! big-endian length followed by that many bytes of JSON ([`frame`]).
//!
//! - A connection opens with the [`handshake`]: the client says which
//!   [`PROTOCOL_VERSION`] it speaks and the daemon accepts or rejects it.
//!   Those two messages never change shape, so a client and a daemon of
//!   different versions always get as far as a clear error.
//! - After that the client sends [`ClientFrame`]s, each a [`Request`] with
//!   an id, and the daemon answers each with a [`ServerFrame::Response`]
//!   under the same id.
//! - [`Request::SubscribeTask`] and [`Request::SubscribeTaskList`] open
//!   subscriptions. The daemon pushes [`ServerFrame::Update`]s for them,
//!   tagged with the id of the request that opened them, until the client
//!   sends [`Request::Unsubscribe`] or disconnects.
//!   [`Request::SubscribeComputerUse`] opens one too, for a UI that hosts
//!   Computer use's consent prompt and overlay.

mod account;
mod automation;
mod claude;
mod composer;
mod computer_use;
mod connector;
mod defaults;
mod diagnostics;
mod ensemblr;
mod failure;
mod fix;
pub mod frame;
mod grant;
pub mod handshake;
mod media;
mod message;
mod network;
mod new_task;
mod placement;
mod project;
mod published;
mod question;
mod request;
mod response;
mod search;
mod skill;
mod socket;
mod storage;
mod task;
mod wire;

pub use account::{
    AccountAlias, AccountEntry, AccountKeyRequest, AccountKeyStatus, AccountMachine,
    AccountsStatus, CollaboratorKey, PendingSignIn, SharedTask, SyncStatus,
};
pub use automation::{
    AutomationInfo, AutomationSpec, RunCause, RunInfo, RunMachinesSpec, RunOutcome, RunState,
    TriggerSpec, WebhookInfo,
};
pub use claude::{
    AuthMethod, ClaudeAccount, ClaudeCheck, ClaudeStatus, SignInMethod, SignInProgress,
};
pub use composer::{ClaudeOptions, CommandOption, FileMatch, ModelOption, Place};
pub use computer_use::{ComputerUseState, ConsentRequest, OverlayInfo};
pub use connector::{
    ConnectorChangeSpec, ConnectorChanges, ConnectorInfo, ConnectorScope, ConnectorStatus,
    ConnectorTool, ConnectorsReport, NamedConnectorSetting,
};
pub use defaults::{HarnessModels, NewTaskDefaults, StarModel};
pub use diagnostics::{
    Diagnostics, HarnessCheck, HarnessStatus, LogSink, SetupCheck, StorageKind, StorageUsage,
    Support,
};
pub use ensemblr::{
    EnsemblrBridge, EnsemblrLinkOwner, EnsemblrLinks, EnsemblrProjectInfo, EnsemblrState,
};
pub use fix::{FixAction, Fixes, HarnessFix, InstallProgress, InstallWay};
pub use grant::{GrantAvailability, GrantStatus};
pub use handshake::PROTOCOL_VERSION;
pub use media::{BlockReason, Media, MediaProblem, MediaRequest, MediaSettings};
pub use message::{ClientFrame, Failure, FailureKind, Outcome, RequestId, ServerFrame, Update};
pub use network::{NetworkSettings, NoticeRemedy, ServerException, ServerHosts};
pub use new_task::NewTask;
pub use placement::{
    AccountMove, AccountThing, ReachPlace, ReachWarning, THIS_MACHINE, account_choice_word,
    parse_account_choice,
};
pub use project::{
    FolderPlace, FolderTarget, InstructionsPreview, MemoryFile, OutputInfo, ProjectInfo,
    ProjectMemory, ProjectOutput, TaskDirectories,
};
pub use published::PublishedCopy;
pub use question::{
    AnsweredQuestion, Question, QuestionAnswer, QuestionOption, QuestionPrompt, QuestionReply,
    QuestionResolution, RECOMMENDED, plain_label,
};
pub use request::Request;
pub use response::Response;
pub use search::{SearchHit, SnippetPart};
pub use skill::{ConciergeSkill, HarnessSkill, HarnessSkills, SkillsList};
pub use socket::{SOCKET_VARIABLE, SocketPathError, default_socket_path};
pub use storage::{
    StorageItem, StorageItemKind, StorageReport, StorageTotals, TaskStorage, TrashOutcome,
    TrashRefusal,
};
pub use task::{
    Author, Collaborator, ContextWindowUsage, Entry, EntryId, EntryKind, HeldMessage,
    HistoryCursor, HistoryPage, PermissionAnswer, PermissionPrompt, Resolution, Sharing, TaskInfo,
    TaskState, TaskStatus, TurnOutcome, WaitingChange, turn_failed_notice,
};
