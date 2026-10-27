//! The Subjects other Machines' events changed, folded again (ADR 0113):
//! a Workspace or a Project with a place here gets its record back in the
//! records and is published as phase 4 publishes them; one without stays
//! with the engine, so the feed can list it with Move here
//! ([`RemoteWorkspace`]). A Subject removed for good is neither.

use std::collections::BTreeMap;
use std::sync::Arc;

use ensemblr_core::events::{self, ProjectEvent, WorkspaceEvent};
use ensemblr_core::sync::SyncEvent;
use ensemblr_core::{Project, ProjectId, Workspace, WorkspaceId};
use ensemblr_event::{Recorded, Subject};
use ensemblr_protocol::RemoteWorkspace;

use super::meta;
use crate::shared::Shared;
use crate::state::lock;
use crate::store::{Store, StoreError};
use crate::sync::feed;
use crate::{projects, workspaces};

/// The records of the Workspaces and Projects with no place here.
#[derive(Debug, Default)]
pub(crate) struct Remote {
    workspaces: BTreeMap<WorkspaceId, Workspace>,
    projects: BTreeMap<ProjectId, Project>,
}

/// `subject`'s Workspace as its events say.
fn fold_workspace(events: &[Recorded<String>], id: WorkspaceId) -> Option<Workspace> {
    events.iter().fold(None, |state, event| {
        match ensemblr_event::from_json::<WorkspaceEvent>(&event.payload) {
            Ok(read) => events::fold_workspace(state, id, &read),
            Err(_) => state,
        }
    })
}

/// The Project of `workspace` as its owner shared it (`ProjectShared`):
/// all a Collaborator, who has none of the Project's events, knows of it.
fn shared_project(events: &[Recorded<String>], workspace: &Workspace) -> Option<Project> {
    let (name, remote) = events.iter().rev().find_map(|event| {
        match ensemblr_event::from_json::<WorkspaceEvent>(&event.payload) {
            Ok(WorkspaceEvent::Sync(SyncEvent::ProjectShared { name, remote })) => {
                Some((name, remote))
            }
            _ => None,
        }
    })?;
    Some(Project {
        id: workspace.project,
        name,
        remote: Some(remote),
    })
}

/// `subject`'s Project as its events say.
fn fold_project(events: &[Recorded<String>], id: ProjectId) -> Option<Project> {
    events.iter().fold(None, |state, event| {
        match ensemblr_event::from_json::<ProjectEvent>(&event.payload) {
            Ok(read) => events::fold_project(state, id, &read),
            Err(_) => state,
        }
    })
}

/// What folding one Subject again changed.
#[derive(Debug, Default)]
struct Changed {
    records: bool,
    remote: bool,
}

/// Folds `touched` again into the records, or the engine's own: then
/// publishes what changed.
pub(super) fn refold(shared: &Shared, touched: &[Subject]) -> Result<(), StoreError> {
    if touched.is_empty() {
        return Ok(());
    }
    let mut changed = Changed::default();
    for subject in touched {
        let store = shared.state.store();
        let removed =
            store.read(|connection| meta::is_removed(connection, &subject.id.to_string()))?;
        let events = if removed {
            Vec::new()
        } else {
            store.subject_events(*subject)?
        };
        drop(store);
        if subject.kind == events::WORKSPACE {
            let id = WorkspaceId::from_uuid(subject.id);
            let folded =
                crate::collaborators::seen_here(shared, fold_workspace(&events, id), &events);
            if let Some(project) = folded.as_ref().and_then(|w| shared_project(&events, w)) {
                put_shared_project(shared, project, &mut changed);
            }
            put_workspace(shared, id, folded, &mut changed);
        } else if subject.kind == events::PROJECT {
            let id = ProjectId::from_uuid(subject.id);
            put_project(shared, id, fold_project(&events, id), &mut changed);
        }
    }
    if changed.records {
        projects::publish_all(shared);
        workspaces::publish_all(shared);
    }
    if changed.remote || changed.records {
        feed::workspaces_changed(shared);
    }
    Ok(())
}

fn put_workspace(
    shared: &Shared,
    id: WorkspaceId,
    folded: Option<Workspace>,
    changed: &mut Changed,
) {
    // A Workspace this Machine has a worktree for keeps its record while it
    // does; removing the worktree is the hand-over's.
    if let Some(entry) = shared.state.records().workspaces.get_mut(&id) {
        changed.records |= replace(&mut entry.workspace, folded);
        return;
    }
    changed.remote |= shared
        .sync
        .engine
        .with(|inner| keep(&mut inner.remote.workspaces, id, folded));
}

fn put_project(shared: &Shared, id: ProjectId, folded: Option<Project>, changed: &mut Changed) {
    if let Some(entry) = shared.state.records().projects.get_mut(&id) {
        changed.records |= replace(&mut entry.project, folded);
        return;
    }
    changed.remote |= shared
        .sync
        .engine
        .with(|inner| keep(&mut inner.remote.projects, id, folded));
}

/// Keeps `project`, which a shared Workspace names, unless its own events
/// or a place here already make it.
fn put_shared_project(shared: &Shared, project: Project, changed: &mut Changed) {
    if shared.state.records().projects.contains_key(&project.id) {
        return;
    }
    changed.remote |= shared.sync.engine.with(|inner| {
        let projects = &mut inner.remote.projects;
        let fresh = !projects.contains_key(&project.id);
        projects.entry(project.id).or_insert(project);
        fresh
    });
}

/// Replaces `record` with `folded`, when the events still make one:
/// whether it changed.
fn replace<T: PartialEq>(record: &mut T, folded: Option<T>) -> bool {
    match folded {
        Some(folded) if folded != *record => {
            *record = folded;
            true
        }
        _ => false,
    }
}

/// Keeps `folded` under `id` in `remote`, or nothing once the events make
/// none: whether it changed.
fn keep<K: Ord, T: PartialEq>(remote: &mut BTreeMap<K, T>, id: K, folded: Option<T>) -> bool {
    let changed = remote.get(&id) != folded.as_ref();
    match folded {
        Some(folded) => {
            remote.insert(id, folded);
        }
        None => {
            remote.remove(&id);
        }
    }
    changed
}

/// Folds every Workspace and Project the log holds that has no place here,
/// off the async threads, as this Machine signs in or starts signed in.
pub(super) fn load(shared: &Arc<Shared>) {
    let shared = Arc::clone(shared);
    tokio::task::spawn_blocking(move || {
        let loaded = remote_of(&shared);
        match loaded {
            Ok(remote) => {
                shared.sync.engine.with(|inner| inner.remote = remote);
                feed::workspaces_changed(&shared);
            }
            Err(error) => tracing::warn!(%error, "couldn't fold the Workspaces on other Machines"),
        }
    });
}

fn remote_of(shared: &Shared) -> Result<Remote, StoreError> {
    let (by_subject, removed) = logged(&shared.state.store())?;
    let records = shared.state.records();
    let mut remote = Remote::default();
    for ((workspace, id), events) in by_subject {
        if removed.contains(&id) {
            continue;
        }
        if workspace {
            let id = WorkspaceId::from_uuid(id);
            let folded = fold_workspace(&events, id);
            if let Some(project) = folded.as_ref().and_then(|w| shared_project(&events, w))
                && !records.projects.contains_key(&project.id)
            {
                remote.projects.entry(project.id).or_insert(project);
            }
            if !records.workspaces.contains_key(&id)
                && let Some(folded) = folded
            {
                remote.workspaces.insert(id, folded);
            }
        } else {
            let id = ProjectId::from_uuid(id);
            if !records.projects.contains_key(&id)
                && let Some(folded) = fold_project(&events, id)
            {
                remote.projects.insert(id, folded);
            }
        }
    }
    Ok(remote)
}

/// Each Workspace's and Project's events in the log, by whether it is a
/// Workspace and its id, and the ids removed for good.
type Logged = (
    BTreeMap<(bool, uuid::Uuid), Vec<Recorded<String>>>,
    Vec<uuid::Uuid>,
);

fn logged(store: &Store) -> Result<Logged, StoreError> {
    let mut by_subject: BTreeMap<(bool, uuid::Uuid), Vec<Recorded<String>>> = BTreeMap::new();
    for (workspace, kind) in [(true, events::WORKSPACE), (false, events::PROJECT)] {
        store.each(kind, |(id, payload)| {
            // Folding wants the events; their ids and times don't matter.
            by_subject
                .entry((workspace, id))
                .or_default()
                .push(Recorded {
                    id: ensemblr_event::EventId {
                        machine: ensemblr_core::MachineId::from_uuid(uuid::Uuid::nil()),
                        sequence: 0,
                    },
                    at: ensemblr_event::Hlc::ZERO,
                    subject: None,
                    payload: payload.to_owned(),
                });
        })?;
    }
    let removed: Vec<uuid::Uuid> = by_subject
        .keys()
        .map(|(_, id)| *id)
        .filter(|id| {
            store
                .read(|connection| meta::is_removed(connection, &id.to_string()))
                .unwrap_or(false)
        })
        .collect();
    Ok((by_subject, removed))
}

/// What `project` is, from its events or a shared Workspace's, when it has
/// no place here.
pub(crate) fn project(shared: &Shared, project: ProjectId) -> Option<Project> {
    lock(&shared.sync.engine.state)
        .remote
        .projects
        .get(&project)
        .cloned()
}

/// The Workspaces with no worktree here, as the sidebar and the Board list
/// them, by id. One whose Project's name hasn't arrived yet waits for it.
pub(crate) fn workspaces(shared: &Shared) -> Vec<(WorkspaceId, RemoteWorkspace)> {
    let names: BTreeMap<ProjectId, ensemblr_core::ProjectName> = shared
        .state
        .records()
        .projects
        .iter()
        .map(|(id, entry)| (*id, entry.project.name.clone()))
        .collect();
    let inner = lock(&shared.sync.engine.state);
    inner
        .remote
        .workspaces
        .iter()
        .filter_map(|(id, workspace)| {
            let project_name = names
                .get(&workspace.project)
                .or_else(|| {
                    inner
                        .remote
                        .projects
                        .get(&workspace.project)
                        .map(|project| &project.name)
                })?
                .clone();
            Some((
                *id,
                RemoteWorkspace {
                    project: workspace.project,
                    project_name,
                    name: workspace.name.clone(),
                    branch: workspace.branch.clone(),
                    column: workspace.column,
                },
            ))
        })
        .collect()
}
