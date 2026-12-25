//! The setup script (phase plan §4.5): run when a Workspace opens, is
//! created or restored, unless the fingerprint of its command and
//! lockfiles is the one its last successful run left (Ensemblr 0.2
//! ADR 0034). It runs in the Workspace's setup terminal (phase 9), whose
//! pane is its record, in a process group of its own, which archive,
//! delete and shutdown end. A run that exits 0 leaves the mark, then
//! starts the default run script when `auto_run_after_setup` says so.

use std::io;
use std::path::Path;
use std::sync::Arc;

use ensemblr_core::fingerprint::{LOCKFILES, fingerprint};
use ensemblr_core::{Lifecycle, WorkspaceId, layers};
use ensemblr_protocol::settings::{RepoKey, SettingsResponse};
use ensemblr_protocol::{Failure, Response, SetupState, StartTerminal, TerminalFailure, WorkState};

use crate::files;
use crate::shared::Shared;
use crate::state::Running;
use crate::store::{self, SetupMark};
use crate::{repo_settings, settings, spawn, terminals, workspaces};

/// Starts `workspace`'s setup in the background, unless it is running.
pub(super) fn start(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let mut setups = shared.state.setups();
    if setups.contains_key(&workspace) {
        return;
    }
    let owned = Arc::clone(shared);
    let task = tokio::spawn(async move {
        run(&owned, workspace).await;
        owned.state.setups().remove(&workspace);
    });
    setups.insert(
        workspace,
        Running {
            leader: None,
            task: task.abort_handle(),
        },
    );
}

/// Ends `workspace`'s setup script and everything it started, if it is
/// running.
pub(super) fn stop(shared: &Shared, workspace: WorkspaceId) {
    let running = shared.state.setups().remove(&workspace);
    if let Some(running) = running {
        end(&running);
        set(shared, workspace, SetupState::NotRun);
    }
}

/// Ends every setup script, as the daemon stops.
pub(crate) fn stop_all(shared: &Shared) {
    let running: Vec<_> = shared
        .state
        .setups()
        .drain()
        .map(|(_, running)| running)
        .collect();
    for running in &running {
        end(running);
    }
}

fn end(running: &Running) {
    if let Some(leader) = running.leader {
        spawn::kill_group(leader);
    }
    running.task.abort();
}

/// Sets `workspace`'s setup state and tells the hub.
fn set(shared: &Shared, workspace: WorkspaceId, setup: SetupState) {
    if let Some(entry) = shared.state.records_mut().workspaces.get_mut(&workspace) {
        entry.setup = setup;
    }
    workspaces::publish(shared, workspace);
}

/// The most a lockfile may hold to count towards the fingerprint.
const LOCKFILE_MAX: u64 = 64 << 20;

/// The fingerprint of `command` and the lockfiles at `worktree`'s root. A
/// lockfile that isn't a regular file, or is over [`LOCKFILE_MAX`], counts
/// as absent.
async fn fingerprint_at(worktree: &Path, command: &str) -> [u8; 32] {
    let worktree = worktree.to_owned();
    let read = tokio::task::spawn_blocking(move || {
        LOCKFILES
            .iter()
            .filter_map(|name| {
                let path = worktree.join(name);
                match files::read_small(&path, LOCKFILE_MAX) {
                    Ok(bytes) => bytes.map(|bytes| (*name, bytes)),
                    Err(error) => {
                        if error.kind() != io::ErrorKind::NotFound {
                            tracing::warn!(%error, path = %path.display(), "lockfile left out");
                        }
                        None
                    }
                }
            })
            .collect::<Vec<_>>()
    })
    .await;
    let present = read.unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't read the lockfiles");
        Vec::new()
    });
    let present: Vec<(&str, &[u8])> = present
        .iter()
        .map(|(name, bytes)| (*name, bytes.as_slice()))
        .collect();
    fingerprint(command, &present)
}

async fn run(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let (ready, mark) = {
        let records = shared.state.records();
        let Some(entry) = records.workspaces.get(&workspace) else {
            return;
        };
        (
            entry.workspace.lifecycle == Lifecycle::Live && entry.work == WorkState::Ready,
            entry.mark.clone(),
        )
    };
    if !ready {
        return;
    }
    terminals::prefetch(shared, workspace);
    let Ok(layers) = settings::workspace_layers(shared, workspace) else {
        return;
    };
    let Some(command) = layers::setup_command(&layers.layers()) else {
        set(shared, workspace, SetupState::NotConfigured);
        return;
    };
    let Some((worktree, _)) = workspaces::environment(shared, workspace) else {
        return;
    };
    let auto_run = auto_run(
        shared,
        workspace,
        layers.committed.scripts.auto_run_after_setup,
    )
    .await;
    let before = fingerprint_at(&worktree, &command).await;
    if mark.is_some_and(|mark| mark.command == command && mark.fingerprint == before) {
        set(shared, workspace, SetupState::Skipped);
        return;
    }
    set(shared, workspace, SetupState::Running);
    let status = execute(shared, workspace).await;
    if status != Some(0) {
        set(shared, workspace, SetupState::Failed { status });
        return;
    }
    let mark = SetupMark {
        fingerprint: fingerprint_at(&worktree, &command).await,
        command,
        completed_at: chrono::Utc::now().to_rfc3339(),
    };
    keep_mark(shared, workspace, mark);
    set(shared, workspace, SetupState::Succeeded);
    if auto_run {
        run_default(shared, workspace).await;
    }
}

/// Keeps `mark`, so an unchanged setup is skipped next time.
fn keep_mark(shared: &Shared, workspace: WorkspaceId, mark: SetupMark) {
    let stored = shared
        .state
        .store()
        .local(|sql| store::put_mark(sql, workspace, Some(&mark)));
    if let Err(error) = stored {
        tracing::error!(%error, %workspace, "couldn't keep the setup mark");
    } else if let Some(entry) = shared.state.records_mut().workspaces.get_mut(&workspace) {
        entry.mark = Some(mark);
    }
}

/// Runs the setup script in `workspace`'s setup terminal, or waits for the
/// one the user started there. Its exit status; `None` when it couldn't
/// start or a signal ended it.
async fn execute(shared: &Arc<Shared>, workspace: WorkspaceId) -> Option<i32> {
    let terminal = match terminals::start(shared, workspace, StartTerminal::Setup).await {
        Ok(info) => info.id,
        Err(Failure::Terminal(TerminalFailure::Conflict { holder })) => holder,
        Err(failure) => {
            tracing::warn!(%failure, %workspace, "couldn't start the setup script");
            return None;
        }
    };
    terminals::exit_code(shared, terminal).await
}

/// Whether setup is followed by the default run script: what the Repo pane
/// shows for the key, so the repo's own value wins over the app setting.
/// `committed` stands in when the pane's read fails.
async fn auto_run(shared: &Arc<Shared>, workspace: WorkspaceId, committed: Option<bool>) -> bool {
    let project = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.project);
    let Some(project) = project else {
        return committed == Some(true);
    };
    let Ok(Response::Settings(SettingsResponse::RepoSettings { view })) =
        repo_settings::read(shared, project, Some(workspace)).await
    else {
        return committed == Some(true);
    };
    view.keys
        .iter()
        .find(|view| view.key == RepoKey::AutoRunAfterSetup)
        .and_then(|view| view.effective.as_ref())
        .is_some_and(|effective| effective.value == serde_json::Value::Bool(true))
}

/// `auto_run_after_setup`: the default run script, unless one runs.
async fn run_default(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let start = StartTerminal::Run {
        script: None,
        restart: false,
    };
    match terminals::start(shared, workspace, start).await {
        Ok(_) | Err(Failure::Terminal(TerminalFailure::Conflict { .. })) => {}
        Err(failure) => {
            tracing::info!(%failure, %workspace, "the default run script didn't start after setup");
        }
    }
}
