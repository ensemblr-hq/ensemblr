//! Why a request failed: a code with its arguments, never a sentence
//! (ADR 0115). `Display` is the English fallback for logs and the CLI; the
//! app writes its own text for each code.

use std::path::PathBuf;

use ensemblr_core::failure::{FailureDetail, StartCause};
use ensemblr_core::review::CommitId;
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_core::worktree::MergeRefusal;
use ensemblr_core::{
    BranchName, HarnessId, Holder, NameProblem, ProjectId, Refusal, RepoPath, SessionId,
    WorkspaceId,
};
use serde::{Deserialize, Serialize};

use crate::agent::AgentFailure;
use crate::automation::AutomationFailure;
use crate::blob::BlobFailure;
use crate::chat_tab::AttachmentProblem;
use crate::control::ControlFailure;
use crate::dictation::DictationProblem;
use crate::fleet::FleetFailure;
use crate::folder::FolderFailure;
use crate::integrations::IntegrationsFailure;
use crate::memory::MemoryFailure;
use crate::moves::MoveFailure;
use crate::review::ReviewFailure;
use crate::settings::SettingsFailure;
use crate::terminals::TerminalFailure;
use crate::upload::UploadFailure;

/// The `gh` command that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GhCommand {
    /// `gh repo clone`.
    RepoClone,
    /// `gh pr view`.
    PrView,
    /// `gh pr list`.
    PrList,
    /// `gh issue view`.
    IssueView,
    /// `gh issue list`.
    IssueList,
    /// `gh repo view`.
    RepoView,
    /// `gh api user`.
    ApiUser,
}

/// The `glab` command that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlabCommand {
    /// `glab repo clone`.
    RepoClone,
    /// `glab api`, reading a merge request or its list.
    MergeRequests,
    /// `glab api`, listing issues.
    IssueList,
    /// Any other `glab api` call.
    Api,
}

/// The `git` command that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GitCommand {
    /// `git worktree add`.
    WorktreeAdd,
    /// `git worktree remove`.
    WorktreeRemove,
    /// `git worktree list`.
    WorktreeList,
    /// `git worktree prune`.
    WorktreePrune,
    /// `git branch`.
    Branch,
    /// `git fetch`.
    Fetch,
    /// `git update-ref`.
    UpdateRef,
    /// `git ls-files`.
    LsFiles,
    /// `git check-ignore`.
    CheckIgnore,
    /// One of the commands that take the archive snapshot.
    Snapshot,
    /// `git restore` of the archive snapshot.
    Restore,
    /// A read through gix.
    Read,
}

/// What archiving couldn't keep, so it removed nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capture {
    /// The `.context/` folder.
    Context,
    /// The snapshot of uncommitted and untracked work.
    Snapshot,
    /// The gitignored files the Workspace copied in.
    Files,
}

/// Why a recorded Session couldn't be resumed (spec 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResumeProblem {
    /// The Harness has no such conversation.
    NotFound,
    /// The Harness wouldn't resume it, for another reason; the daemon's
    /// log says which.
    Refused,
}

/// A Session setting the Harness can refuse to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionSetting {
    /// The model.
    Model,
    /// The Thinking level.
    ThinkingLevel,
}

/// What was wrong with the replies to Questions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplyProblem {
    /// Not one reply per Question.
    Count,
    /// A picked label isn't one of its Question's options.
    UnknownOption,
    /// A Question that takes one answer got more.
    OneAnswer,
}

/// Why a request failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Failure {
    /// The request is malformed: `field` is missing or holds a value it
    /// can't.
    #[error("invalid request: {field}")]
    InvalidRequest {
        /// The field.
        field: String,
    },
    /// This daemon doesn't do that yet.
    #[error("not supported")]
    Unsupported,
    /// The running Harness refused a supported request.
    #[error("the Harness refused the request")]
    Refused,
    /// The message opens with a bundled Factory command that the Session's
    /// Harness didn't load Ensemblr's copy of, so it wasn't sent (ADR 0284).
    #[error("/{command} isn't available in this Session")]
    CommandUnavailable {
        /// The command, without its slash.
        command: String,
    },
    /// The requested background run is no longer readable.
    #[error("background run is gone")]
    BackgroundRunGone,
    /// The Harness did not settle the interrupted turn before the Clear deadline.
    #[error("the interrupted turn did not finish in time to clear the goal")]
    GoalClearTimedOut,
    /// Something went wrong inside the daemon; its log says what.
    #[error("internal error")]
    Internal,
    /// The settings file changed since the request's starting point was read.
    #[error("the settings file changed since it was read")]
    SettingsChanged,
    /// The prompt's timeline entry could not be committed.
    #[error("couldn't save the prompt")]
    PromptNotSaved,
    /// The daemon temporarily stopped taking prompts while it installs an update.
    #[error("the daemon is installing an update; try sending the prompt again")]
    UpdateInProgress,
    /// Dictation couldn't download its model or transcribe (ADR 0142).
    #[error("{problem}")]
    Dictation {
        /// What went wrong.
        problem: DictationProblem,
    },
    /// No such Project.
    #[error("no Project {project}")]
    UnknownProject {
        /// The id asked for.
        project: ProjectId,
    },
    /// No such Workspace.
    #[error("no Workspace {workspace}")]
    UnknownWorkspace {
        /// The id asked for.
        workspace: WorkspaceId,
    },
    /// No such subscription on this connection.
    #[error("no such subscription")]
    UnknownSubscription,
    /// Another operation on the Workspace is under way.
    #[error("Workspace {workspace} is busy")]
    WorkspaceBusy {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// The picker may only remove a Workspace that has no work to keep.
    #[error("Workspace {workspace} is no longer untouched")]
    WorkspaceTouched {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// The path isn't in a git repository.
    #[error("{} is not a git repository", path.display())]
    NotARepository {
        /// The path.
        path: PathBuf,
    },
    /// The path is inside a repository, a linked worktree or a bare one,
    /// not at a checkout's root.
    #[error("{} is not the root of a checkout; that is {}", path.display(), root.display())]
    NotRepositoryRoot {
        /// The path.
        path: PathBuf,
        /// The checkout's root, or the main worktree's.
        root: PathBuf,
    },
    /// The Project still has live Workspaces.
    #[error("the Project has {count} live Workspaces")]
    ProjectHasWorkspaces {
        /// How many.
        count: u32,
    },
    /// The Project still has locked archived Workspaces.
    #[error("the Project has {count} locked archived Workspaces")]
    ProjectHasLockedWorkspaces {
        /// How many.
        count: u32,
    },
    /// The clone's destination under `repos/` exists.
    #[error("{} already exists", path.display())]
    CloneDestinationExists {
        /// The destination.
        path: PathBuf,
    },
    /// `gh` isn't installed or can't be started.
    #[error("gh is not available")]
    GhUnavailable,
    /// A `gh` command failed.
    #[error("gh {command:?} failed with status {status:?}")]
    GhFailed {
        /// Which.
        command: GhCommand,
        /// Its exit status, if it exited.
        status: Option<i32>,
    },
    /// `glab` isn't installed or can't be started.
    #[error("glab is not available")]
    GlabUnavailable,
    /// A `glab` command failed.
    #[error("glab {command:?} failed with status {status:?}")]
    GlabFailed {
        /// Which.
        command: GlabCommand,
        /// Its exit status, if it exited; or the HTTP status of a `glab api`
        /// call, when the server answered one.
        status: Option<i32>,
    },
    /// A `git` command failed.
    #[error("git {command:?} failed with status {status:?}")]
    GitFailed {
        /// Which.
        command: GitCommand,
        /// Its exit status, if it exited.
        status: Option<i32>,
    },
    /// A merge back was refused and nothing changed (ADR 0205).
    #[error("the Child worktree can't merge back ({refusal:?})")]
    MergeRefused {
        /// Why.
        refusal: MergeRefusal,
    },
    /// git refused to cut a Child worktree.
    #[error("git refused to cut the Child worktree: {message}")]
    WorktreeCutRefused {
        /// What git said.
        message: String,
    },
    /// There is no such Child worktree in the Workspace.
    #[error("there is no such Child worktree")]
    WorktreeNotFound,
    /// The branch exists neither locally nor on the remote.
    #[error("there is no branch {branch}")]
    BranchNotFound {
        /// The branch.
        branch: BranchName,
    },
    /// Another worktree has the branch checked out.
    #[error("{branch} is checked out in another worktree")]
    BranchCheckedOut {
        /// The branch.
        branch: BranchName,
        /// Who has it.
        holder: Holder,
    },
    /// A branch of that name exists already.
    #[error("a branch {branch} exists already")]
    BranchExists {
        /// The branch.
        branch: BranchName,
    },
    /// The Workspace adopted its branch, so it can't rename it.
    #[error("{branch} was adopted, so it can't be renamed")]
    BranchPinned {
        /// The branch.
        branch: BranchName,
    },
    /// Git wouldn't take the name as a branch.
    #[error("{branch:?} is not a valid branch name")]
    InvalidBranchName {
        /// The name asked for.
        branch: String,
    },
    /// The Workspace name was refused.
    #[error("invalid name: {problem}")]
    InvalidName {
        /// Why.
        problem: NameProblem,
    },
    /// No Base branch could be found, and the request needs one.
    #[error("no base branch")]
    BaseBranchMissing,
    /// No such pull request.
    #[error("no pull request #{number}")]
    PullRequestNotFound {
        /// Its number.
        number: u64,
    },
    /// The pull request comes from a repository that isn't the user's or the
    /// Project's parent. Nothing was fetched or made: the user has to agree to
    /// run `commit` first.
    #[error("pull request #{number} comes from someone else's repository")]
    ForkAsks {
        /// Its number.
        number: u64,
        /// `owner/name`; `None` when it is gone or can't be read.
        repository: Option<String>,
        /// Its author's login, empty for a deleted account.
        author: String,
        /// The head commit asked about.
        commit: CommitId,
    },
    /// No such issue.
    #[error("no issue #{number}")]
    IssueNotFound {
        /// Its number.
        number: u64,
    },
    /// The repository's open, unassigned issues don't hold this one any
    /// more: it was closed or assigned since another Machine listed it.
    #[error("issue #{number} isn't open and unassigned")]
    IssueNotOpen {
        /// Its number.
        number: u64,
    },
    /// The worktree's destination exists, and was left alone.
    #[error("{} already exists", path.display())]
    DestinationExists {
        /// The destination.
        path: PathBuf,
    },
    /// The Workspace is archived already.
    #[error("the Workspace is archived already")]
    AlreadyArchived,
    /// The Workspace isn't archived.
    #[error("the Workspace isn't archived")]
    NotArchived,
    /// The archived Workspace is locked against bulk deletion.
    #[error("the Workspace is locked")]
    WorkspaceLocked,
    /// Continuing needs the Workspace's pull request merged; it has none,
    /// or it is open or closed (ADR 0156).
    #[error("the Workspace's pull request hasn't merged")]
    NotMerged,
    /// Continuing would rewrite files with uncommitted changes, so nothing
    /// changed: commit or discard them, then continue again (ADR 0156).
    #[error("continuing would overwrite uncommitted changes to {} files", .files.len())]
    UncommittedWouldBeOverwritten {
        /// The files.
        files: Vec<RepoPath>,
    },
    /// Archiving couldn't keep something, so it removed nothing.
    #[error("couldn't keep the Workspace's {what:?}, so nothing was removed")]
    CaptureFailed {
        /// What.
        what: Capture,
    },
    /// The settings writer needs a live Workspace's worktree; it never
    /// writes into the Project's own checkout.
    #[error("the Workspace has no worktree to write settings into")]
    NoLiveWorkspace,
    /// The settings file doesn't parse, so it was left alone.
    #[error("{} doesn't parse", path.display())]
    SettingsUnparseable {
        /// The file.
        path: PathBuf,
    },
    /// The path is one Ensemblr never touches (ADR 0106).
    #[error("{} belongs to another app, such as Concierge", path.display())]
    ForbiddenPlace {
        /// The path.
        path: PathBuf,
    },
    /// No such Session.
    #[error("no Session {session}")]
    UnknownSession {
        /// The Session.
        session: SessionId,
    },
    /// The model id names no Harness (ADR 0110).
    #[error("no Harness runs the model {model:?}")]
    UnknownModel {
        /// The model id.
        model: String,
    },
    /// The Harness can't run here: not installed, not signed in, or the
    /// fake without `ENSEMBLR_FAKE_HARNESS=1`.
    #[error("{} isn't available", harness.word())]
    HarnessUnavailable {
        /// The Harness.
        harness: HarnessId,
    },
    /// The Session has no Harness running, so it can't take that: it
    /// exited, or the daemon restarted since (phase 6 resumes it).
    #[error("Session {session} isn't running")]
    SessionNotRunning {
        /// The Session.
        session: SessionId,
    },
    /// The Harness didn't start; the daemon's log says why.
    #[error("{} didn't start", harness.word())]
    HarnessStartFailed {
        /// The Harness.
        harness: HarnessId,
        /// Why it did not start.
        #[serde(default)]
        cause: StartCause,
        /// The Harness’s detail about the failure, when available.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<FailureDetail>,
    },
    /// The Session was closed.
    #[error("Session {session} is closed")]
    SessionClosed {
        /// The Session.
        session: SessionId,
    },
    /// A Session stays on its Harness for life, and that model runs on
    /// another (ADR 0110).
    #[error("{model:?} runs on {}", harness.word())]
    ModelOnOtherHarness {
        /// The model id.
        model: String,
        /// The Harness it runs on.
        harness: HarnessId,
    },
    /// The Harness can't branch a Session (spec 6).
    #[error("{} can't branch a Session", harness.word())]
    BranchUnsupported {
        /// The Harness.
        harness: HarnessId,
    },
    /// The entry isn't a user prompt of the Session.
    #[error("entry {} isn't a prompt to branch at", seq.0)]
    BranchPointMissing {
        /// The entry.
        seq: TimelineSeq,
    },
    /// The Session couldn't be resumed, so nothing started: it never
    /// starts a fresh conversation in its place (spec 5).
    #[error("{} couldn't resume the Session ({reason:?})", harness.word())]
    ResumeFailed {
        /// The Harness.
        harness: HarnessId,
        /// Why.
        reason: ResumeProblem,
        /// The Harness’s detail about the refusal, when available.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<FailureDetail>,
    },
    /// The Harness refused a change to one of the Session's settings.
    #[error("{} refused the {setting:?} change", harness.word())]
    ChangeRefused {
        /// The Harness.
        harness: HarnessId,
        /// The setting that was refused.
        setting: SessionSetting,
        /// The Harness’s detail about the refusal, when available.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<FailureDetail>,
    },
    /// The Harness didn't answer a control request in time.
    #[error("{} didn't answer in time", harness.word())]
    HarnessTimedOut {
        /// The Harness.
        harness: HarnessId,
    },
    /// No turn of the Session waits on a rate limit with a known reset.
    #[error("Session {session} has no rate limit with a known reset waiting")]
    NoResetWaiting {
        /// The Session.
        session: SessionId,
    },
    /// A turn runs, and the Workspace blocks follow-ups (spec 8).
    #[error("a turn runs")]
    TurnRunning,
    /// No such permission request or Questions wait.
    #[error("no request {request:?} waits for an answer")]
    UnknownPrompt {
        /// The request's id.
        request: String,
    },
    /// The replies don't fit the Questions.
    #[error("the replies don't fit the Questions ({problem:?})")]
    InvalidReply {
        /// How.
        problem: ReplyProblem,
    },
    /// An attachment couldn't be stored (phase 8).
    #[error("the attachment couldn't be stored ({problem:?})")]
    Attachment {
        /// Why.
        problem: AttachmentProblem,
    },
    /// The user named the Workspace, so nothing renames it automatically
    /// again (Ensemblr 0.2 ADR 0050).
    #[error("the Workspace's name is the user's")]
    NotNameable,
    /// A terminal request failed (phase 9).
    #[error(transparent)]
    Terminal(TerminalFailure),
    /// A review, diff or pull request code (phase 10).
    #[error(transparent)]
    Review(ReviewFailure),
    /// A Plan Mode, AFK, plan, checkpoint, linked directory or compute
    /// queue code (phase 11).
    #[error(transparent)]
    Agent(AgentFailure),
    /// A control-layer code (phase 12).
    #[error(transparent)]
    Control(ControlFailure),
    /// A keyring, Linear, Infisical, Secret row or Tracker code (phase 14).
    #[error(transparent)]
    Integrations(IntegrationsFailure),
    /// A read of a place on the disk was refused (ADR 0193).
    #[error(transparent)]
    Blob(BlobFailure),
    /// An upload request was refused (ADR 0193).
    #[error(transparent)]
    Upload(UploadFailure),
    /// A Move request was refused (ADR 0194).
    #[error(transparent)]
    Move(MoveFailure),
    /// A Fleet request was refused (ADR 0195).
    #[error(transparent)]
    Fleet(FleetFailure),
    /// An automation request was refused (ADR 0250).
    #[error(transparent)]
    Automation(AutomationFailure),
    /// A shared memory request was refused.
    #[error(transparent)]
    Memory(MemoryFailure),
    /// A folder couldn't be listed (ADR 0193).
    #[error(transparent)]
    Folder(FolderFailure),
    /// Phase 15's.
    #[serde(untagged)]
    #[error(transparent)]
    Settings(SettingsFailure),
}

impl From<Refusal> for Failure {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::BranchCheckedOut { branch, holder } => {
                Self::BranchCheckedOut { branch, holder }
            }
            Refusal::BranchNotFound { branch } => Self::BranchNotFound { branch },
            Refusal::BranchPinned { branch } => Self::BranchPinned { branch },
        }
    }
}
