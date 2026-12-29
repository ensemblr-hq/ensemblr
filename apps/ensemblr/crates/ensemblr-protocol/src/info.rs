//! How the daemon describes its Projects and Workspaces.

use std::path::PathBuf;

use ensemblr_core::activity::Activity;
use ensemblr_core::forge::{Forge, ForgeCapabilities};
use ensemblr_core::integrations::LinearIssueRef;
use ensemblr_core::paths::Places;
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::product::Product;
use ensemblr_core::review::pr::PrPill;
use ensemblr_core::settings::RepoSettings;
use ensemblr_core::{
    BaseBranch, BoardColumn, BranchName, Diagnostic, EnvironmentId, Lifecycle, MovedTo, NameState,
    Ownership, ProjectId, ProjectName, Source, Tracker, WorkspaceId, WorkspaceName, WorktreeId,
    WorktreeName, WorktreeState,
};
use serde::{Deserialize, Serialize};

use crate::terminals::{Dock, Running};

/// The daemon, as `Status` reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaemonStatus {
    /// The build identity and external update owner.
    pub product: Product,
    /// Its version, the workspace's `version`.
    pub version: String,
    /// Its process id.
    pub pid: u32,
    /// Where it keeps everything.
    pub places: Places,
    /// The Environment's id, which its daemon minted the first time it
    /// started and keeps in `<data>/environment-id` (ADR 0193).
    pub environment: EnvironmentId,
    /// Its Machine's name: the host name, as `uname` reads it.
    pub machine: String,
    /// The home folder of the user the daemon runs as: the folder browser's
    /// start, and what paths shorten to `~` with.
    pub home: PathBuf,
    /// The addresses of the Machine's interfaces, loopback left out, in the
    /// order the system lists them.
    pub addresses: Vec<std::net::IpAddr>,
}

/// A Project, as this Machine has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectInfo {
    /// Its id.
    pub id: ProjectId,
    /// Its name.
    pub name: ProjectName,
    /// Its GitHub repository, as `owner/repo`.
    pub remote: Option<String>,
    /// Its checkout on this Machine.
    pub path: PathBuf,
    /// Whether Ensemblr cloned it into `repos/`, rather than opening it in
    /// place.
    pub cloned: bool,
    /// Its `origin`, normalised (`ensemblr_core::project_key::normalize`):
    /// `github.com/owner/repo`. `None` when it has no `origin`. The app
    /// shows clones with the same one as one Project (ADR 0193).
    pub origin: Option<String>,
    /// The same `origin` as `git remote get-url origin` prints it: what
    /// another Environment clones.
    pub origin_url: Option<String>,
    /// Its forge, decided from its `origin`, the hosts `glab` is signed in
    /// to and its `git.forge` setting (ADR 0239). `None` when it has none.
    /// `remote` keeps meaning GitHub's `owner/repo`.
    #[serde(default)]
    pub forge: Option<ForgeInfo>,
}

/// A Project's forge, as the daemon decided it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeInfo {
    /// Which forge.
    pub forge: Forge,
    /// Its host.
    pub host: String,
    /// The repository's path, every namespace segment included.
    pub path: String,
    /// The repository's page.
    pub web_url: String,
    /// What the host was found to support; everything unknown until the
    /// daemon has asked.
    #[serde(default)]
    pub capabilities: ForgeCapabilities,
}

/// One of a Project's branches, as the Create from… dialog lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent facts about one branch, read one by one; a wire type, not a state machine"
)]
pub struct BranchInfo {
    /// Its short name: `feature/x`, never `origin/feature/x`.
    pub name: String,
    /// It exists as a local branch.
    pub local: bool,
    /// The Project's remote has it, as a remote-tracking ref.
    pub remote: bool,
    /// It is the branch `SourceRequest::DefaultBranch` cuts from
    /// (`branch_from`, else the default branch).
    pub default: bool,
    /// A worktree has it checked out: the Project's own checkout, a
    /// Workspace's or another. git allows a branch in one worktree at a
    /// time, so a new Workspace can only cut a branch from it.
    pub checked_out: bool,
    /// Its tip's committer date, Unix seconds.
    pub updated: i64,
}

/// Where a listed pull request stands, as GitHub says it. A draft is
/// open, with [`PullRequestInfo::draft`] set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PullRequestState {
    /// Open.
    #[default]
    Open,
    /// Merged.
    Merged,
    /// Closed without merging.
    Closed,
}

/// One of a Project's pull requests, from `gh pr list`: the open ones, or
/// every state when asked (`Request::ListPullRequests`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequestInfo {
    /// Its number.
    pub number: u64,
    /// Its title.
    pub title: String,
    /// Its author's login.
    pub author: String,
    /// Its head branch.
    pub head: String,
    /// The branch it merges into.
    pub base: String,
    /// Its link.
    pub url: String,
    /// Whether it is a draft.
    pub draft: bool,
    /// Open, merged or closed.
    pub state: PullRequestState,
    /// Its head is in another repository.
    pub cross_repository: bool,
    /// That repository's `owner/name`; `None` when the forge's list doesn't
    /// say, as GitLab's.
    pub head_repository: Option<String>,
    /// When it last changed, as the forge gives it (RFC 3339).
    pub updated_at: String,
    /// Which forge it is on; `None` from a daemon before phase 27, which
    /// meant GitHub.
    #[serde(default)]
    pub forge: Option<Forge>,
}

/// One of a Project's GitHub issues, open or closed, from `gh issue list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueInfo {
    /// Its number.
    pub number: u64,
    /// Its title.
    pub title: String,
    /// Its page.
    pub url: String,
    /// Whether it is closed.
    pub closed: bool,
    /// When it last changed, as the forge gives it (RFC 3339).
    pub updated_at: String,
    /// Which forge it is on; `None` from a daemon before phase 27, which
    /// meant GitHub.
    #[serde(default)]
    pub forge: Option<Forge>,
}

/// What is happening to a Workspace right now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkState {
    /// Nothing; it is usable.
    #[default]
    Ready,
    /// Its worktree is being made.
    Creating,
    /// It is being archived.
    Archiving,
    /// It is being restored.
    Restoring,
    /// It is being deleted.
    Deleting,
    /// It is held for a Move to another Environment (ADR 0194).
    Moving,
    /// It is live, but its worktree is gone; restoring brings it back.
    Missing,
}

/// Where a Workspace's setup script stands on this Machine.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SetupState {
    /// No layer sets a setup command.
    NotConfigured,
    /// It hasn't run since the daemon started, and the Workspace hasn't
    /// opened yet.
    #[default]
    NotRun,
    /// It is running.
    Running,
    /// It finished with exit status 0.
    Succeeded,
    /// It didn't run: its fingerprint is unchanged since it last succeeded.
    Skipped,
    /// It failed.
    Failed {
        /// Its exit status; `None` when a signal ended it or it didn't start.
        status: Option<i32>,
    },
}

/// A Workspace's changes against its Base branch, and how far it is from it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeTotals {
    /// How many files differ from the merge base.
    pub files: u32,
    /// Lines added across them.
    pub added: u64,
    /// Lines removed across them.
    pub removed: u64,
    /// Commits on the branch that the Base branch hasn't.
    pub ahead: u32,
    /// Commits on the Base branch that the branch hasn't.
    pub behind: u32,
}

/// One Child worktree of a Workspace, as every list shows it (ADR 0205).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeSummary {
    /// Its id.
    pub id: WorktreeId,
    /// Its display name.
    pub name: WorktreeName,
    /// Its branch.
    pub branch: BranchName,
    /// Its folder on the daemon's Machine; `None` once it ended.
    pub path: Option<PathBuf>,
    /// Where it stands.
    pub state: WorktreeState,
    /// Commits it holds that the root's branch doesn't; `None` until known.
    pub ahead: Option<u32>,
    /// Commits the root's branch holds that it doesn't; `None` until known.
    pub behind: Option<u32>,
    /// Its uncommitted paths; `None` until known.
    pub dirty: Option<u32>,
    /// Its open Sessions.
    pub sessions: u32,
    /// Those of them that are working.
    pub working: u32,
}

/// One Workspace, as every list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceSummary {
    /// Its pickup origin and the issues of its Batch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pickup: Option<WorkspacePickup>,
    /// Its id.
    pub id: WorkspaceId,
    /// Its Project.
    pub project: ProjectId,
    /// Its name.
    pub name: WorkspaceName,
    /// Where its name stands.
    pub naming: NameState,
    /// Its Owned branch.
    pub branch: BranchName,
    /// Whether it cut that branch.
    pub ownership: Ownership,
    /// Its Base branch, if one is known.
    pub base: Option<BaseBranch>,
    /// Its Board column.
    pub column: BoardColumn,
    /// Its place in that column: cards sort by `(rank, id)`
    /// (`ensemblr_core::board`).
    pub rank: String,
    /// Whether it is pinned.
    pub pinned: bool,
    /// Whether bulk deletion is refused while archived.
    pub locked: bool,
    /// Whether it is live or archived.
    pub lifecycle: Lifecycle,
    /// What is happening to it.
    pub state: WorkState,
    /// Its setup script.
    pub setup: SetupState,
    /// Its changes, once they have been worked out.
    pub changes: Option<ChangeTotals>,
    /// The Permission mode its agents run in now.
    pub permission_mode: PermissionMode,
    /// What its agents are doing, folded from its Sessions. Its last line
    /// changes at most four times a second (phase 7).
    pub activity: Activity,
    /// Its pull request's pill, so the sidebar, the title band and the
    /// Checks tab agree; `None` with no pull request (phase 10).
    pub pr: Option<PrPill>,
    /// Its pull request's number, for the mark's tooltip; `None` with no
    /// pull request, or from a daemon older than the field.
    #[serde(default)]
    pub pr_number: Option<u64>,
    /// Where it went, while this copy is archived after a Move; `None`
    /// otherwise, or from a daemon older than the field (ADR 0194).
    pub moved_to: Option<MovedTo>,
    /// Its Child worktrees, in every state (ADR 0205).
    pub children: Vec<WorktreeSummary>,
    /// Whether another Machine of the Fleet asked this Environment for it,
    /// as the daemon saw the request come in over the Fleet's connection;
    /// `false` for anything asked on its own socket (the app, the CLI, an
    /// agent), and from a daemon older than the field. A client uses it to
    /// leave its user where they are when it didn't ask.
    pub asked_from_another_machine: bool,
    /// What runs in its dock now, in the dock's order, so its row says a
    /// dev server is up without its detail; empty from a daemon older than
    /// the field.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub running: Vec<Running>,
    /// The Linear issue it was made from, so a Issues view can say the issue
    /// has a live Workspace and select it; `None` for any other source, or
    /// from a daemon older than the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linear_issue: Option<Box<LinearIssueRef>>,
    /// The page of the GitHub, GitLab or Kaneo issue it was made from, so the
    /// Issues view can say the issue has a live Workspace before that
    /// Workspace's detail is read (ADR 0314); `None` for any other source, or
    /// from a daemon older than the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue_page: Option<Box<IssuePage>>,
}

/// The issue a Workspace was made from, as its source holds it.
///
/// # Remarks
///
/// Compare two with `ensemblr_core::forge::ForgeIssue::is` (ADR 0271), never
/// by `url` alone: a renamed repository has two addresses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuePage {
    /// Its page.
    pub url: String,
    /// The forge's own id; `None` for Kaneo, and for a source written before
    /// ids.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

impl IssuePage {
    /// Returns the page a Workspace made from `source` names: a GitHub,
    /// GitLab or Kaneo issue's. A Linear issue has
    /// [`WorkspaceSummary::linear_issue`].
    #[must_use]
    pub fn of(source: &Source) -> Option<Self> {
        let Source::Issue { url, tracker, .. } = source else {
            return None;
        };
        Self::named(url, tracker)
    }

    /// Returns the page `url` of the GitHub, GitLab or Kaneo issue `tracker`
    /// names; `None` for any other.
    #[must_use]
    pub fn named(url: &str, tracker: &Tracker) -> Option<Self> {
        let id = match tracker {
            Tracker::Github { id, .. } | Tracker::Gitlab { id, .. } => id.clone(),
            Tracker::Kaneo(_) => None,
            Tracker::Linear(_) | Tracker::Other => return None,
        };
        Some(Self {
            url: url.to_owned(),
            id,
        })
    }
}

/// How a file differs from the merge base.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FileStatus {
    /// New and tracked.
    Added,
    /// Changed.
    Modified,
    /// Gone.
    Deleted,
    /// Moved, perhaps changed.
    Renamed {
        /// Where it was, relative to the worktree, `/`-separated.
        from: String,
    },
    /// New and not tracked, and not ignored.
    Untracked,
}

/// Lines added and removed in one file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineCounts {
    /// Added.
    pub added: u64,
    /// Removed.
    pub removed: u64,
}

/// One changed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileChange {
    /// Its path, relative to the worktree and `/`-separated; a name that
    /// isn't UTF-8 is shown lossily.
    pub path: String,
    /// How it changed.
    pub status: FileStatus,
    /// Its lines; `None` for a binary file or one over 8 MiB.
    pub lines: Option<LineCounts>,
}

/// Why a Workspace's watcher isn't watching everything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchProblem {
    /// The system's limit on watches was reached (`ENOSPC`). Changes still
    /// show after a commit, a ref change, or when the Workspace opens.
    WatchLimit,
    /// The watcher failed otherwise.
    Failed,
}

/// Whether the daemon watches a Workspace's files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum WatchState {
    /// No one has it open.
    #[default]
    Closed,
    /// It watches every directory that isn't ignored.
    Watching,
    /// It watches only part of it.
    Degraded {
        /// Why.
        reason: WatchProblem,
    },
}

/// One Workspace in full, for a client that shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceDetail {
    /// What every list shows.
    pub summary: WorkspaceSummary,
    /// Its worktree on this Machine.
    pub path: PathBuf,
    /// Its `ENSEMBLR_PORT`.
    pub port: u16,
    /// What it was created from.
    pub source: Source,
    /// Its worktree's `.ensemblr/settings.toml`.
    pub settings: RepoSettings,
    /// What is wrong with that file.
    pub settings_diagnostics: Vec<Diagnostic>,
    /// Its changed files, by path.
    pub files: Vec<FileChange>,
    /// Whether its files are watched.
    pub watch: WatchState,
    /// Its dock: the terminals and the font they draw in (phase 9). Its
    /// setup script's output is the setup terminal's.
    pub dock: Dock,
}

/// The pickup that created a Workspace, with only its Batch issue identities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspacePickup {
    /// The declaring automation.
    pub automation: ensemblr_core::AutomationName,
    /// Batch identities; empty for ordinary single-issue pickup.
    pub issues: Vec<ensemblr_core::integrations::TrackerKey>,
    /// The pages of the Batch's GitHub and GitLab issues, whose ids tell an
    /// issue from another one after its repository was renamed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<IssuePage>,
    /// Its start was interrupted and it has no Session, so it holds no issue.
    /// Its mark and its issues stay.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub released: bool,
}
