//! What a client asks the daemon.

use ensemblr_core::AutomationName;
use ensemblr_core::automation::declaration::Automation;
use std::collections::BTreeMap;
use std::path::PathBuf;

use ensemblr_core::followup::SendHow;
use ensemblr_core::integrations::{LinearAccountId, LinearIssueId};
use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::message::{Message, PromptId, TakeId};
use ensemblr_core::permission::{ApprovalAnswer, PermissionMode};
use ensemblr_core::review::CommitId;
use ensemblr_core::settings::{Infisical, Scripts};
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_core::{BoardColumn, ProjectId, SessionId, ThinkingLevel, WorkspaceId, WorktreeId};
use serde::{Deserialize, Serialize};

use crate::activity::GoalChange;
use crate::agent::AgentRequest;
use crate::automation::AutomationRequest;
use crate::blob::BlobRequest;
use crate::chat_tab::ChatTabRequest;
use crate::control::ControlRequest;
use crate::dictation::DictationRequest;
use crate::fleet::FleetRequest;
use crate::integrations::IntegrationsRequest;
use crate::media::MediaRequest;
use crate::memory::MemoryRequest;
use crate::message::RequestId;
use crate::moves::MoveRequest;
use crate::review::ReviewRequest;
use crate::session::{NewSession, QuestionAnswer};
use crate::settings::SettingsRequest;
use crate::terminals::TerminalRequest;
use crate::upload::UploadRequest;

/// A request. The comment on each names the [`crate::Response`] it gets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    /// Inspect or control local application updates.
    Updates(ensemblr_base::update::UpdateRequest),
    /// The daemon's version, process and places → `Status`.
    Status,
    /// Stop the daemon → `Done`, then it shuts down.
    Stop,
    /// Every Project → `Projects`.
    ListProjects,
    /// Open the git checkout at `path` in place; opening it again returns
    /// the same Project → `Project`.
    AddProject {
        /// The checkout's root.
        path: PathBuf,
    },
    /// Open or clone a repository → `Project`. An absolute path or a
    /// `file://` URL opens that checkout in place. A whole `https://`,
    /// `ssh://` or `git@host:path` address on any host is cloned with
    /// `git clone` as written; an `owner/repo` or `host/path` shorthand with
    /// its forge's CLI (`gh repo clone`, `glab repo clone`). The clone goes
    /// into `<root>/repos/<repo-slug>`, or into `destination/<repo-slug>`.
    /// Over a connection, the clone's log comes first as `clone_progress`
    /// updates under this request's id.
    CloneProject {
        /// A path, a URL or a shorthand: `owner/repo`, `host/group/name`.
        repository: String,
        /// The folder the clone goes in, instead of `<root>/repos/` (phase
        /// 15: the wizard's Location).
        destination: Option<PathBuf>,
    },
    /// Clones a repository path on an explicit forge host through its signed-in
    /// CLI, falling back to plain git when the CLI is unavailable or signed out.
    CloneHostedProject {
        /// The forge authority, including a non-default HTTPS port if needed.
        host: String,
        /// The repository path, without a scheme or authority.
        repository: String,
        /// The parent folder, or the root's repos folder when absent.
        #[serde(default)]
        destination: Option<PathBuf>,
    },
    /// Forget a Project; its files stay. Refused while it has live
    /// Workspaces → `Done`.
    RemoveProject {
        /// The Project.
        project: ProjectId,
    },
    /// A Project's local and remote-tracking branches, as its root clone
    /// has them, without fetching: its default branch first, then the
    /// newest tip first → `Branches`.
    ListBranches {
        /// The Project.
        project: ProjectId,
    },
    /// A Project's open pull requests, from `gh pr list`, the most
    /// recently updated first → `PullRequests`.
    ListPullRequests {
        /// The Project.
        project: ProjectId,
        /// Merged and closed ones too, as the composer's `#` lists them.
        every_state: bool,
        /// GitHub's search words (a number finds that pull request), empty
        /// for every one.
        search: String,
    },
    /// A Project's GitHub issues, open and closed, assigned or not, from
    /// `gh issue list`, the most recently updated first → `Issues`. The
    /// composer's `#` asks it.
    ListIssues {
        /// The Project.
        project: ProjectId,
        /// GitHub's search words, empty for every issue.
        search: String,
    },
    /// Workspaces, of one Project or all → `Workspaces`.
    ListWorkspaces {
        /// Only this Project's.
        project: Option<ProjectId>,
        /// Archived ones instead of live ones.
        archived: bool,
    },
    /// Create a Workspace → `Workspace`, with notices.
    CreateWorkspace(NewWorkspace),
    /// Rename a Workspace, its branch, or both; a user rename stops all
    /// automatic naming → `Workspace`.
    RenameWorkspace {
        /// The Workspace.
        workspace: WorkspaceId,
        /// Its new name.
        name: Option<String>,
        /// Its branch's new name.
        branch: Option<String>,
    },
    /// Name a Workspace provisionally from its first prompt (Ensemblr 0.2
    /// ADR 0050); a Workspace that isn't nameable keeps its name, with a
    /// `name_kept` notice → `Workspace`.
    ProposeName {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The prompt.
        prompt: String,
    },
    /// Move a Workspace to a Board column, or to another place in its own,
    /// before the card `before` or at the column's end → `Workspace`
    /// (phase 7: the Board's order is the daemon's).
    SetColumn {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The column.
        column: BoardColumn,
        /// The card it goes before; `None` puts it last.
        before: Option<WorkspaceId>,
    },
    /// Pin or unpin a Workspace → `Workspace`.
    SetPinned {
        /// The Workspace.
        workspace: WorkspaceId,
        /// Whether it is pinned.
        pinned: bool,
    },
    /// Lock or unlock an archived Workspace → `Workspace`.
    SetLocked {
        /// The archived Workspace.
        workspace: WorkspaceId,
        /// Whether it is locked.
        locked: bool,
    },
    /// Archive a Workspace: keep its work, remove its worktree →
    /// `Archived`.
    ArchiveWorkspace {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Put an archived Workspace's worktree back → `Workspace`.
    RestoreWorkspace {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Move a Workspace whose pull request merged onto a numbered successor
    /// branch, forked from its freshly fetched Base branch → `Workspace`
    /// (ADR 0156).
    ContinueWorkspace {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Delete a Workspace for good: its archive, worktree, cut branch and
    /// record → `Done`. The CLI asks for `--yes` before it sends this.
    DeleteWorkspace {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Delete only while archived and unlocked → `Done`.
    DeleteUnlockedWorkspace {
        /// The Workspace selected for bulk deletion.
        workspace: WorkspaceId,
    },
    /// Delete only while the Workspace has no Sessions or current git changes → `Done`.
    DeleteUntouchedWorkspace {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Write `[scripts]` into the live Workspace's `.ensemblr/settings.toml`
    /// → `Workspace`.
    WriteScripts {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The scripts.
        scripts: Scripts,
    },
    /// Write `[infisical]` into the live Workspace's
    /// `.ensemblr/settings.toml`, or remove it → `Workspace`.
    WriteInfisical {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The block, or `None` to remove it.
        infisical: Option<Infisical>,
    },
    /// Write automation blocks into the live Workspace's
    /// `.ensemblr/settings.toml` → `Workspace`. Refused as `settings_changed`
    /// when the file no longer holds `was`, and as `invalid_request` when the
    /// parser wouldn't read `next` back.
    WriteAutomations {
        /// The Workspace.
        workspace: WorkspaceId,
        /// What the user started from.
        was: BTreeMap<AutomationName, Automation>,
        /// What the user wants there.
        next: BTreeMap<AutomationName, Automation>,
    },
    /// Set or clear one of the user's personal overrides for a Project,
    /// kept on this Machine only → `Done`.
    SetPersonalSetting {
        /// The Project.
        project: ProjectId,
        /// The setting.
        setting: PersonalSetting,
    },
    /// Open a Session in a live Workspace on the Harness its model runs on
    /// (ADR 0110), and send it its first message if it has one →
    /// `SessionStarted`.
    StartSession(NewSession),
    /// Send a Session a message: it starts a turn, or, while one runs,
    /// does what config.json's `followUpBehavior` says, unless `how` asks
    /// for a Steer or the queue → `Sent`. A recorded Session whose Harness
    /// doesn't run starts it again, resumed (spec 5). A message whose
    /// tokens don't fit its text is refused as `invalid_request` (field
    /// `message`).
    SendMessage {
        /// The Session.
        session: SessionId,
        /// The message, with its attachments (phase 8).
        message: Message,
        /// What it does while a turn runs.
        how: SendHow,
        /// The id the client picked for it, which its recorded
        /// `UserPrompt` carries back, so the copy the client shows while
        /// it is on its way becomes the recorded one (r12); `None` sends
        /// it as before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prompt_id: Option<PromptId>,
    },
    /// Ends the Harness process so the Session can resume on its next message.
    RestartHarness {
        /// The Session.
        session: SessionId,
    },
    /// Sets whether the Session continues at its current rate limit reset.
    ContinueAtReset {
        /// The Session.
        session: SessionId,
        /// Whether to arm the continue.
        on: bool,
    },
    /// Stop the turn a Session runs; its queue is held → `Done`.
    InterruptSession {
        /// The Session.
        session: SessionId,
    },
    /// Stop one background task → `Done`.
    StopBackground {
        /// The Session.
        session: SessionId,
        /// The Harness's id for the task.
        task: String,
        /// The run token supplied with the task.
        run: String,
    },
    /// Move the shell command a tool call runs to the background, so the turn
    /// goes on → `Done`, also when the command already ended or moved.
    MoveToBackground {
        /// The Session.
        session: SessionId,
        /// The call, from `SessionActivity::foreground_calls`.
        call: String,
    },
    /// Read one background task's output tail → `BackgroundOutput`.
    ReadBackgroundOutput {
        /// The Session.
        session: SessionId,
        /// The Harness's id for the task.
        task: String,
        /// The run token supplied with the task.
        run: String,
    },
    /// Apply the user's requested goal change → `Done`.
    ChangeGoal {
        /// The Session.
        session: SessionId,
        /// The requested change.
        change: GoalChange,
    },
    /// Close a Session: its Harness stops and its queue is dropped →
    /// `Closed`.
    CloseSession {
        /// The Session.
        session: SessionId,
    },
    /// Reopen a closed Session from the Closed tabs list: its tab comes
    /// back last, and its Harness resumes on its next message → `Session`.
    /// An open Session answers as it is.
    ReopenSession {
        /// The Session.
        session: SessionId,
    },
    /// Branch a Session at one of its user prompts: a new Session that
    /// keeps everything before it → `SessionStarted`, or
    /// `branch_unsupported`. The branch's summary lands before its Harness
    /// has started, so the app's tab for it fills in at once.
    BranchSession {
        /// The Session.
        session: SessionId,
        /// The prompt's entry.
        at: TimelineSeq,
        /// The id the branch takes, which no Session has; `None` lets the
        /// daemon pick. The app names it, so its tab for the branch knows
        /// the summary when it lands before the answer.
        id: Option<SessionId>,
    },
    /// Move a Session to another model of its Harness → `Session`.
    SetSessionModel {
        /// The Session.
        session: SessionId,
        /// The model id; `None` for the Harness's default.
        model: Option<String>,
    },
    /// Promote a sub-agent to an Orchestrator → `Session`: a turn that
    /// runs stops, its Harness restarts as a root on the next message,
    /// and the Session that spawned it no longer owns it. An Orchestrator
    /// answers as it is.
    PromoteSession {
        /// The Session.
        session: SessionId,
    },
    /// Change a Session's thinking level → `Session`.
    SetSessionThinking {
        /// The Session.
        session: SessionId,
        /// The level; `None` for the model's default.
        thinking: Option<ThinkingLevel>,
    },
    /// Name a Session's chat tab → `Session`.
    RenameSession {
        /// The Session.
        session: SessionId,
        /// Its name.
        name: String,
    },
    /// The user has read a Session up to its latest entry → `Done`.
    MarkRead {
        /// The Session.
        session: SessionId,
    },
    /// Answer a permission request → `Done`.
    AnswerApproval {
        /// The Session.
        session: SessionId,
        /// The request's id.
        request: String,
        /// The answer.
        answer: ApprovalAnswer,
    },
    /// Answer Questions, or decline to → `Done`.
    AnswerQuestion {
        /// The Session.
        session: SessionId,
        /// The request's id.
        request: String,
        /// The answer.
        answer: QuestionAnswer,
    },
    /// Replace a Session's queue: reorder, edit and remove at once →
    /// `Done`.
    EditQueue {
        /// The Session.
        session: SessionId,
        /// The messages, in the order they go.
        queue: Vec<Message>,
        /// The prompt id each message was queued under, by place: the
        /// daemon keeps only the messages whose id is still queued, so a
        /// stale list can't bring back one that already started. A message
        /// with none is new, or matched by its text.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        prompt_ids: Vec<Option<PromptId>>,
        /// The prompt ids of the queue the client edited, as it saw it: a
        /// message queued since, under an id not here (another client's,
        /// an agent's follow-up), stays, after the client's.
        base: Vec<PromptId>,
    },
    /// Take a queued message back for editing, in one step →
    /// `TakenQueued`, which says who has it. Asking again under the same
    /// `take` answers the same.
    TakeQueued {
        /// The Session.
        session: SessionId,
        /// The queued message's stable id.
        prompt_id: PromptId,
        /// The client's id for this take, one per click.
        take: TakeId,
    },
    /// Let a held queue go again → `Done`.
    ResumeQueue {
        /// The Session.
        session: SessionId,
    },
    /// Send the queued message `prompt_id` now, out of the queue and into
    /// the turn that runs, or a new one → `Sent`. `Done` when it isn't
    /// queued any more (it already started): nothing is sent again.
    SendQueued {
        /// The Session.
        session: SessionId,
        /// The id the message was queued under.
        prompt_id: PromptId,
    },
    /// A page of a Session's timeline, newest last: the `limit` entries
    /// before `before`, the `limit` after `after` (phase 8: a window
    /// coming back down), or the latest → `Timeline`. Both is
    /// `invalid_request`.
    ReadTimeline {
        /// The Session.
        session: SessionId,
        /// Entries before this one; `None` for the latest.
        before: Option<TimelineSeq>,
        /// Entries after this one.
        after: Option<TimelineSeq>,
        /// The most entries, at most 500.
        limit: u32,
    },
    /// Every prompt of a Session's timeline, oldest first, however long
    /// it is: what the timeline's rail ticks past the window a tab holds →
    /// `Prompts`.
    ReadPrompts {
        /// The Session.
        session: SessionId,
    },
    /// A chat tab's requests: attachments, the `@` file search, its place
    /// (phase 8) → see [`ChatTabRequest`].
    ChatTab(ChatTabRequest),
    /// Each Harness and whether it runs → `Harnesses`.
    ListHarnesses,
    /// Ask each Harness again, then → `Harnesses`.
    ProbeHarnesses,
    /// Every model the Ready Harnesses offer → `Models`.
    ListModels,
    /// Set a Workspace's own Permission mode, or with `None` go back to
    /// config.json's → `Workspace`.
    SetPermissionMode {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The mode.
        mode: Option<PermissionMode>,
    },
    /// Name a Workspace's branch as an agent would (phase 12's
    /// `ensemblr_set_branch_name`): refused with `not_nameable` once the
    /// user renamed it → `Workspace`.
    SetBranchName {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The name.
        name: String,
    },
    /// The daemon's counters → `Metrics`.
    Metrics,
    /// Follow every Project and Workspace summary and every Session's
    /// summary → `WorkspacesSubscribed`, then `project_changed`,
    /// `project_removed`, `workspace_changed`, `workspace_removed` and
    /// `sessions_changed` updates.
    SubscribeWorkspaces,
    /// Follow one Workspace's detail → `WorkspaceSubscribed`, then `detail`
    /// updates. The first subscriber opens the Workspace: its watcher
    /// starts, and its setup script runs unless its fingerprint is
    /// unchanged. The last one to leave closes it.
    SubscribeWorkspace {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Follow one Session in full → `SessionSubscribed`, then
    /// `session_changes` updates, at most one per frame, or a
    /// `session_resync` when the client fell behind.
    SubscribeSession {
        /// The Session.
        session: SessionId,
    },
    /// End a subscription → `Done`.
    Unsubscribe {
        /// The id of the request that opened it.
        subscription: RequestId,
    },
    /// A Workspace's terminals and run scripts (phase 9); its `subscribe`
    /// opens a subscription.
    Terminal(TerminalRequest),
    /// Review, diff and pull requests (phase 10): `ReviewRequest` says which
    /// answer each gets.
    Review(ReviewRequest),
    /// Plan Mode, AFK, plans, checkpoints, linked directories and the
    /// compute queue (phase 11): `AgentRequest` says which answer each
    /// gets; its `subscribe_queue` opens a subscription.
    Agent(AgentRequest),
    /// The control layer's confirmations, focus requests and status
    /// (phase 12); its `subscribe` opens a subscription.
    Control(ControlRequest),
    /// The keyring, Linear, Infisical, Secret rows and the Backlog's
    /// Tracker issues (phase 14): `IntegrationsRequest` says which answer
    /// each gets; its `subscribe` and `subscribe_trackers` open
    /// subscriptions.
    Integrations(IntegrationsRequest),
    /// The pictures in a Session's answers (ADR 0132): `MediaRequest`
    /// says which; each is answered with `Media`.
    Media(MediaRequest),
    /// Dictation (ADR 0142): `DictationRequest` says which answer each
    /// gets.
    Dictation(DictationRequest),
    /// Set a Workspace's Base branch: what its diff compares against and a
    /// new pull request opens into. Its worktree stays as it is. Refused
    /// with `branch_not_found` unless the branch is there locally or on the
    /// remote, and with `invalid_branch_name` for its own branch →
    /// `Workspace`.
    SetBase {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The branch: `main`, or `origin/main`.
        base: String,
    },
    /// Cut a Child worktree from the Workspace's HEAD (ADR 0205). Refused
    /// with `invalid_name` for a name a Workspace's rule refuses, and with
    /// `worktree_cut_refused` when git did → `WorktreeCut`.
    CutWorktree {
        /// The Workspace, which must be live.
        workspace: WorkspaceId,
        /// The child's display name.
        name: String,
    },
    /// Merge a Child worktree back into the Workspace's root worktree, then
    /// remove it. Refused with `merge_refused` and nothing changed →
    /// `WorktreeMerged`.
    MergeWorktree {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The Child worktree.
        worktree: WorktreeId,
    },
    /// Throw a Child worktree away, keeping its work under a snapshot ref →
    /// `WorktreeDiscarded`.
    DiscardWorktree {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The Child worktree.
        worktree: WorktreeId,
    },
    /// Bytes of something on this Environment's disk, for an app on another
    /// Machine (ADR 0193): `BlobRequest` says which answer each gets.
    Blob(BlobRequest),
    /// A file from the app's disk, given to this Environment (ADR 0193):
    /// `UploadRequest` says which answer each gets.
    Upload(UploadRequest),
    /// Sending a Workspace to another Environment (ADR 0194):
    /// `MoveRequest` says which answer each gets.
    Move(MoveRequest),
    /// The Fleet this Environment's Machine is in (ADR 0190, 0195):
    /// `FleetRequest` says which answer each gets. Members send them to each
    /// other over the Fleet as they do on the socket.
    Fleet(FleetRequest),
    /// A Project's automations (ADR 0250): `AutomationRequest` says which
    /// answer each gets.
    Automation(AutomationRequest),
    /// The shared memory: `MemoryRequest` says which answer each gets.
    Memory(MemoryRequest),
    /// The contents of a folder on this Environment's disk, for the folder
    /// browser (ADR 0193) → `Folder`.
    ListFolder {
        /// The folder; `None` for the home folder of the user the daemon
        /// runs as.
        path: Option<PathBuf>,
        /// Files too, not only folders.
        files: bool,
    },
    /// The last `lines` lines of the daemon's log, redacted, at most 200 →
    /// `LogTail`.
    LogTail {
        /// How many.
        lines: u16,
    },
    /// Phase 15's: settings, setup, diagnostics, the palette, Open in, new
    /// Projects.
    #[serde(untagged)]
    Settings(SettingsRequest),
}

/// What to create a Workspace from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewWorkspace {
    /// The id the client picked for it, so what it shows while the
    /// Workspace is made is the Workspace once it is (r12: no click waits
    /// in silence); `None` lets the daemon pick. One a Workspace already
    /// has is refused as `invalid_request`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<WorkspaceId>,
    /// Its Project.
    pub project: ProjectId,
    /// Its source.
    pub source: SourceRequest,
    /// Its Base branch, if not the source's or the Project's own.
    pub base: Option<String>,
    /// Its name, instead of a generated placeholder.
    pub name: Option<String>,
    /// The first prompt, which names it provisionally.
    pub prompt: Option<String>,
}

/// Where a new Workspace's branch comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceRequest {
    /// Cuts a branch from a Kaneo issue.
    KaneoIssue {
        /// Its local account.
        #[serde(default)]
        account: ensemblr_core::integrations::KaneoAccountId,
        /// Its issue id.
        #[serde(default)]
        issue: ensemblr_core::integrations::KaneoIssueId,
    },
    /// Cut a new branch from `branch_from` or the default branch.
    DefaultBranch,
    /// Adopt this branch, or with `duplicate` cut a new one from its tip
    /// whose Base branch it is, unless `base` names another.
    Branch {
        /// The branch.
        name: String,
        /// Cut a new branch from its tip instead.
        duplicate: bool,
    },
    /// Start from this pull or merge request: a head branch of the Project's
    /// own repository is adopted, another repository's cuts a branch at its
    /// head commit.
    PullRequest {
        /// Its number.
        number: u64,
        /// The head commit the user agreed to run, from
        /// `Failure::ForkAsks`. Only the app fills it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accepted: Option<CommitId>,
    },
    /// Cut a branch for this GitHub issue.
    Issue {
        /// Its repository as the Backlog writes it, `owner/name` on GitHub
        /// and `host/path/name` on GitLab, when the issue came from there.
        /// `None` asks the Project's repository, as the CLI did before phase
        /// 14.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        repo: Option<String>,
        /// Its number.
        number: u64,
        /// Takes it though someone is assigned, as only the Issues view asks
        /// (ADR 0314). A closed issue is refused either way.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        assigned_ok: bool,
        /// The forge's own id of the issue the caller showed (ADR 0271), where
        /// it holds one. Another one under that number is `issue_not_found`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    },
    /// Cut a branch for a Linear issue, from the cache or Linear
    /// (phase 14); refused with `issue_not_taken` for a Project whose
    /// `[linear] teams` don't take it.
    LinearIssue {
        /// The account it came through.
        account: LinearAccountId,
        /// Its id.
        issue: LinearIssueId,
    },
}
