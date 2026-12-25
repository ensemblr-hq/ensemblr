//! Workspaces: create, adopt or refuse, copy files, run setup, name,
//! rename, move on the Board, archive, restore, delete (phase 4,
//! Builder C) and continue after a merge (ADR 0156). What `live` asks of
//! the lifecycle is here too.

mod archive;
mod base;
mod board;
pub(crate) mod children;
mod copy_files;
pub(crate) mod create;
mod head;
mod names;
#[cfg(test)]
pub(crate) mod pause;
mod restore;
mod setup;
mod sources;
mod successor;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::env::{WorkspaceVars, workspace_env};
use ensemblr_core::events::{self, WorkspaceEvent, fold_workspace};
use ensemblr_core::layers;
use ensemblr_core::naming::Taken;
use ensemblr_core::{Lifecycle, ProjectId, Source, Tracker, WorkspaceId, WorktreeId};
use ensemblr_protocol::{
    Failure, Notice, Response, WatchState, WorkState, WorkspaceDetail, WorkspaceSummary,
};
use rusqlite::Transaction;

pub(crate) use archive::{
    archive, archive_for_move, delete, delete_unlocked, delete_untouched, set_locked,
};
pub(crate) use board::set_column;
pub(crate) use create::adopt;
pub(crate) use create::create;
pub(crate) use create::{Allocated, allocate, arrived, choosing_port};
pub(crate) use head::checked_out_branch;
pub(crate) use names::{
    propose_name, rename, repair_at_start, retitle, set_base, set_branch_name, set_pinned,
};
pub(crate) use restore::restore;
pub(crate) use setup::stop_all as stop_setups;
pub(crate) use sources::{branches, issues, pull_requests};
pub(crate) use successor::continue_on;

use crate::git::{WorkspaceGit, read};
use crate::settings::{self, LayerData};
use crate::shared::Shared;
use crate::state::{Records, WorkspaceEntry};
use crate::store::StoreError;
use crate::{gh, review, sessions, store};

/// Where `workspace`'s git is, for the watcher and the change stats.
///
/// # Errors
///
/// [`Failure::UnknownWorkspace`], or [`Failure::AlreadyArchived`] for one
/// with no worktree.
pub(crate) fn git(shared: &Shared, workspace: WorkspaceId) -> Result<WorkspaceGit, Failure> {
    let (path, base, live) = {
        let records = shared.state.records();
        let entry = records
            .workspaces
            .get(&workspace)
            .ok_or(Failure::UnknownWorkspace { workspace })?;
        (
            entry.place.path.clone(),
            entry.workspace.base.clone(),
            entry.workspace.lifecycle == Lifecycle::Live && entry.work != WorkState::Missing,
        )
    };
    if !live {
        return Err(Failure::AlreadyArchived);
    }
    let remote = layers::remote(&settings::workspace_layers(shared, workspace)?.layers());
    git_dirs(&path)
        .map(|(git_dir, common_dir)| WorkspaceGit {
            worktree: path,
            git_dir,
            common_dir,
            remote,
            base,
            request: review::last_pr(shared, workspace).as_ref().map(Into::into),
        })
        .ok_or(Failure::AlreadyArchived)
}

/// The most a `.git` file or `commondir` may hold: one path.
const GIT_POINTER_MAX: u64 = 64 << 10;

/// The git directory of the worktree at `worktree` and the repository's
/// shared one, canonicalised, read from its `.git` file and `commondir`.
fn git_dirs(worktree: &Path) -> Option<(PathBuf, PathBuf)> {
    let dot_git = worktree.join(".git");
    let git_dir = if dot_git.is_dir() {
        dot_git
    } else {
        // An agent can replace its worktree's `.git`, so it is read bounded.
        let text = crate::files::read_small_text(&dot_git, GIT_POINTER_MAX)?;
        worktree.join(text.trim().strip_prefix("gitdir:")?.trim())
    };
    let git_dir = std::fs::canonicalize(git_dir).ok()?;
    let common_dir =
        match crate::files::read_small_text(&git_dir.join("commondir"), GIT_POINTER_MAX) {
            Some(relative) => std::fs::canonicalize(git_dir.join(relative.trim())).ok()?,
            None => git_dir.clone(),
        };
    Some((git_dir, common_dir))
}

/// Whether `path` holds a git checkout: its `.git` leads to a git
/// directory. A folder git half removed has none, and is `Missing`.
pub(crate) fn is_worktree(path: &Path) -> bool {
    git_dirs(path).is_some()
}

/// Clears what came back into an archived Workspace's folder after its
/// archive removed it: a build or a log that outlived the teardown.
pub(crate) fn sweep_archived(shared: &Shared) {
    let residue: Vec<PathBuf> = shared
        .state
        .records()
        .workspaces
        .values()
        .filter(|entry| entry.workspace.lifecycle == Lifecycle::Archived)
        .map(|entry| entry.place.path.clone())
        .filter(|path| path.exists())
        .collect();
    for path in residue {
        sweep(shared, &path);
    }
}

/// `workspace` got its first detail subscriber: run its setup script unless
/// its fingerprint is unchanged.
pub(crate) fn opened(shared: &Arc<Shared>, workspace: WorkspaceId) {
    setup::start(shared, workspace);
}

/// `workspace`'s `.ensemblr/settings.toml` may have changed: read it again
/// and put the Workspace's new detail to the hub.
pub(crate) fn settings_changed(shared: &Arc<Shared>, workspace: WorkspaceId) {
    reread_settings(shared, workspace);
    publish(shared, workspace);
}

/// Reads `workspace`'s settings file again, if its worktree is there.
pub(crate) fn reread_settings(shared: &Shared, workspace: WorkspaceId) {
    let Some(path) = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
        .map(|entry| entry.place.path.clone())
    else {
        return;
    };
    let parsed = settings::read(&path);
    if let Some(entry) = shared.state.records_mut().workspaces.get_mut(&workspace) {
        entry.settings = parsed;
    }
}

/// `entry` as every list shows it.
fn summary_of(shared: &Shared, records: &Records, entry: &WorkspaceEntry) -> WorkspaceSummary {
    let workspace = &entry.workspace;
    WorkspaceSummary {
        id: workspace.id,
        project: workspace.project,
        name: workspace.name.clone(),
        naming: workspace.naming,
        branch: workspace.branch.clone(),
        ownership: workspace.ownership,
        base: workspace.base.clone(),
        column: workspace.column,
        rank: workspace.rank.clone(),
        pinned: workspace.pinned,
        locked: workspace.locked,
        lifecycle: workspace.lifecycle,
        state: entry.work,
        setup: entry.setup,
        changes: shared.live.hub.changes(workspace.id),
        permission_mode: sessions::mode_of(shared, records, entry),
        activity: shared.live.hub.activity(workspace.id),
        pr: shared.live.hub.pr(workspace.id),
        pr_number: shared.live.hub.pr_number(workspace.id),
        moved_to: workspace.moved_to.clone(),
        children: children::summaries(shared, records, entry),
        asked_from_another_machine: shared.state.was_asked_from_another_machine(workspace.id),
        running: shared.live.hub.running(workspace.id),
        linear_issue: match &workspace.source {
            Source::Issue {
                tracker: Tracker::Linear(issue),
                ..
            } => Some(issue.clone()),
            _ => None,
        },
    }
}

/// `entry` in full. The hub keeps its own `files`, `watch` and changes.
fn detail_of(shared: &Shared, records: &Records, entry: &WorkspaceEntry) -> WorkspaceDetail {
    WorkspaceDetail {
        summary: summary_of(shared, records, entry),
        path: entry.place.path.clone(),
        port: entry.place.port,
        source: entry.workspace.source.clone(),
        settings: entry.settings.settings.clone(),
        settings_diagnostics: entry.settings.diagnostics.clone(),
        files: Vec::new(),
        watch: WatchState::Closed,
        dock: ensemblr_protocol::Dock::default(),
    }
}

/// Puts `workspace`'s detail to the hub.
pub(crate) fn publish(shared: &Shared, workspace: WorkspaceId) {
    let records = shared.state.records();
    let detail = records
        .workspaces
        .get(&workspace)
        .map(|entry| detail_of(shared, &records, entry));
    drop(records);
    if let Some(detail) = detail {
        shared.live.hub.put_workspace(detail);
    }
}

/// Every Workspace's detail, for the hub as the daemon starts.
pub(crate) fn publish_all(shared: &Shared) {
    let records = shared.state.records();
    let details: Vec<_> = records
        .workspaces
        .values()
        .map(|entry| detail_of(shared, &records, entry))
        .collect();
    drop(records);
    for detail in details {
        shared.live.hub.put_workspace(detail);
    }
}

/// Publishes `workspace` and answers with its summary and `notices`.
pub(crate) fn answer(
    shared: &Shared,
    workspace: WorkspaceId,
    notices: Vec<Notice>,
) -> Result<Response, Failure> {
    publish(shared, workspace);
    let records = shared.state.records();
    let summary = records
        .workspaces
        .get(&workspace)
        .map(|entry| summary_of(shared, &records, entry))
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    drop(records);
    Ok(Response::Workspace { summary, notices })
}

/// `ListWorkspaces`: live ones, or archived ones, by Project then name.
pub(crate) fn list(shared: &Shared, project: Option<ProjectId>, archived: bool) -> Response {
    let wanted = if archived {
        Lifecycle::Archived
    } else {
        Lifecycle::Live
    };
    let records = shared.state.records();
    let mut workspaces: Vec<_> = records
        .workspaces
        .values()
        .filter(|entry| entry.workspace.lifecycle == wanted)
        .filter(|entry| project.is_none_or(|project| entry.workspace.project == project))
        .map(|entry| summary_of(shared, &records, entry))
        .collect();
    drop(records);
    workspaces.sort_by(|one, two| (one.project, &one.name).cmp(&(two.project, &two.name)));
    Response::Workspaces { workspaces }
}

/// Sets what is happening to `workspace`, and tells the hub.
fn set_work(shared: &Shared, workspace: WorkspaceId, work: WorkState) {
    if let Some(entry) = shared.state.records_mut().workspaces.get_mut(&workspace) {
        entry.work = work;
    }
    publish(shared, workspace);
}

/// Appends `event` about `workspace`, with `local` in the same
/// transaction, then folds it into the record.
pub(crate) fn record(
    shared: &Shared,
    workspace: WorkspaceId,
    event: &WorkspaceEvent,
    local: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
) -> Result<(), Failure> {
    record_events(shared, workspace, std::slice::from_ref(event), local)
}

/// Records `events` and `local` for `workspace` in one transaction, then
/// folds them into the Workspace. A batch opening a Session takes the
/// Workspace operation lock for this write and checks that every opening
/// still has a live worktree.
pub(crate) fn record_events(
    shared: &Shared,
    workspace: WorkspaceId,
    events: &[WorkspaceEvent],
    local: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
) -> Result<(), Failure> {
    let opening = events
        .iter()
        .any(|event| matches!(event, WorkspaceEvent::SessionOpened { .. }));
    let _held = opening
        .then(|| shared.state.workspace_lock(workspace))
        .transpose()?;
    if opening {
        live_worktree(shared, workspace)?;
        for event in events {
            if let WorkspaceEvent::SessionOpened {
                worktree: Some(child),
                ..
            } = event
            {
                live_child(shared, workspace, *child)?;
            }
        }
    }
    shared
        .state
        .store()
        .record_events(events::WORKSPACE, workspace.uuid(), events, local)
        .map_err(|error| internal(&error))?;
    let mut records = shared.state.records_mut();
    let current = records
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.clone());
    let folded = events.iter().fold(current, |record, event| {
        record.and_then(|record| fold_workspace(Some(record), workspace, event))
    });
    match folded {
        Some(folded) => {
            if let Some(entry) = records.workspaces.get_mut(&workspace) {
                entry.workspace = folded;
            }
        }
        None => {
            records.workspaces.remove(&workspace);
        }
    }
    Ok(())
}

/// The worktree of `workspace` while it is live and ready: what the
/// attachment store and the file index work in.
pub(crate) fn live_worktree(shared: &Shared, workspace: WorkspaceId) -> Result<PathBuf, Failure> {
    let records = shared.state.records();
    let entry = records
        .workspaces
        .get(&workspace)
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    if entry.workspace.lifecycle != Lifecycle::Live || entry.work != WorkState::Ready {
        return Err(Failure::NoLiveWorkspace);
    }
    Ok(entry.place.path.clone())
}

/// Refuses a Child worktree that isn't one of `workspace`'s live ones: a
/// Session opens in no other (ADR 0205).
pub(crate) fn live_child(
    shared: &Shared,
    workspace: WorkspaceId,
    child: WorktreeId,
) -> Result<(), Failure> {
    let records = shared.state.records();
    let entry = records
        .workspaces
        .get(&workspace)
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    if entry.workspace.live_children().any(|live| live.id == child) {
        Ok(())
    } else {
        Err(Failure::WorktreeNotFound)
    }
}

/// Logs `error` and answers [`Failure::Internal`].
pub(crate) fn internal(error: &dyn std::fmt::Display) -> Failure {
    tracing::error!(%error, "the store failed");
    Failure::Internal
}

/// What new names in `project` must not take: every local branch of the
/// repository at `root`, every folder in `folder`, the Project's own under
/// `workspaces/`, and every slug its Workspaces hold.
fn taken(
    shared: &Shared,
    project: ProjectId,
    root: &Path,
    folder: Option<&Path>,
) -> Result<Taken, Failure> {
    let branches = read::open(root)
        .and_then(|repo| read::local_branches(&repo))
        .map_err(|error| {
            tracing::warn!(%error, "couldn't read the branches");
            Failure::GitFailed {
                command: ensemblr_protocol::GitCommand::Read,
                status: None,
            }
        })?;
    let mut slugs: BTreeSet<String> = folder
        .and_then(|folder| std::fs::read_dir(folder).ok())
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    slugs.extend(
        shared
            .state
            .records()
            .workspaces
            .values()
            .filter(|entry| entry.workspace.project == project)
            .map(|entry| entry.place.slug.clone()),
    );
    Ok(Taken {
        branches: branches.into_iter().collect(),
        slugs,
    })
}

/// Returns a new branch's prefix under `layers`, using `shared`'s cached
/// username for the Project's configured forge.
async fn prefix(shared: &Shared, layers: &LayerData) -> String {
    let login = login_for_root(shared, &layers.project_path).await;
    layers::branch_prefix(&layers.layers(), login.as_deref())
}

/// Returns the forge username for the checkout at `root` using `shared`, or none
/// when signed out or the Project disables forge integration. Reads the Project's
/// layered forge setting and caches successful usernames per host.
pub(crate) async fn login_for_root(shared: &Shared, root: &Path) -> Option<String> {
    let entry = shared
        .state
        .records()
        .projects
        .values()
        .find(|entry| entry.place.path == root)
        .cloned();
    let setting = entry
        .as_ref()
        .map_or(ensemblr_core::forge::ForgeSetting::Auto, |entry| {
            crate::forge::setting_of_entry(shared, entry)
        });
    if setting == ensemblr_core::forge::ForgeSetting::None {
        return None;
    }
    if let Some(repo) = crate::projects::origin_url_of(root)
        .and_then(|url| crate::forge::classify_url(shared, &url, setting))
        && repo.forge == ensemblr_core::forge::Forge::Gitlab
    {
        if let Some(user) = shared
            .review
            .hosts
            .accounts()
            .into_iter()
            .find(|account| account.host.eq_ignore_ascii_case(&repo.host))
            .and_then(|account| account.user)
        {
            return Some(user);
        }
        let answer = crate::glab::api(&shared.config, &repo.host, "GET", "user", &[], None)
            .await
            .ok()?;
        if !answer.ok() {
            return None;
        }
        let value: serde_json::Value = serde_json::from_slice(&answer.body).ok()?;
        let user = value
            .get("username")?
            .as_str()
            .filter(|user| !user.trim().is_empty())?
            .to_owned();
        let accounts = shared.review.hosts.accounts();
        let source = accounts
            .iter()
            .find(|account| account.host.eq_ignore_ascii_case(&repo.host))
            .map_or(ensemblr_core::setup::TokenSource::Stored, |account| {
                account.source.clone()
            });
        let updated = accounts
            .into_iter()
            .filter(|account| !account.host.eq_ignore_ascii_case(&repo.host))
            .chain(std::iter::once(crate::glab::GlabHost {
                host: repo.host.clone(),
                user: Some(user.clone()),
                source,
            }))
            .collect();
        shared.review.hosts.set(updated);
        return Some(user);
    }
    shared
        .state
        .gh_login
        .get_or_init(|| gh::login(&shared.config))
        .await
        .clone()
}

/// The reserved variables `workspace`'s processes get.
pub(crate) fn environment(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Option<(PathBuf, Vec<(&'static str, OsString)>)> {
    let root = crate::root::current(shared);
    let records = shared.state.records();
    let entry = records.workspaces.get(&workspace)?;
    let vars = WorkspaceVars {
        name: entry.workspace.name.as_str(),
        path: &entry.place.path,
        root: &root,
        default_branch: entry
            .workspace
            .base
            .as_ref()
            .map(ensemblr_core::BaseBranch::as_str),
        port: entry.place.port,
    };
    Some((entry.place.path.clone(), workspace_env(&vars)))
}

/// The folder `project`'s worktrees go in.
fn project_folder(shared: &Shared, slug: &str) -> PathBuf {
    crate::root::places(shared).workspaces().join(slug)
}

/// Whether `path` is somewhere a residue sweep may delete: inside the
/// root's `workspaces/`, holding no `.git`.
fn sweepable(shared: &Shared, path: &Path) -> bool {
    let workspaces = crate::root::places(shared).workspaces();
    path.starts_with(&workspaces) && path != workspaces && !path.join(".git").exists()
}

/// Removes what is left at `path` after git removed a worktree there, if
/// [`sweepable`].
fn sweep(shared: &Shared, path: &Path) {
    if path.exists()
        && sweepable(shared, path)
        && let Err(error) = std::fs::remove_dir_all(path)
    {
        tracing::warn!(%error, path = %path.display(), "couldn't clear a worktree's residue");
    }
}

/// Forgets a deleted Workspace's local rows in the same transaction as its
/// `Deleted` event.
pub(crate) fn drop_rows(
    workspace: WorkspaceId,
) -> impl FnOnce(&Transaction<'_>) -> Result<(), StoreError> {
    move |sql| store::drop_workspace(sql, workspace)
}
