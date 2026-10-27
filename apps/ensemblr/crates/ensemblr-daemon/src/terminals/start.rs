//! Starting a terminal: the kind's rules, its program, the queue's
//! admission, the control layer's origin for a shell or a Terminal agent
//! (phase 12), and the spawn, with the slot checked under the registry's
//! lock so two starts can't both take it.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::settings::{RunMode, Scripts};
use ensemblr_core::terminal::{
    GridSize, Redactor, TerminalId, TerminalKind, TerminalState, TuiHarness, offered_locally,
};
use ensemblr_core::{Lifecycle, WorkspaceId, layers};
use ensemblr_protocol::{Failure, StartTerminal, TerminalFailure, TerminalInfo, WorkState};
use ensemblr_terminal::{Program, SpawnSpec, StopHow, Terminal};

use super::registry::{self, Entry};
use super::{environment, executable, persist, settle};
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
/// `harness_not_found`); `spawn_failed`.
pub(crate) async fn start(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    start: StartTerminal,
) -> Result<TerminalInfo, Failure> {
    live(shared, workspace)?;
    let (worktree, env) = environment(shared, workspace)
        .await
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    let (kind, program, nonconcurrent) = what(shared, workspace, start, &env).await?;
    let plan = Plan {
        id: TerminalId::from_uuid(uuid::Uuid::now_v7()),
        kind,
        program,
        history: None,
        restored: false,
    };
    let info = spawn(shared, workspace, plan, worktree, env).await?;
    if nonconcurrent {
        stop_siblings(shared, workspace);
    }
    Ok(info)
}

/// What `start` runs, and whether it is a run script whose start stops
/// the other Workspaces' (`run_mode = "nonconcurrent"`).
async fn what(
    shared: &Shared,
    workspace: WorkspaceId,
    start: StartTerminal,
    env: &[(OsString, Option<OsString>)],
) -> Result<(TerminalKind, Program, bool), Failure> {
    let (kind, program) = match start {
        StartTerminal::Shell => (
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
        StartTerminal::Agent { harness } => {
            if !lock(&shared.terminals.settings).tui_harnesses {
                return Err(Failure::Terminal(TerminalFailure::AgentsDisabled));
            }
            agent(harness, env, false)?
        }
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

/// Brings back the kept terminal `id` of `workspace` with its saved
/// `history`: a Shell anew, a Terminal agent resuming its latest
/// conversation.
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
    let (kind, program) = match kind {
        TerminalKind::Agent { harness } => agent(harness, &env, true)?,
        kind => (
            kind,
            Program::LoginShell {
                shell: shared.terminals.login_shell.clone(),
            },
        ),
    };
    let plan = Plan {
        id,
        kind,
        program,
        history,
        restored: true,
    };
    spawn(shared, workspace, plan, worktree, env).await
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

/// `harness`'s TUI, found on the `PATH` in `env`, launched or resumed.
fn agent(
    harness: TuiHarness,
    env: &[(OsString, Option<OsString>)],
    resume: bool,
) -> Result<(TerminalKind, Program), Failure> {
    let path = env
        .iter()
        .rev()
        .find(|(name, _)| name == "PATH")
        .and_then(|(_, value)| value.as_deref());
    let program = path
        .into_iter()
        .flat_map(std::env::split_paths)
        .map(|directory| directory.join(harness.program()))
        .find(|candidate| candidate.is_absolute() && executable(candidate))
        .ok_or(Failure::Terminal(TerminalFailure::HarnessNotFound {
            harness,
        }))?;
    let flags = if resume {
        harness.resume_args()
    } else {
        harness.launch_args()
    };
    let argv = std::iter::once(program.into_os_string())
        .chain(flags.iter().map(OsString::from))
        .collect();
    Ok((TerminalKind::Agent { harness }, Program::Argv(argv)))
}

/// Admits `plan`, takes its slot and starts it.
async fn spawn(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    plan: Plan,
    worktree: PathBuf,
    mut env: Vec<(OsString, Option<OsString>)>,
) -> Result<TerminalInfo, Failure> {
    let plan = controlled(shared, workspace, plan, &mut env);
    let permit = shared
        .terminals
        .admission
        .admit(shared, workspace, &plan.kind, &plan.program)
        .await;
    let scrollback_bytes = lock(&shared.terminals.settings).scrollback_bytes();
    let mut registry = lock(&shared.terminals.registry);
    // Again, under the lock a closing Workspace drains with: it may have
    // started closing while this start waited.
    live(shared, workspace)?;
    let kind = claim(&mut registry, workspace, plan.kind, plan.restored)?;
    let spec = SpawnSpec {
        id: plan.id,
        program: plan.program,
        cwd: worktree,
        env,
        size: GridSize::DEFAULT,
        scrollback_bytes,
        read_only: kind.is_script(),
        detect_port: matches!(kind, TerminalKind::Run { .. }),
        history: plan.history,
        redactor: Redactor::with(crate::integrations::secrets::pairs(shared, Some(workspace))),
    };
    let terminal =
        Terminal::spawn(spec, registry::on_status(shared, workspace)).map_err(|error| {
            tracing::warn!(%error, %workspace, "a terminal didn't start");
            Failure::Terminal(TerminalFailure::SpawnFailed {
                failure: error.failure(),
            })
        })?;
    let entry = Entry {
        workspace,
        kind,
        terminal,
        restored: plan.restored,
        permit: Some(permit),
    };
    let info = entry.info();
    registry.insert(plan.id, entry);
    drop(registry);
    if !plan.restored {
        persist::remember(shared, plan.id, workspace, &info.kind);
    }
    registry::publish(shared, workspace);
    Ok(info)
}

/// An interactive shell's or a Terminal agent's share of the control layer
/// (phase 12): the Workspace's terminal origin in its environment, last,
/// and a Terminal agent's MCP arguments after its own. A script gets none
/// (Q7), nor does anything while the control server isn't listening.
fn controlled(
    shared: &Shared,
    workspace: WorkspaceId,
    plan: Plan,
    env: &mut Vec<(OsString, Option<OsString>)>,
) -> Plan {
    let Some(control) = crate::control::launch::terminal(shared, workspace, &plan.kind) else {
        return plan;
    };
    env.extend(control.environment);
    let program = match plan.program {
        Program::Argv(mut argv) => {
            argv.extend(control.arguments);
            Program::Argv(argv)
        }
        other => other,
    };
    Plan { program, ..plan }
}

/// Takes `kind`'s slot in `workspace`: a setup or run script already
/// running holds it, and one that has ended gives it up; a new Shell is
/// numbered after the others.
fn claim(
    registry: &mut HashMap<TerminalId, Entry>,
    workspace: WorkspaceId,
    kind: TerminalKind,
    restored: bool,
) -> Result<TerminalKind, Failure> {
    let slot = std::mem::discriminant(&kind);
    let same =
        |entry: &Entry| entry.workspace == workspace && std::mem::discriminant(&entry.kind) == slot;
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
/// Workspaces stop, best effort and without waiting.
fn stop_siblings(shared: &Shared, workspace: WorkspaceId) {
    let siblings: Vec<WorkspaceId> = {
        let records = shared.state.records();
        let Some(project) = records
            .workspaces
            .get(&workspace)
            .map(|entry| entry.workspace.project)
        else {
            return;
        };
        records
            .workspaces
            .values()
            .filter(|entry| entry.workspace.project == project && entry.workspace.id != workspace)
            .map(|entry| entry.workspace.id)
            .collect()
    };
    for sibling in siblings {
        if let Some(running) = registry::running_run(shared, sibling) {
            running.stop(StopHow::Term);
        }
    }
}
