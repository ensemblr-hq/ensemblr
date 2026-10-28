//! Places on this Machine for what another Machine made (plan §2.5.3 #1
//! and #5): a Project's clone, mapped to one the user has or cloned from
//! its remote into the root (ADR 0076's way), and a Workspace's worktree,
//! named as phase 4 names one, with its port, when it first moves here.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::naming::{self, Taken};
use ensemblr_core::{Project, ProjectId, Workspace, WorkspaceId, port};
use ensemblr_protocol::{
    Failure, ProjectInfo, Response, SetupState, SyncFailure, SyncResponse, WorkState,
};

use super::rows;
use crate::git::cli;
use crate::shared::Shared;
use crate::state::{ProjectEntry, WorkspaceEntry};
use crate::store::{self, ProjectPlace, WorkspacePlace};
use crate::{gh, projects, settings};

/// A folder's name when nothing usable is left of a name.
const FALLBACK: &str = "workspace";

/// The slugs taken: the folders in `folder`, and `slugs`.
fn taken(folder: &Path, slugs: impl Iterator<Item = String>) -> Taken {
    let mut taken: BTreeSet<String> = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    taken.extend(slugs);
    Taken {
        branches: BTreeSet::new(),
        slugs: taken,
    }
}

/// Where `workspace` goes here: a new folder named after it under its
/// Project's folder, and a port of its own.
pub(super) fn new_place(
    shared: &Shared,
    (id, workspace): (WorkspaceId, &Workspace),
    project_slug: &str,
) -> Result<WorkspacePlace, Failure> {
    let folder = crate::root::places(shared).workspaces().join(project_slug);
    let (slugs, ports): (Vec<_>, BTreeSet<_>) = {
        let records = shared.state.records();
        let slugs = records
            .workspaces
            .values()
            .filter(|entry| entry.workspace.project == workspace.project)
            .map(|entry| entry.place.slug.clone())
            .collect();
        (
            slugs,
            records
                .workspaces
                .values()
                .map(|entry| entry.place.port)
                .collect(),
        )
    };
    let slug = naming::slug(workspace.name.as_str()).unwrap_or_else(|| FALLBACK.to_owned());
    let slug = naming::allocate(&slug, &taken(&folder, slugs.into_iter()));
    let port = port::allocate(id, &ports).ok_or_else(|| {
        tracing::error!("every Workspace port is taken");
        Failure::Internal
    })?;
    std::fs::create_dir_all(&folder).map_err(|error| {
        tracing::warn!(%error, folder = %folder.display(), "couldn't make a Project's folder");
        Failure::Internal
    })?;
    Ok(WorkspacePlace {
        path: folder.join(&slug),
        slug,
        port,
    })
}

/// Records `place` for `workspace` and puts it in the records, ready.
pub(super) fn settle(
    shared: &Shared,
    (id, workspace): (WorkspaceId, Workspace),
    place: WorkspacePlace,
) -> Result<(), Failure> {
    shared
        .state
        .store()
        .local(|sql| store::put_workspace_place(sql, id, &place))
        .map_err(|error| crate::workspaces::internal(&error))?;
    let settings = settings::read(&place.path);
    shared.state.records().workspaces.insert(
        id,
        WorkspaceEntry {
            workspace,
            place,
            work: WorkState::Ready,
            setup: SetupState::NotRun,
            settings,
            mark: None,
            archive: None,
        },
    );
    Ok(())
}

/// `project`'s record, which another Machine made: from the log.
fn remote_project(shared: &Shared, project: ProjectId) -> Result<Project, Failure> {
    if let Some(found) = rows::project(shared, project).map_err(|_| Failure::Internal)? {
        return Ok(found);
    }
    // A Collaborator has none of the Project's events, only what its owner
    // shared with a Workspace of it.
    crate::sync::remote_project(shared, project).ok_or_else(|| {
        Failure::Sync(SyncFailure::Unknown {
            id: project.to_string(),
        })
    })
}

/// `Sync(ProjectHere)`, once `project` is in the records.
fn here(project: ProjectId) -> Response {
    Response::Sync(SyncResponse::ProjectHere { project })
}

/// Its remote: a Project without one can't move.
fn remote_of(project: &Project) -> Result<String, Failure> {
    project
        .remote
        .clone()
        .ok_or(Failure::Sync(SyncFailure::ProjectNotHere {
            project: project.id,
            remote: None,
        }))
}

/// `MapProject`: the clone at `path`, a root checkout whose `origin` is
/// `project`'s remote, is its place here.
pub(super) async fn map(
    shared: &Arc<Shared>,
    project: ProjectId,
    path: PathBuf,
) -> Result<Response, Failure> {
    if shared.state.records().projects.contains_key(&project) {
        return Ok(here(project));
    }
    let record = remote_project(shared, project)?;
    let remote = remote_of(&record)?;
    let invalid = || Failure::InvalidRequest {
        field: "path".to_owned(),
    };
    if !path.is_absolute() {
        return Err(invalid());
    }
    let real =
        std::fs::canonicalize(&path).map_err(|_| Failure::NotARepository { path: path.clone() })?;
    if let Some(path) = projects::forbidden(&real, shared.config.product.channel) {
        return Err(Failure::ForbiddenPlace { path });
    }
    let found = cli::discover(&shared.config, &real)
        .await?
        .ok_or_else(|| Failure::NotARepository { path: path.clone() })?;
    let root = found
        .common_dir
        .parent()
        .map_or(found.common_dir.clone(), Path::to_owned);
    if found.toplevel.as_deref() != Some(real.as_path()) || found.git_dir != found.common_dir {
        return Err(Failure::NotRepositoryRoot { path, root });
    }
    let origin = cli::remote_url(&shared.config, &real, ensemblr_core::layers::DEFAULT_REMOTE)
        .await?
        .as_deref()
        .and_then(projects::github_repository);
    if !origin.is_some_and(|origin| origin.eq_ignore_ascii_case(&remote)) {
        return Err(invalid());
    }
    put(shared, record, real, false)
}

/// `CloneProjectHere`: `project`'s remote cloned into `<root>/repos/`.
pub(super) async fn clone(shared: &Arc<Shared>, project: ProjectId) -> Result<Response, Failure> {
    if shared.state.records().projects.contains_key(&project) {
        return Ok(here(project));
    }
    let record = remote_project(shared, project)?;
    let remote = remote_of(&record)?;
    let name = remote
        .rsplit('/')
        .next()
        .filter(|name| {
            !name.is_empty()
                && !name.starts_with(['.', '-'])
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        })
        .ok_or_else(|| {
            Failure::Sync(SyncFailure::ProjectNotReachable {
                remote: remote.clone(),
            })
        })?;
    let repos = crate::root::places(shared).repos();
    let destination = repos.join(name);
    if destination.symlink_metadata().is_ok() {
        return Err(Failure::CloneDestinationExists { path: destination });
    }
    std::fs::create_dir_all(&repos).map_err(|error| {
        tracing::warn!(%error, "couldn't make repos/");
        Failure::Internal
    })?;
    if let Err(failure) = gh::repo_clone(&shared.config, &remote, &destination, &|_| {}).await {
        tracing::warn!(%failure, %remote, "couldn't clone a Project from its remote");
        return Err(Failure::Sync(SyncFailure::ProjectNotReachable { remote }));
    }
    let real = std::fs::canonicalize(&destination).map_err(|_| Failure::NotARepository {
        path: destination.clone(),
    })?;
    put(shared, record, real, true)
}

/// Records `path` as `project`'s place here, with a folder name of its own
/// under `workspaces/`, and tells the hub.
fn put(
    shared: &Shared,
    project: Project,
    path: PathBuf,
    cloned: bool,
) -> Result<Response, Failure> {
    let id = project.id;
    let folders = crate::root::places(shared).workspaces();
    let slugs: Vec<String> = shared
        .state
        .records()
        .projects
        .values()
        .map(|entry| entry.place.slug.clone())
        .collect();
    let slug = naming::slug(project.name.as_str()).unwrap_or_else(|| "project".to_owned());
    let place = ProjectPlace {
        path,
        slug: naming::allocate(&slug, &taken(&folders, slugs.into_iter())),
        cloned,
    };
    shared
        .state
        .store()
        .local(|sql| store::put_project_place(sql, id, &place))
        .map_err(|error| crate::workspaces::internal(&error))?;
    let info = ProjectInfo {
        id,
        name: project.name.clone(),
        remote: project.remote.clone(),
        path: place.path.clone(),
        cloned,
    };
    shared.state.records().projects.insert(
        id,
        ProjectEntry {
            project,
            place,
            personal: ensemblr_core::layers::PersonalSettings::default(),
        },
    );
    shared.live.hub.put_project(info);
    Ok(here(id))
}
