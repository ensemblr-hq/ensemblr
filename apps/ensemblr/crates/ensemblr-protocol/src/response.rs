//! What the daemon answers.

use serde::{Deserialize, Serialize};

use ensemblr_core::bundle::GitOid;
use ensemblr_core::catalogue::Catalogue;
use ensemblr_core::followup::Disposition;

use crate::activity::BackgroundOutput;
use crate::agent::AgentResponse;
use crate::automation::AutomationResponse;
use crate::blob::{BlobChunk, BlobStat};
use crate::chat_tab::ChatTabResponse;
use crate::control::ControlResponse;
use crate::cutover::CutoverResponse;
use crate::dictation::DictationStatus;
use crate::fleet::FleetResponse;
use crate::folder::FolderListing;
use crate::harness::HarnessInfo;
use crate::info::{
    BranchInfo, DaemonStatus, IssueInfo, ProjectInfo, PullRequestInfo, WorkspaceDetail,
    WorkspaceSummary, WorktreeSummary,
};
use crate::integrations::IntegrationsResponse;
use crate::media::Media;
use crate::moves::MoveResponse;
use crate::notice::Notice;
use crate::review::ReviewResponse;
use crate::session::{DaemonMetrics, SessionSummary, SessionView, TimelinePage, TimelinePrompt};
use crate::settings::SettingsResponse;
use crate::terminals::TerminalResponse;
use crate::upload::UploadStarted;

/// An answer. [`crate::Request`] says which request gets which.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    /// Current state of local application updates.
    UpdateSnapshot(ensemblr_base::update::UpdateSnapshot),
    /// Disposition of an update installation request.
    UpdateRestart(ensemblr_base::update::UpdateRestart),
    /// The queued message taken for editing, or none if it has already left.
    TakenQueued {
        /// The whole message, including attachments and links.
        message: Option<ensemblr_core::message::Message>,
    },
    /// It's done.
    Done,
    /// The output tail read for one background task.
    BackgroundOutput(BackgroundOutput),
    /// The daemon's status.
    Status {
        /// The status.
        status: DaemonStatus,
    },
    /// A phase 17 cutover answer.
    Cutover(CutoverResponse),
    /// Every Project, by name.
    Projects {
        /// The Projects.
        projects: Vec<ProjectInfo>,
    },
    /// One Project.
    Project {
        /// The Project.
        project: ProjectInfo,
    },
    /// A Project's branches, its default branch first, then the newest tip
    /// first.
    Branches {
        /// The branches.
        branches: Vec<BranchInfo>,
    },
    /// A Project's open pull requests, the most recently updated first.
    PullRequests {
        /// The pull requests.
        pull_requests: Vec<PullRequestInfo>,
    },
    /// A Project's open GitHub issues, the most recently updated first.
    Issues {
        /// The issues.
        issues: Vec<IssueInfo>,
    },
    /// Workspaces, by Project and then name.
    Workspaces {
        /// The Workspaces.
        workspaces: Vec<WorkspaceSummary>,
    },
    /// One Workspace, after a change, with what didn't go as asked.
    Workspace {
        /// The Workspace as it is now.
        summary: WorkspaceSummary,
        /// What went differently, in order.
        notices: Vec<Notice>,
    },
    /// A Workspace was archived.
    Archived {
        /// The Workspace as it is now.
        summary: WorkspaceSummary,
        /// How many bytes removing its worktree freed.
        bytes_reclaimed: u64,
        /// What went differently, in order.
        notices: Vec<Notice>,
    },
    /// A summaries subscription opened, with everything as it is now.
    WorkspacesSubscribed {
        /// Every Project.
        projects: Vec<ProjectInfo>,
        /// Every Workspace, live and archived.
        workspaces: Vec<WorkspaceSummary>,
        /// Every Session.
        sessions: Vec<SessionSummary>,
        /// Every Harness.
        harnesses: Vec<HarnessInfo>,
    },
    /// A detail subscription opened, with the Workspace as it is now.
    WorkspaceSubscribed {
        /// The Workspace.
        detail: Box<WorkspaceDetail>,
    },
    /// A Child worktree was cut.
    WorktreeCut {
        /// The new Child worktree.
        summary: WorktreeSummary,
        /// How many uncommitted paths the root worktree holds: the child
        /// was cut from its HEAD, so none of them are in it.
        root_uncommitted: u32,
    },
    /// A Child worktree was merged back and removed.
    WorktreeMerged {
        /// The commit the root's branch points at now.
        commit: GitOid,
        /// How many files the merge changed in the root.
        files_changed: u32,
        /// The files it changed, the first few hundred, as paths in the
        /// root.
        files: Vec<String>,
    },
    /// A Child worktree was discarded.
    WorktreeDiscarded {
        /// The ref that keeps its work, `refs/ensemblr/...`.
        snapshot_ref: String,
    },
    /// A Session was opened, or branched, and its first message sent.
    SessionStarted {
        /// The Session as it is now.
        summary: SessionSummary,
    },
    /// A Session, after a change.
    Session {
        /// The Session as it is now.
        summary: SessionSummary,
    },
    /// A message was taken.
    Sent {
        /// What the daemon did with it.
        disposition: Disposition,
    },
    /// A Session was closed.
    Closed {
        /// How many queued messages went with it.
        dropped: u32,
    },
    /// A page of a Session's timeline.
    Timeline {
        /// The page.
        page: TimelinePage,
    },
    /// Every prompt of a Session's timeline, oldest first.
    Prompts {
        /// The prompts.
        prompts: Vec<TimelinePrompt>,
    },
    /// A chat tab's answer (phase 8).
    ChatTab(ChatTabResponse),
    /// Every Harness.
    Harnesses {
        /// The Harnesses, in the daemon's order.
        harnesses: Vec<HarnessInfo>,
    },
    /// The model catalogue.
    Models {
        /// The catalogue.
        catalogue: Catalogue,
    },
    /// A Session subscription opened, with the Session as it is now.
    SessionSubscribed {
        /// The Session.
        view: Box<SessionView>,
    },
    /// The daemon's counters.
    Metrics {
        /// The counters.
        metrics: DaemonMetrics,
    },
    /// An answer about terminals (phase 9).
    Terminal(TerminalResponse),
    /// An answer to a [`crate::Request::Review`] (phase 10).
    Review(ReviewResponse),
    /// An answer to a [`crate::Request::Agent`] (phase 11).
    Agent(AgentResponse),
    /// An answer to a [`crate::Request::Control`] (phase 12).
    Control(ControlResponse),
    /// An answer to a [`crate::Request::Integrations`] (phase 14).
    Integrations(IntegrationsResponse),
    /// What a reference in an answer shows as (ADR 0132).
    Media {
        /// It.
        media: Media,
    },
    /// Where dictation stands.
    Dictation {
        /// Its status.
        status: DictationStatus,
    },
    /// What a recording said.
    Transcribed {
        /// The words, trimmed.
        text: String,
    },
    /// What a place on the disk is (ADR 0193).
    BlobStat(BlobStat),
    /// Bytes of a place on the disk (ADR 0193).
    BlobChunk(BlobChunk),
    /// An upload began (ADR 0193).
    UploadStarted(UploadStarted),
    /// An answer about a Move (ADR 0194).
    Move(MoveResponse),
    /// An answer about the Fleet (ADR 0195).
    Fleet(FleetResponse),
    /// An answer about a Project's automations (ADR 0250).
    Automation(AutomationResponse),
    /// A folder's contents (ADR 0193).
    Folder(FolderListing),
    /// The daemon's log, oldest line first.
    LogTail {
        /// The lines, redacted.
        lines: Vec<String>,
        /// They came from the system's journal, not from the daemon's log
        /// file.
        journal: bool,
    },
    /// Phase 15's answers.
    #[serde(untagged)]
    Settings(SettingsResponse),
}
