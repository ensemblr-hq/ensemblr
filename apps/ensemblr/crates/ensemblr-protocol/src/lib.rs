//! The wire between Ensemblr's daemon and its clients over the local
//! socket (ADR 0105; Concierge ADR 0003, 0012).
//!
//! Internal: only `ensemblr-daemon` and `ensemblr-client` depend on this
//! crate. The app and the CLI go through `ensemblr-client`.
//!
//! - Each message is one frame: a 4-byte big-endian length, then that many
//!   bytes of JSON.
//! - A connection opens with a handshake in which the client names the
//!   protocol version it speaks.
//! - Then the client sends [`ClientFrame`]s, each a [`Request`] with an id,
//!   and the daemon answers each with a [`ServerFrame::Response`] under the
//!   same id.
//! - [`Request::SubscribeWorkspaces`], [`Request::SubscribeWorkspace`] and
//!   [`Request::SubscribeSession`] open subscriptions: the summaries of
//!   every Workspace and Session, one Workspace's detail, or one Session in
//!   full, so a client pays only for what it shows (ADR 0108). The daemon
//!   pushes [`ServerFrame::Update`]s for them, coalesced, until
//!   [`Request::Unsubscribe`] or a disconnect.
//!
//! Phase 15's requests, answers, updates, failures and notices are in
//! [`settings`], each behind one variant of the shared enum; phase 11's
//! (modes, plans, checkpoints, linked directories, the compute queue) in
//! `agent`, behind [`Request::Agent`] and its siblings; phase 12's (the
//! control layer's confirmations, focus requests and status) in `control`,
//! behind [`Request::Control`]; phase 14's (the keyring, Linear, Infisical, Secret rows,
//! the Backlog's Tracker issues) in `integrations`, behind
//! [`Request::Integrations`] and its siblings; dictation's (ADR 0142) in
//! `dictation`, behind [`Request::Dictation`]; the Fleet's (ADR 0190, 0195)
//! in `fleet`, behind [`Request::Fleet`], with the tunnel socket's two lines.
//!
//! Whatever a person reads is a code with arguments, never a sentence
//! ([`Failure`], [`Notice`], ADR 0115). Each code's `Display` is the
//! English fallback for logs and the CLI.

mod activity;
mod agent;
mod automation;
mod blob;
mod chat_tab;
mod control;
mod dictation;
mod failure;
mod fleet;
mod folder;
pub mod frame;
pub mod handshake;
mod harness;
mod info;
mod integrations;
mod media;
mod memory;
mod message;
mod moves;
mod notice;
pub mod pipe;
pub mod places;
mod request;
mod response;
mod review;
mod session;
pub mod settings;
pub mod start;
mod terminals;
#[cfg(feature = "test-support")]
pub mod testing;
mod upload;

pub use activity::{
    ActivityBrief, BackgroundKind, BackgroundOutput, BackgroundStatus, BackgroundTask,
    BackgroundTaskView, GoalCapability, GoalChange, GoalStatus, GoalView, LiveStatus,
    SessionActivity, SessionCapabilities, StopProblem, TaskUsage,
};
pub use agent::{
    AgentFailure, AgentRequest, AgentResponse, AgentUpdate, CheckpointInfo, CheckpointPreview,
    JobDetail, JobHistory, JobState, JobUsage, JobView, PastOutcome, PastRun, PlanAnswer,
};
pub use automation::{
    ARCHIVE_CHECK_REASON, AutomationFailure, AutomationHost, AutomationList, AutomationRequest,
    AutomationResponse, AutomationRunView, AutomationUpdate, AutomationView, GiveUpScope, LOG_MAX,
    LeftOut, LeftOutReason, MachineGiveUp, MachineRef, PickedUp, PickedUpState, PickupIssue,
    PickupLinks, PickupNotice, PickupReport, PickupRepository, PickupStatus, RepositoryHost,
    RunOutcome, ShownMachines, StartProblem, Stopping,
};
pub use blob::{
    BLOB_CHUNK_MAX, BlobChunk, BlobFailure, BlobHash, BlobPlace, BlobRequest, BlobStat,
};
pub use chat_tab::{
    AttachmentProblem, AttachmentSource, ChatTabRequest, ChatTabResponse, FileMatch, IndexState,
    SEARCH_MAX, SavedSummary,
};
pub use control::{
    ConciergeNotification, ConfirmationKind, ControlFailure, ControlRequest, ControlResponse,
    ControlStatus, ControlUpdate, FocusPanel, FocusTarget, OpenView, PendingConfirmation,
    WorkOnIssue,
};
pub use dictation::{
    AUDIO_RATE, DictationProblem, DictationRequest, DictationStatus, ModelStatus, SpeechModel,
    SpeechModelId, decode_audio, encode_audio,
};
pub use ensemblr_core::fleet::{
    FleetList, FleetMember, HostnameProblem, Listen, ListenSetting, MachineKey, Removal,
};
pub use failure::{
    Capture, Failure, GhCommand, GitCommand, GlabCommand, ReplyProblem, ResumeProblem,
    SessionSetting,
};
pub use fleet::{
    FleetFailure, FleetItem, FleetRequest, FleetResponse, FleetView, ItemValue, TUNNEL_LINE_MAX,
    TUNNEL_MAGIC, TunnelAnswer, TunnelFailure, TunnelRequest, parse_tunnel_line, tunnel_line,
};
pub use folder::{FolderEntry, FolderEntryKind, FolderFailure, FolderListing};
pub use handshake::PROTOCOL_VERSION;
pub use harness::{HarnessInfo, Readiness, VersionFit};
pub use info::{
    BranchInfo, ChangeTotals, DaemonStatus, FileChange, FileStatus, ForgeInfo, IssueInfo,
    IssuePage, LineCounts, ProjectInfo, PullRequestInfo, PullRequestState, SetupState,
    WatchProblem, WatchState, WorkState, WorkspaceDetail, WorkspacePickup, WorkspaceSummary,
    WorktreeSummary,
};
pub use integrations::{
    AccountFailure, AccountMatch, Assignee, AssigneeTick, ContainerChoice, Edit, FleetSharing,
    ForgeIssueDetail, ForgeIssueField, ForgeIssueList, ForgeIssueOutcome, ForgeIssuePatch,
    ForgeIssueRefusal, ForgeIssueRights, ForgeIssueRow, ForgeListing, ForgeRepository,
    InfisicalAccountInfo, InfisicalEnvironment, InfisicalLinkStatus, InfisicalNarrowed,
    InfisicalProblem, InfisicalProject, IntegrationsFailure, IntegrationsInfo, IntegrationsNotice,
    IntegrationsRequest, IntegrationsResponse, IntegrationsUpdate, IssueComment, IssueDetail,
    IssueLinksInfo, IssueMetadata, IssuePatch, IssueScope, KaneoAccountInfo, KaneoAccountState,
    KaneoCredentialKind, KaneoOrganization, KaneoRelay, KeyringProblem, KeyringState,
    LinearAccountInfo, LinearRelay, LinearScriptKind, LinearScriptState, LinkAccount, LinkChoice,
    LinkOrigin, LinkReach, LinkRow, LinkSource, LinkState, Listed, NamedChoice, SecretRow,
    SecretRowReach, SecretValue, SignInExport, SignInRef, SourceFreshness, SourceProblem,
    StateChoice, TrackerAccountState, TrackerFilter, TrackerLinksInfo, TrackerProblem,
    TrackerSource,
};
pub use media::{BlockReason, Media, MediaProblem, MediaRequest};
pub use memory::{
    DraftProblem, Memory, MemoryDraft, MemoryFailure, MemoryGroup, MemoryId, MemoryInfo,
    MemoryKind, MemoryList, MemoryPlace, MemoryRequest, MemoryResponse, MemoryRow, MemorySwitch,
    MemoryUpdate, SavedBy,
};
pub use message::{ClientFrame, Outcome, RequestId, ServerFrame, Update};
pub use moves::{
    MoveBusy, MoveCheck, MoveFailure, MoveManifest, MovePrepared, MoveRequest, MoveResponse,
    MoveState, PendingArrival,
};
pub use notice::{ForkedBecause, KeptBecause, Notice, RefreshSkip};
pub use request::{NewWorkspace, Request, SourceRequest};
pub use response::Response;
pub use review::*;
pub use session::{
    ContextUsage, ContinueAt, DaemonMetrics, LAST_LINE_MAX, LiveBlock, LiveKind, McpServerInfo,
    NewSession, PendingApproval, PendingQuestion, ProblemKind, QuestionAnswer, QuestionReply,
    QueuedMessage, SessionChange, SessionDetail, SessionProblem, SessionState, SessionSummary,
    SessionView, SlashCommandInfo, Taken, TimelinePage, TimelinePrompt,
};
pub use terminals::{
    Dock, Running, StartTerminal, TerminalFailure, TerminalInfo, TerminalOp, TerminalRequest,
    TerminalResponse,
};
pub use upload::{UploadFailure, UploadRequest, UploadStarted};

pub use ensemblr_base::{
    build::{PackageManager, UpdatePolicy},
    update::{
        UpdateBlocked, UpdateProgress, UpdateRequest, UpdateRestart, UpdateSnapshot, UpdateState,
    },
};

#[cfg(test)]
mod update_wire_tests {
    use super::{Request, Response};
    use ensemblr_base::update::{UpdateRequest, UpdateRestart};

    #[test]
    fn an_extracted_appimage_has_a_distinct_manual_download_reason() {
        let json =
            serde_json::to_value(ensemblr_base::update::UpdateBlocked::ExtractedAppImage).unwrap();
        assert_eq!(json, serde_json::json!("extracted_app_image"));
    }

    #[test]
    fn restart_confirmation_round_trips() {
        let request = Request::Updates(UpdateRequest::Restart {
            version: "0.3.1".into(),
            approved: 2,
        });
        let json = serde_json::to_string(&request).unwrap();
        assert!(
            serde_json::from_str::<Request>(&json.replace(r#""approved":2"#, r#""force":true"#))
                .is_err()
        );
        assert!(matches!(
            serde_json::from_str::<Request>(&json).unwrap(),
            Request::Updates(UpdateRequest::Restart { version, approved: 2 }) if version == "0.3.1"
        ));
        let response = Response::UpdateRestart(UpdateRestart::TurnsRunning { count: 2 });
        let json = serde_json::to_string(&response).unwrap();
        assert!(matches!(
            serde_json::from_str::<Response>(&json).unwrap(),
            Response::UpdateRestart(UpdateRestart::TurnsRunning { count: 2 })
        ));
    }
}
