//! Cutting a Child worktree (ADR 0205): `git worktree add -b
//! <root branch>--<slug> <folder> <root HEAD>`, the files the Workspace's
//! settings copy in, the setup script, and the `Cut` record.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::bundle::GitOid;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::worktree::{WorktreeEvent, WorktreeName, child_branch, child_slug};
use ensemblr_core::{BranchName, SessionId, WorkspaceId, WorktreeId, layers};
use ensemblr_protocol::{Failure, WorktreeSummary};

use super::{Cut, folder_of, teardown};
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
    let slug = child_slug(&name, &root.taken.iter().map(String::as_str).collect::<Vec<_>>());
    let branch = child_branch(&root.branch, &slug).map_err(|_| Failure::InvalidBranchName {
        branch: format!("{}--{slug}", root.branch),
    })?;
    let folder = folder_of(shared, root.project, &root.slug, &slug)?;
    if folder.exists() {
        return Err(Failure::DestinationExists { path: folder });
    }
    let fork = head_of(shared, &root.folder).await?;
    {
        let git_lock = shared.state.project_lock(root.project);
        let _git = git_lock.lock().await;
        add(shared, &root, &folder, &branch, &fork).await?;
    }
    if let Err(error) = create::write_context_ignore(&folder) {
        tracing::warn!(%error, "couldn't keep .context/ out of git");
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
    setup_in(shared, workspace, &folder);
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

/// `git worktree add`, rolled back if it leaves anything behind.
async fn add(
    shared: &Shared,
    root: &Root,
    folder: &Path,
    branch: &BranchName,
    fork: &GitOid,
) -> Result<(), Failure> {
    let config = &shared.config;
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
    let added = cli::worktree_add_child(config, &root.folder, folder, branch, fork.as_str()).await;
    if added.is_err() {
        teardown::remove(shared, gone(root, folder, branch), true).await;
    }
    added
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
            let copy_layers = LayerData { committed, ..layers };
            copy_files::copy_in(shared, &checkout, folder, &copy_layers).await;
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

/// Starts the child's setup script: the Workspace's own command, in the
/// child's folder, with the Workspace's variables and the folder as its path.
///
/// shortcut: no setup terminal or state of its own (the setup runner and the
/// terminals are Workspace-wide), so the script's output isn't shown; swap
/// to a terminal started in the worktree once the terminal part has one.
fn setup_in(shared: &Arc<Shared>, workspace: WorkspaceId, folder: &Path) {
    let Ok(layers) = settings::workspace_layers(shared, workspace) else {
        return;
    };
    let Some(command) = layers::setup_command(&layers.layers()) else {
        return;
    };
    let Some((_, env)) = workspaces::environment(shared, workspace) else {
        return;
    };
    let config = shared.config.clone();
    let folder = folder.to_owned();
    tokio::spawn(async move {
        let mut script = crate::spawn::script(&config, &command);
        script
            .current_dir(&folder)
            .envs(env)
            .env(ensemblr_core::env::WORKSPACE_PATH, &folder)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        match script.status().await {
            Ok(status) if status.success() => {}
            Ok(status) => tracing::warn!(%status, folder = %folder.display(), "a Child worktree's setup script failed"),
            Err(error) => tracing::warn!(%error, folder = %folder.display(), "couldn't start a Child worktree's setup script"),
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
    super::summaries(shared, &entry.workspace)
        .into_iter()
        .find(|summary| summary.id == worktree)
        .ok_or(Failure::Internal)
}
