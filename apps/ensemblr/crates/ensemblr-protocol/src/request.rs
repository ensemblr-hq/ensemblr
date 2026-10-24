//! What a client asks the daemon.

use std::path::PathBuf;

use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::settings::{Infisical, Scripts};
use ensemblr_core::{BoardColumn, ProjectId, SessionId, WorkspaceId};
use serde::{Deserialize, Serialize};

use crate::message::RequestId;

/// A request. The comment on each names the [`crate::Response`] it gets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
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
    /// `gh repo clone` into `<root>/repos/<repo-slug>` → `Project`.
    CloneProject {
        /// `owner/repo` or a URL.
        repository: String,
    },
    /// Forget a Project; its files stay. Refused while it has live
    /// Workspaces → `Done`.
    RemoveProject {
        /// The Project.
        project: ProjectId,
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
    /// Move a Workspace to a Board column → `Workspace`.
    SetColumn {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The column.
        column: BoardColumn,
    },
    /// Pin or unpin a Workspace → `Workspace`.
    SetPinned {
        /// The Workspace.
        workspace: WorkspaceId,
        /// Whether it is pinned.
        pinned: bool,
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
    /// Delete a Workspace for good: its archive, worktree, cut branch and
    /// record → `Done`. The CLI asks for `--yes` before it sends this.
    DeleteWorkspace {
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
    /// Set or clear one of the user's personal overrides for a Project,
    /// kept on this Machine only → `Done`.
    SetPersonalSetting {
        /// The Project.
        project: ProjectId,
        /// The setting.
        setting: PersonalSetting,
    },
    /// Open a Session in a live Workspace on the Harness `model` names
    /// (`fake/mix-a`: ADR 0110), and send it `prompt` → `SessionStarted`.
    StartSession {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The model id.
        model: String,
        /// The first message.
        prompt: String,
    },
    /// Send a Session a message: it starts a turn, or waits for the one
    /// that runs → `Done`.
    SendMessage {
        /// The Session.
        session: SessionId,
        /// The message.
        text: String,
    },
    /// Stop the turn a Session runs → `Done`.
    InterruptSession {
        /// The Session.
        session: SessionId,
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
}

/// What to create a Workspace from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewWorkspace {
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
    /// Cut a new branch from `branch_from` or the default branch.
    DefaultBranch,
    /// Adopt this branch, or with `duplicate` cut a new one from its tip.
    Branch {
        /// The branch.
        name: String,
        /// Cut a new branch from its tip instead.
        duplicate: bool,
    },
    /// Adopt this pull request's head branch.
    PullRequest {
        /// Its number.
        number: u64,
    },
    /// Cut a branch for this GitHub issue.
    Issue {
        /// Its number.
        number: u64,
    },
    /// Cut a branch for an issue elsewhere.
    IssueLink {
        /// Its title.
        title: String,
        /// Its link.
        url: String,
    },
}
