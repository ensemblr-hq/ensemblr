//! The setup script (phase plan §4.5): run when a Workspace opens, is
//! created or restored, unless the fingerprint of its command and
//! lockfiles is the one its last successful run left (Ensemblr 0.2
//! ADR 0034). Its output goes to the Workspace's setup log; it runs in a
//! process group of its own, which archive, delete and shutdown end.

use std::fs::OpenOptions;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;

use ensemblr_core::fingerprint::{LOCKFILES, fingerprint};
use ensemblr_core::{Lifecycle, WorkspaceId, layers};
use ensemblr_protocol::{SetupState, WorkState};

use crate::shared::Shared;
use crate::state::Running;
use crate::store::{self, SetupMark};
use crate::{settings, spawn, workspaces};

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
    if let Some(entry) = shared.state.records().workspaces.get_mut(&workspace) {
        entry.setup = setup;
    }
    workspaces::publish(shared, workspace);
}

/// The fingerprint of `command` and the lockfiles at `worktree`'s root.
async fn fingerprint_at(worktree: &Path, command: &str) -> [u8; 32] {
    let mut present = Vec::new();
    for name in LOCKFILES {
        if let Ok(bytes) = tokio::fs::read(worktree.join(name)).await {
            present.push((*name, bytes));
        }
    }
    let present: Vec<(&str, &[u8])> = present
        .iter()
        .map(|(name, bytes)| (*name, bytes.as_slice()))
        .collect();
    fingerprint(command, &present)
}

async fn run(shared: &Shared, workspace: WorkspaceId) {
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
    let Ok(layers) = settings::workspace_layers(shared, workspace) else {
        return;
    };
    let Some(command) = layers::setup_command(&layers.layers()) else {
        set(shared, workspace, SetupState::NotConfigured);
        return;
    };
    let Some((worktree, environment)) = workspaces::environment(shared, workspace) else {
        return;
    };
    let before = fingerprint_at(&worktree, &command).await;
    if mark.is_some_and(|mark| mark.command == command && mark.fingerprint == before) {
        set(shared, workspace, SetupState::Skipped);
        return;
    }
    set(shared, workspace, SetupState::Running);
    let status = execute(shared, workspace, &worktree, &command, environment).await;
    if status != Some(0) {
        set(shared, workspace, SetupState::Failed { status });
        return;
    }
    let mark = SetupMark {
        fingerprint: fingerprint_at(&worktree, &command).await,
        command,
        completed_at: chrono::Utc::now().to_rfc3339(),
    };
    let stored = shared
        .state
        .store()
        .local(|sql| store::put_mark(sql, workspace, Some(&mark)));
    if let Err(error) = stored {
        tracing::error!(%error, %workspace, "couldn't keep the setup mark");
    } else if let Some(entry) = shared.state.records().workspaces.get_mut(&workspace) {
        entry.mark = Some(mark);
    }
    set(shared, workspace, SetupState::Succeeded);
}

/// Runs `command` in `worktree` with the Workspace's variables, its output
/// appended to the setup log. Its exit status; `None` when it couldn't
/// start or a signal ended it.
pub(super) async fn execute(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: &Path,
    command: &str,
    environment: Vec<(&'static str, std::ffi::OsString)>,
) -> Option<i32> {
    let log = shared.config.places.setup_log(workspace);
    let opened = log
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| OpenOptions::new().create(true).append(true).open(&log))
        .and_then(|file| Ok((file.try_clone()?, file)));
    let (stdout, stderr) = match opened {
        Ok((stdout, stderr)) => (Stdio::from(stdout), Stdio::from(stderr)),
        Err(error) => {
            tracing::warn!(%error, log = %log.display(), "couldn't open the setup log");
            (Stdio::null(), Stdio::null())
        }
    };
    let mut script = spawn::script(&shared.config, command);
    script
        .current_dir(worktree)
        .envs(environment)
        .stdout(stdout)
        .stderr(stderr);
    let mut child = match script.spawn() {
        Ok(child) => child,
        Err(error) => {
            tracing::warn!(%error, %workspace, "couldn't start the setup script");
            return None;
        }
    };
    if let Some(running) = shared.state.setups().get_mut(&workspace) {
        running.leader = child.id();
    }
    match child.wait().await {
        Ok(status) => status.code(),
        Err(error) => {
            tracing::warn!(%error, %workspace, "lost the setup script");
            None
        }
    }
}
