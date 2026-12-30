//! A Workspace's Child worktrees (phase 21, ADR 0205, 0206): cutting one
//! from the root worktree's HEAD, merging it back, discarding it, and where
//! each one's folder is. The pure rules are `ensemblr_core::worktree`'s;
//! this module runs git and records the events.
//!
//! - `cut`: `git worktree add` from the root's HEAD, the child's `.context`
//!   link to the root's, the copied files, the setup script, the `Cut`
//!   record.
//! - `merge`: the five steps of ADR 0205 under the Workspace's lock.
//! - `discard`: the snapshot under a ref, then the same teardown.
//! - `watch`: each live child's `ahead`, `behind` and `dirty`.
//! - `recover`: at start, finishes what a crash left half done.

mod context_link;
mod cut;
mod discard;
mod merge;
mod recover;
mod teardown;
mod watch;

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::bundle::GitOid;
use ensemblr_core::worktree::{ChildWorktree, WorktreeName, WorktreeState};
use ensemblr_core::{BaseBranch, ProjectId, SessionId, WorkspaceId, WorktreeId};
use ensemblr_protocol::{Failure, Request, Response, WorktreeSummary};

use super::create;
use crate::git::WorkspaceGit;
use crate::shared::Shared;
use crate::state::{Records, WorkspaceEntry};

pub(crate) use discard::discard_all;
pub(crate) use recover::{recover, trust_links};
pub(crate) use watch::{refresh, refresh_soon, turn_ended};

/// A Child worktree that was cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cut {
    /// The new child, as the lists show it.
    pub(crate) summary: WorktreeSummary,
    /// How many uncommitted paths the root worktree holds, which the child
    /// was cut without.
    pub(crate) root_uncommitted: u32,
}

/// A Child worktree that was merged back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Merged {
    /// The commit the root's branch points at now.
    pub(crate) commit: GitOid,
    /// How many files the merge changed in the root.
    pub(crate) files_changed: u32,
    /// The files it changed, the first [`MERGED_PATHS_KEPT`] of them.
    pub(crate) files: Vec<String>,
}

/// The most files a [`Merged`] names.
pub(crate) const MERGED_PATHS_KEPT: usize = 200;

/// The answer to `CutWorktree`, `MergeWorktree` and `DiscardWorktree`;
/// anything else is [`Failure::Unsupported`].
///
/// # Errors
///
/// What [`cut`], [`merge_back`] and [`discard`] fail with, and
/// [`Failure::InvalidName`] for a name a Workspace's rule refuses.
pub(crate) async fn handle(shared: &Shared, request: Request) -> Result<Response, Failure> {
    match request {
        Request::CutWorktree { workspace, name } => {
            let name =
                WorktreeName::new(name).map_err(|problem| Failure::InvalidName { problem })?;
            let cut = cut(shared, workspace, name, None).await?;
            Ok(Response::WorktreeCut {
                summary: cut.summary,
                root_uncommitted: cut.root_uncommitted,
            })
        }
        Request::MergeWorktree {
            workspace,
            worktree,
        } => {
            let merged = merge_back(shared, workspace, worktree).await?;
            Ok(Response::WorktreeMerged {
                commit: merged.commit,
                files_changed: merged.files_changed,
                files: merged.files,
            })
        }
        Request::DiscardWorktree {
            workspace,
            worktree,
        } => {
            let snapshot_ref = discard(shared, workspace, worktree).await?;
            Ok(Response::WorktreeDiscarded { snapshot_ref })
        }
        _ => Err(Failure::Unsupported),
    }
}

/// Cuts a Child worktree named `name` from `workspace`'s HEAD, on its own
/// branch, in its own folder; `cut_by` is the Session that asked, `None`
/// for the user.
///
/// # Errors
///
/// [`Failure::WorktreeCutRefused`] when git refuses; the Workspace's own
/// failures when it isn't live.
pub(crate) async fn cut(
    shared: &Shared,
    workspace: WorkspaceId,
    name: WorktreeName,
    cut_by: Option<SessionId>,
) -> Result<Cut, Failure> {
    cut::cut(&owner(shared)?, workspace, name, cut_by).await
}

/// Merges `worktree` back into `workspace`'s root worktree, then closes its
/// Sessions, stops its terminals, removes its folder and deletes its
/// branch. Refused with nothing changed as [`Failure::MergeRefused`].
///
/// # Errors
///
/// [`Failure::MergeRefused`], or [`Failure::WorktreeNotFound`] for a child
/// the Workspace doesn't hold.
pub(crate) async fn merge_back(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Result<Merged, Failure> {
    merge::merge_back(&owner(shared)?, workspace, worktree).await
}

/// Throws `worktree` away: snapshots its work under a ref, then closes its
/// Sessions, stops its terminals, removes its folder and deletes its
/// branch. Answers the snapshot ref's name.
///
/// # Errors
///
/// [`Failure::WorktreeNotFound`] for a child the Workspace doesn't hold.
pub(crate) async fn discard(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Result<String, Failure> {
    discard::discard(&owner(shared)?, workspace, worktree).await
}

/// Where a live child's folder is on this Machine,
/// `<root>/worktrees/<repo-slug>/<workspace-slug>/<child-slug>`; `None` for
/// a child that isn't live or a Workspace that isn't here.
pub(crate) fn path(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Option<PathBuf> {
    let located = locate(shared, workspace, worktree).ok()?;
    (located.child.state == WorktreeState::Live).then_some(located.folder)
}

/// Git's view of the live child `worktree`: its folder and git directory,
/// with the root's branch as its base, so its changes are what it holds
/// beyond the root (the merge base's diff).
///
/// The base is the branch's full ref name: a remote-tracking copy of the
/// root's branch must not stand in for the root's own tip.
///
/// # Errors
///
/// [`Failure::WorktreeNotFound`] for a child that isn't live,
/// [`Failure::UnknownWorkspace`] and the Workspace's own failures.
pub(crate) fn git(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Result<WorkspaceGit, Failure> {
    let located = locate(shared, workspace, worktree)?;
    if located.child.state != WorktreeState::Live {
        return Err(Failure::WorktreeNotFound);
    }
    let root = super::git(shared, workspace)?;
    let (git_dir, common_dir) =
        super::git_dirs(&located.folder).ok_or(Failure::WorktreeNotFound)?;
    let branch = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.branch.clone())
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    let base = BaseBranch::new(format!("refs/heads/{branch}")).map_err(|_| Failure::Internal)?;
    Ok(WorkspaceGit {
        worktree: located.folder,
        git_dir,
        common_dir,
        remote: root.remote,
        base: Some(base),
        request: None,
    })
}

/// `workspace`'s Child worktrees as every list shows them, in every state.
/// `ahead`, `behind` and `dirty` are the last [`refresh`]'s; the Session
/// counts come from the record.
pub(crate) fn summaries(
    shared: &Shared,
    records: &Records,
    entry: &WorkspaceEntry,
) -> Vec<WorktreeSummary> {
    let workspace = &entry.workspace;
    let repo_slug = records
        .projects
        .get(&workspace.project)
        .map(|project| project.place.slug.as_str());
    let worktrees = crate::root::places(shared).worktrees();
    workspace
        .children
        .values()
        .map(|child| {
            let open = workspace
                .sessions
                .values()
                .filter(|session| !session.closed && session.worktree == Some(child.id))
                .count();
            let stats = watch::stats_of(child.id);
            WorktreeSummary {
                id: child.id,
                name: child.name.clone(),
                branch: child.branch.clone(),
                path: (child.state == WorktreeState::Live)
                    .then(|| {
                        repo_slug.map(|repo| {
                            worktrees
                                .join(repo)
                                .join(&entry.place.slug)
                                .join(&child.slug)
                        })
                    })
                    .flatten(),
                state: child.state.clone(),
                ahead: stats.map(|stats| stats.ahead),
                behind: stats.map(|stats| stats.behind),
                dirty: stats.map(|stats| stats.dirty),
                sessions: u32::try_from(open).unwrap_or(u32::MAX),
                working: watch::working(shared, workspace, child.id),
            }
        })
        .collect()
}

/// The daemon's shared state as an `Arc`, which closing a Session and
/// starting a script need.
fn owner(shared: &Shared) -> Result<Arc<Shared>, Failure> {
    shared.live.owner().ok_or(Failure::Internal)
}

/// A child, with what every operation on it needs, read from the records.
#[derive(Debug, Clone)]
struct Located {
    project: ProjectId,
    /// The root worktree's folder.
    root: PathBuf,
    child: ChildWorktree,
    /// The child's folder, whether or not it still exists.
    folder: PathBuf,
}

impl Located {
    /// What [`teardown::remove`] takes of it.
    fn gone(&self) -> teardown::Gone<'_> {
        teardown::Gone {
            project: self.project,
            root: &self.root,
            folder: &self.folder,
            branch: &self.child.branch,
        }
    }
}

/// Where `worktree` of `workspace` is, or was once it is merged or
/// discarded.
///
/// # Errors
///
/// [`Failure::UnknownWorkspace`], [`Failure::WorktreeNotFound`] for one
/// the Workspace never had.
pub(crate) fn folder(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Result<PathBuf, Failure> {
    locate(shared, workspace, worktree).map(|located| located.folder)
}

/// Finds `worktree` of `workspace`, live or not.
///
/// # Errors
///
/// [`Failure::UnknownWorkspace`], [`Failure::WorktreeNotFound`].
fn locate(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Result<Located, Failure> {
    let (project, root, slug, child) = {
        let records = shared.state.records();
        let entry = records
            .workspaces
            .get(&workspace)
            .ok_or(Failure::UnknownWorkspace { workspace })?;
        let child = entry
            .workspace
            .children
            .get(&worktree)
            .cloned()
            .ok_or(Failure::WorktreeNotFound)?;
        (
            entry.workspace.project,
            entry.place.path.clone(),
            entry.place.slug.clone(),
            child,
        )
    };
    let folder = folder_of(shared, project, &slug, &child.slug)?;
    Ok(Located {
        project,
        root,
        child,
        folder,
    })
}

/// Whether the commit `holder` names holds the commit `tip` names, in the
/// repository at `root`: deleting a branch at `tip` then loses no commit.
/// `false` when either can't be read.
async fn holds_commit(root: PathBuf, tip: String, holder: String) -> bool {
    tokio::task::spawn_blocking(move || {
        let repo = crate::git::read::open(&root).ok()?;
        let tip = crate::git::read::resolve(&repo, &tip).ok()?;
        let holder = crate::git::read::resolve(&repo, &holder).ok()?;
        crate::git::read::merge_base(&repo, tip, holder)
            .ok()
            .flatten()
            .map(|base| base == tip)
    })
    .await
    .ok()
    .flatten()
    .unwrap_or(false)
}

/// `<root>/worktrees/<repo-slug>/<workspace-slug>/<child-slug>`.
fn folder_of(
    shared: &Shared,
    project: ProjectId,
    workspace_slug: &str,
    child_slug: &str,
) -> Result<PathBuf, Failure> {
    let (_, repo_slug) = create::project_place(shared, project)?;
    Ok(crate::root::places(shared)
        .worktrees()
        .join(repo_slug)
        .join(workspace_slug)
        .join(child_slug))
}
