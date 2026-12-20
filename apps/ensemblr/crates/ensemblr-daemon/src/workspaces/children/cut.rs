//! Cutting a Child worktree (ADR 0205): `git worktree add -b
//! <root branch>--<slug> <folder> <root HEAD>`, the files the Workspace's
//! settings copy in, the setup script, and the `Cut` record.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::bundle::GitOid;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::worktree::{WorktreeEvent, WorktreeName, child_branch, child_slug};
use ensemblr_core::{BranchName, SessionId, WorkspaceId, WorktreeId};
use ensemblr_protocol::{Failure, StartTerminal, TerminalFailure, WorktreeSummary};

use super::{Cut, context_link, folder_of, teardown};
use crate::git::{cli, read};
use crate::settings::{self, LayerData};
use crate::shared::Shared;
use crate::workspaces::{self, base, copy_files, create};

/// What the cut needs of the Workspace, read once.
struct Root {
    project: ensemblr_core::ProjectId,
    folder: PathBuf,
    slug: String,
    branch: BranchName,
    taken: Vec<String>,
}

/// Cuts a Child worktree named `name` from `workspace`'s root worktree and
/// records it, run by `cut_by` when a Session cut it.
///
/// Refusals before git adds anything leave nothing of ours to clean. A failed
/// add is cleaned up outside the Project's git lock, as `teardown::remove`
/// takes that lock itself.
///
/// # Errors
///
/// A [`Failure`] when the root can't be cut from, the folder exists, git
/// refuses or the event can't be recorded.
pub(super) async fn cut(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    name: WorktreeName,
    cut_by: Option<SessionId>,
) -> Result<Cut, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    shared.state.refuse_if_held(workspace)?;
    workspaces::live_worktree(shared, workspace)?;
    let root = read_root(shared, workspace)?;
    let slug = child_slug(
        &name,
        &root.taken.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let branch = child_branch(&root.branch, &slug).map_err(|_| Failure::InvalidBranchName {
        branch: format!("{}--{slug}", root.branch),
    })?;
    let folder = folder_of(shared, root.project, &root.slug, &slug)?;
    if folder.exists() {
        return Err(Failure::DestinationExists { path: folder });
    }
    let fork = head_of(shared, &root.folder).await?;
    let added = {
        let git_lock = shared.state.project_lock(root.project);
        let _git = git_lock.lock().await;
        prepare(&root, &folder, &branch)?;
        cli::worktree_add_child(
            &shared.config,
            &root.folder,
            &folder,
            &branch,
            fork.as_str(),
        )
        .await
    };
    if added.is_err() {
        teardown::remove(shared, gone(&root, &folder, &branch), true).await;
    }
    added?;
    if let Err(error) = context_link::link(&root.folder, &folder) {
        tracing::warn!(%error, "couldn't link a Child worktree's .context/ to the root's");
        if let Err(error) = create::write_context_ignore(&folder) {
            tracing::warn!(%error, "couldn't keep .context/ out of git");
        }
    }
    copy_in(shared, &root, &folder).await;
    let root_uncommitted = uncommitted(&root.folder).await;
    let worktree = WorktreeId::from_uuid(uuid::Uuid::now_v7());
    let event = WorkspaceEvent::Worktree(WorktreeEvent::Cut {
        worktree,
        name,
        slug,
        branch: branch.clone(),
        fork: fork.clone(),
        cut_by,
    });
    if let Err(failure) = workspaces::record(shared, workspace, &event, |_| Ok(())) {
        teardown::remove(shared, gone(&root, &folder, &branch), true).await;
        return Err(failure);
    }
    setup_in(shared, workspace, worktree, cut_by);
    super::refresh(shared, workspace).await;
    workspaces::publish(shared, workspace);
    let summary = summary_of(shared, workspace, worktree)?;
    Ok(Cut {
        summary,
        path: folder,
        root_uncommitted,
    })
}

fn read_root(shared: &Shared, workspace: WorkspaceId) -> Result<Root, Failure> {
    let records = shared.state.records();
    let entry = records
        .workspaces
        .get(&workspace)
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    Ok(Root {
        project: entry.workspace.project,
        folder: entry.place.path.clone(),
        slug: entry.place.slug.clone(),
        branch: entry.workspace.branch.clone(),
        taken: entry
            .workspace
            .children
            .values()
            .map(|child| child.slug.clone())
            .collect(),
    })
}

/// The root worktree's HEAD commit.
async fn head_of(shared: &Shared, root: &Path) -> Result<GitOid, Failure> {
    let head = cli::rev_parse(&shared.config, root, "HEAD").await?;
    head.and_then(|head| GitOid::parse(&head).ok())
        .ok_or(Failure::WorktreeCutRefused {
            message: "the Workspace has no commit to cut from".to_owned(),
        })
}

/// What `git worktree add` needs first: a free branch name and a parent
/// folder. A refusal here changes nothing.
fn prepare(root: &Root, folder: &Path, branch: &BranchName) -> Result<(), Failure> {
    if base::exists(&root.folder, &format!("refs/heads/{branch}"))? {
        return Err(Failure::WorktreeCutRefused {
            message: format!("the branch {branch} exists already"),
        });
    }
    if let Some(parent) = folder.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            tracing::warn!(%error, path = %parent.display(), "couldn't prepare a folder");
            Failure::Internal
        })?;
    }
    Ok(())
}

fn gone<'a>(root: &'a Root, folder: &'a Path, branch: &'a BranchName) -> teardown::Gone<'a> {
    teardown::Gone {
        project: root.project,
        root: &root.folder,
        folder,
        branch,
    }
}

/// Copies the files the Workspace's settings list from the Project's
/// checkout into the child, as a new Workspace's.
async fn copy_in(shared: &Shared, root: &Root, folder: &Path) {
    let Ok((checkout, _, _)) = create::project_place(shared, root.project) else {
        return;
    };
    let committed = settings::read(folder).settings;
    match settings::layer_data(shared, root.project, settings::read(&checkout).settings) {
        Ok(layers) => {
            let copy_layers = LayerData {
                committed,
                ..layers
            };
            copy_files::copy_in_child(shared, &checkout, folder, &copy_layers).await;
        }
        Err(failure) => tracing::warn!(%failure, "couldn't read the layers for a Child worktree"),
    }
}

/// How many paths the root worktree has changed or untracked.
async fn uncommitted(root: &Path) -> u32 {
    let root = root.to_owned();
    let counted = tokio::task::spawn_blocking(move || {
        read::open(&root)
            .and_then(|repo| read::status_paths(&repo))
            .map(|paths| paths.len())
    })
    .await;
    match counted {
        Ok(Ok(count)) => u32::try_from(count).unwrap_or(u32::MAX),
        Ok(Err(error)) => {
            tracing::warn!(%error, "couldn't count the root's uncommitted files");
            0
        }
        Err(error) => {
            tracing::error!(%error, "counting the root's uncommitted files panicked");
            0
        }
    }
}

/// Starts the child's setup script as a Setup terminal in its folder, which
/// the Dock shows with the child's name. A Workspace without a setup script
/// starts nothing. A child a Session cut runs its setup with that Session's
/// agent mark (ADR 0237); the user's runs unmarked.
///
/// # Arguments
///
/// * `shared` - The daemon.
/// * `workspace` - The Workspace the child belongs to.
/// * `worktree` - The child.
/// * `cut_by` - The Session that cut it, or `None` for the user.
fn setup_in(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: WorktreeId,
    cut_by: Option<SessionId>,
) {
    let mark = cut_by.map(|session| crate::agent_mark::for_session(shared, session));
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        match crate::terminals::start_as(
            &shared,
            workspace,
            Some(worktree),
            StartTerminal::Setup,
            true,
            mark,
        )
        .await
        {
            Ok(_) | Err(Failure::Terminal(TerminalFailure::NoSetupScript)) => {}
            Err(failure) => {
                tracing::warn!(%failure, %worktree, "couldn't start a Child worktree's setup script");
            }
        }
    });
}

fn summary_of(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Result<WorktreeSummary, Failure> {
    let records = shared.state.records();
    let entry = records
        .workspaces
        .get(&workspace)
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    super::summaries(shared, &records, entry)
        .into_iter()
        .find(|summary| summary.id == worktree)
        .ok_or(Failure::Internal)
}
