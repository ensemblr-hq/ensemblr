//! Starting a terminal: the kind's rules, its program, the queue's
//! admission, the control layer's origin for a shell (phase 12), and the spawn, with the slot checked under the registry's
//! lock so two starts can't both take it. A `command` start is a Shell
//! with the composer's `!` line typed at it (ADR 0188).

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::settings::{RunMode, Scripts};
use ensemblr_core::terminal::{
    GridSize, Input, Redactor, TerminalId, TerminalKind, TerminalState, offered_locally,
};
use ensemblr_core::{Lifecycle, WorkspaceId, WorktreeId, layers};
use ensemblr_protocol::{
    Failure, StartTerminal, TerminalFailure, TerminalInfo, TerminalOp, WorkState,
};
use ensemblr_terminal::{Program, SpawnSpec, StopHow, Terminal};

use super::env::environment_in;
use super::registry::{self, Entry};
use super::{environment, persist, settle};
use crate::settings;
use crate::shared::Shared;
use crate::state::lock;

/// What to start.
struct Plan {
    id: TerminalId,
    kind: TerminalKind,
    program: Program,
    /// Saved scrollback, for one that comes back.
    history: Option<Vec<u8>>,
    restored: bool,
}

/// Starts a terminal in `workspace`, for a client, for the setup runner
/// and for `auto_run_after_setup`.
///
/// # Errors
///
/// `unknown_workspace`, `already_archived` or `workspace_busy` for a
/// Workspace with no live worktree; the kind's own refusals
/// (`no_setup_script`, `no_run_scripts`, `unknown_run_script`,
/// `not_available_locally`, `conflict`, `agents_disabled`,
/// `harness_not_found`); `spawn_failed`; for a `command`, an invalid
/// `line` when it is blank, and the input's refusals.
pub(crate) async fn start(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    start: StartTerminal,
) -> Result<TerminalInfo, Failure> {
    start_as(shared, workspace, None, start, true, None).await
}

/// [`start`], whose shell holds the Workspace's control token only when
/// `control` is set: a sub-agent's gets none. A terminal a control call
/// starts carries that caller's agent `mark` over its environment, whatever
/// its kind (ADR 0237); the user's carry none. A shell or command a Session
/// in a Child worktree starts runs in that child's folder (`worktree`), as
/// does a Setup started for one; the Dock's Run slot stays in the root,
/// whoever starts it (ADR 0177, 0205). A nonconcurrent Run stops sibling
/// scripts and waits for them so it can reuse a fixed port. A typed command
/// goes through the user's input path and publishes the Dock before focusing
/// it (ADR 0188).
///
/// # Errors
///
/// As [`start`].
///
/// `workspace` is the one it starts in.
pub(crate) async fn start_as(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    start: StartTerminal,
    control: bool,
    mark: Option<(OsString, Option<OsString>)>,
) -> Result<TerminalInfo, Failure> {
    if shared.updates.admit().is_none() {
        return Err(Failure::UpdateInProgress);
    }
    shared.state.refuse_if_held(workspace)?;
    live(shared, workspace)?;
    let typed = typed(&start)?;
    let worktree = match start {
        StartTerminal::Shell | StartTerminal::Command { .. } | StartTerminal::Setup => worktree,
        StartTerminal::Run { .. } => None,
    };
    let (folder, mut env) = environment_in(shared, workspace, worktree).await?;
    env.extend(mark);
    let (kind, program, nonconcurrent) = what(shared, workspace, start).await?;
    let plan = Plan {
        id: TerminalId::from_uuid(uuid::Uuid::now_v7()),
        kind,
        program,
        history: None,
        restored: false,
    };
    let turn = if nonconcurrent {
        Some(shared.terminals.nonconcurrent.lock().await)
    } else {
        None
    };
    if nonconcurrent {
        if shared.updates.admit().is_none() {
            return Err(Failure::UpdateInProgress);
        }
        let stopped = stop_siblings(shared, workspace);
        let settle = tokio::task::spawn_blocking(move || {
            for terminal in stopped {
                let _settled =
                    terminal.wait_settled(ensemblr_terminal::STOP_GRACE + Duration::from_secs(1));
            }
        });
        if let Err(error) = settle.await {
            tracing::warn!(%error, %workspace, "waiting for the sibling run scripts to stop failed");
        }
    }
    let info = spawn(shared, workspace, plan, (folder, worktree), env, control)?;
    drop(turn);
    if let Some(text) = typed {
        let input = TerminalOp::Input {
            input: Input::Text(text.clone()),
        };
        if let Err(failure) = super::ops::run(shared, info.id, input) {
            if let Err(error) = registry::stop(shared, info.id, true) {
                tracing::warn!(?error, terminal = %info.id, "a shell that couldn't be typed into didn't close");
            }
            return Err(failure);
        }
        crate::review::terminal_line(shared, workspace, &text);
        shared.live.hub.flush();
        crate::control::show_terminal(shared, workspace, info.id);
    }
    Ok(info)
}

/// What a `command` start types: its line, trimmed, with a return after
/// and each newline a return, as a keyboard submits it.
///
/// # Errors
///
/// An invalid `line` when it is blank.
fn typed(start: &StartTerminal) -> Result<Option<String>, Failure> {
    let StartTerminal::Command { line } = start else {
        return Ok(None);
    };
    let line = line.trim();
    if line.is_empty() {
        return Err(Failure::InvalidRequest {
            field: "line".to_owned(),
        });
    }
    Ok(Some(format!(
        "{}\r",
        line.replace("\r\n", "\r").replace('\n', "\r")
    )))
}

/// What `start` runs, and whether it is a run script whose start stops
/// the other Workspaces' (`run_mode = "nonconcurrent"`).
async fn what(
    shared: &Shared,
    workspace: WorkspaceId,
    start: StartTerminal,
) -> Result<(TerminalKind, Program, bool), Failure> {
    let (kind, program) = match start {
        StartTerminal::Shell | StartTerminal::Command { .. } => (
            TerminalKind::Shell { ordinal: 0 },
            Program::LoginShell {
                shell: shared.terminals.login_shell.clone(),
            },
        ),
        StartTerminal::Setup => {
            let layers = settings::workspace_layers(shared, workspace)?;
            let command = layers::setup_command(&layers.layers())
                .ok_or(Failure::Terminal(TerminalFailure::NoSetupScript))?;
            (TerminalKind::Setup, script(shared, command))
        }
        StartTerminal::Run {
            script: name,
            restart,
        } => return run(shared, workspace, name, restart).await,
    };
    Ok((kind, program, false))
}

/// The run script `name` names, or the default; a `restart` stops the
/// one running first and waits for it.
async fn run(
    shared: &Shared,
    workspace: WorkspaceId,
    name: Option<String>,
    restart: bool,
) -> Result<(TerminalKind, Program, bool), Failure> {
    let scripts = scripts(shared, workspace)?;
    let (chosen, command) = choose(&scripts, name)?;
    if restart && let Some(running) = registry::running_run(shared, workspace) {
        if shared.updates.admit().is_none() {
            return Err(Failure::UpdateInProgress);
        }
        running.stop(StopHow::Term);
        settle(vec![running]).await;
    }
    let nonconcurrent = scripts.run_mode == Some(RunMode::Nonconcurrent);
    Ok((
        TerminalKind::Run { script: chosen },
        script(shared, command),
        nonconcurrent,
    ))
}

/// Brings back the kept terminal `id` of `workspace` in `shared`, a `kind`
/// one, with its saved `history`: a Shell anew. Returns its Dock entry or why
/// it couldn't start.
pub(super) async fn restore(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    id: TerminalId,
    kind: TerminalKind,
    history: Option<Vec<u8>>,
) -> Result<TerminalInfo, Failure> {
    let (worktree, env) = environment(shared, workspace)
        .await
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    let program = Program::LoginShell {
        shell: shared.terminals.login_shell.clone(),
    };
    let plan = Plan {
        id,
        kind,
        program,
        history,
        restored: true,
    };
    spawn(shared, workspace, plan, (worktree, None), env, true)
}

/// Refuses a Workspace that has no live worktree, or one being changed.
fn live(shared: &Shared, workspace: WorkspaceId) -> Result<(), Failure> {
    let records = shared.state.records();
    let entry = records
        .workspaces
        .get(&workspace)
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    if entry.workspace.lifecycle != Lifecycle::Live || entry.work == WorkState::Missing {
        return Err(Failure::AlreadyArchived);
    }
    if matches!(entry.work, WorkState::Archiving | WorkState::Deleting) {
        return Err(Failure::WorkspaceBusy { workspace });
    }
    Ok(())
}

/// `workspace`'s `[scripts]`, as its worktree's settings say.
fn scripts(shared: &Shared, workspace: WorkspaceId) -> Result<Scripts, Failure> {
    shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.settings.settings.scripts.clone())
        .ok_or(Failure::UnknownWorkspace { workspace })
}

/// The run script `name` names, or the default: its name and command.
fn choose(scripts: &Scripts, name: Option<String>) -> Result<(String, String), Failure> {
    let refused = |failure| Failure::Terminal(failure);
    if scripts.run.is_empty() {
        return Err(refused(TerminalFailure::NoRunScripts));
    }
    let chosen = match name {
        Some(name) => scripts
            .run
            .iter()
            .find(|script| script.name == name)
            .ok_or_else(|| refused(TerminalFailure::UnknownRunScript { name }))?,
        None => scripts
            .default_script()
            .ok_or(refused(TerminalFailure::NoRunScripts))?,
    };
    if !offered_locally(chosen) {
        return Err(refused(TerminalFailure::NotAvailableLocally {
            name: chosen.name.clone(),
        }));
    }
    Ok((chosen.name.clone(), chosen.command.clone()))
}

/// A repository's `command` under the POSIX script shell.
fn script(shared: &Shared, command: String) -> Program {
    Program::Script {
        shell: shared.terminals.script_shell.clone(),
        command,
    }
}

/// Starts `plan` for `workspace` of `shared`'s in `cwd` with `env`, plus the
/// control layer's origin when `control`, under update admission and the
/// terminal registry lock. `child` terminals stay transient. Remembers a
/// new root shell only while it is still registered. Returns its Dock entry
/// or the refusal that prevented it from starting.
fn spawn(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    plan: Plan,
    (cwd, child): (PathBuf, Option<WorktreeId>),
    mut env: Vec<(OsString, Option<OsString>)>,
    control: bool,
) -> Result<TerminalInfo, Failure> {
    if control {
        controlled(shared, workspace, &mut env, &plan.kind);
    }
    let permit = super::admit(shared, &plan.kind, &plan.program);
    let scrollback_bytes = lock(&shared.terminals.settings).scrollback_bytes();
    let mut registry = lock(&shared.terminals.registry);
    live(shared, workspace)?;
    let kind = claim(&mut registry, (workspace, child), plan.kind, plan.restored)?;
    let spec = SpawnSpec {
        id: plan.id,
        program: plan.program,
        cwd,
        env,
        size: GridSize::DEFAULT,
        scrollback_bytes,
        read_only: kind.is_script(),
        detect_port: matches!(kind, TerminalKind::Run { .. }),
        history: plan.history,
        redactor: Redactor::with(crate::integrations::secrets::pairs(shared, Some(workspace))),
    };
    let admitted = shared.updates.admit().ok_or(Failure::UpdateInProgress)?;
    let terminal =
        Terminal::spawn(spec, registry::on_status(shared, workspace)).map_err(|error| {
            tracing::warn!(%error, %workspace, "a terminal didn't start");
            Failure::Terminal(TerminalFailure::SpawnFailed {
                failure: error.failure(),
            })
        })?;
    let entry = Entry {
        workspace,
        worktree: child,
        kind,
        terminal,
        restored: plan.restored,
        permit: Some(permit),
    };
    let info = entry.info();
    registry.insert(plan.id, entry);
    drop(admitted);
    drop(registry);
    if !plan.restored && child.is_none() {
        persist::remember(shared, plan.id, workspace, &info.kind);
        if !lock(&shared.terminals.registry).contains_key(&plan.id) {
            persist::forget(shared, workspace, plan.id);
        }
    }
    registry::publish(shared, workspace);
    Ok(info)
}

/// An interactive shell's share of the control layer (phase 12): the
/// Workspace's terminal origin in its environment, last. A script gets
/// none (Q7), nor does anything while the control server isn't listening.
fn controlled(
    shared: &Shared,
    workspace: WorkspaceId,
    env: &mut Vec<(OsString, Option<OsString>)>,
    kind: &TerminalKind,
) {
    if let Some(control) = crate::control::launch::terminal(shared, workspace, kind) {
        env.extend(control);
    }
}

/// Takes `kind`'s slot in `workspace`: a setup or run script already
/// running holds it, and one that has ended gives it up; a new Shell is
/// numbered after the others.
fn claim(
    registry: &mut HashMap<TerminalId, Entry>,
    (workspace, worktree): (WorkspaceId, Option<WorktreeId>),
    kind: TerminalKind,
    restored: bool,
) -> Result<TerminalKind, Failure> {
    let slot = std::mem::discriminant(&kind);
    // A script's slot is its worktree's: a child's Setup never holds the
    // root's.
    let same = |entry: &Entry| {
        entry.workspace == workspace
            && entry.worktree == worktree
            && std::mem::discriminant(&entry.kind) == slot
    };
    if kind.is_script() {
        let holder = registry.iter().find(|(_, entry)| {
            same(entry) && entry.terminal.status().state == TerminalState::Running
        });
        if let Some((holder, _)) = holder {
            return Err(Failure::Terminal(TerminalFailure::Conflict {
                holder: *holder,
            }));
        }
        // An ended one gives up its tab, and what it left running stops.
        let ended: Vec<TerminalId> = registry
            .iter()
            .filter(|(_, entry)| same(entry))
            .map(|(id, _)| *id)
            .collect();
        for id in ended {
            if let Some(entry) = registry.remove(&id) {
                entry.terminal.stop(StopHow::Term);
            }
        }
    }
    if let TerminalKind::Shell { .. } = kind
        && !restored
    {
        let last = registry
            .values()
            .filter(|entry| entry.workspace == workspace)
            .filter_map(|entry| match entry.kind {
                TerminalKind::Shell { ordinal } => Some(ordinal),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        return Ok(TerminalKind::Shell {
            ordinal: last.saturating_add(1),
        });
    }
    Ok(kind)
}

/// `run_mode = "nonconcurrent"`: the run scripts of the Project's other
/// Workspaces are told to stop, best effort; the stopped terminals come back
/// so the caller can wait for them to settle.
fn stop_siblings(shared: &Shared, workspace: WorkspaceId) -> Vec<Terminal> {
    let siblings: Vec<WorkspaceId> = {
        let records = shared.state.records();
        let Some(project) = records
            .workspaces
            .get(&workspace)
            .map(|entry| entry.workspace.project)
        else {
            return Vec::new();
        };
        records
            .workspaces
            .values()
            .filter(|entry| entry.workspace.project == project && entry.workspace.id != workspace)
            .map(|entry| entry.workspace.id)
            .collect()
    };
    siblings
        .into_iter()
        .filter_map(|sibling| registry::running_run(shared, sibling))
        .inspect(|running| running.stop(StopHow::Term))
        .collect()
}
