//! The terminal service (phase 9, ADR 0114): the one way the daemon starts
//! anything a person or a script watches. The dock's Shells, the setup
//! script and run scripts all start here, and phase 12's
//! control tools and compute queue go through it too, so the guardrails,
//! the queue, redaction and any later sandbox apply to every one.
//!
//! It owns, through `ensemblr-terminal`:
//!
//! - the registry of every terminal by Workspace, and the one-per-kind
//!   rules: one setup and one run script at a time in a Workspace (a second
//!   is `conflict`, naming the holder, unless it restarts), and
//!   `run_mode = "nonconcurrent"` stopping the run scripts of the Project's
//!   other Workspaces ([`start`]);
//! - the environment every terminal gets, never phase 4's
//!   `spawn::command`, whose quieting variables must not reach one: no
//!   inherited `ENSEMBLR_*`, `config.json`'s and the repository's variables,
//!   the worktree's login-shell `PATH` unless a layer sets `PATH` (even
//!   empty), `TERM`, a UTF-8 locale, then the five reserved variables
//!   ([`environment`]);
//! - the setup script, which phase 4's runner hands it, and
//!   `auto_run_after_setup`;
//! - the scrollback of Shells, saved `0600` under the
//!   worktree's `.context/terminals/<id>.log` when the daemon stops or the
//!   Workspace is archived, and their return after a restart;
//! - the subscriptions of the clients that show a terminal, flushed at most
//!   once per [`crate::hub::FRAME`];
//! - the compute queue's seam, which admits every start at once, a heavy
//!   setup or run script holding one of the queue's slots while it runs
//!   (phase 11; [`admit`]).

mod env;
mod login_path;
pub(crate) use login_path::readable as login_shell_readable;
mod ops;
mod persist;
mod registry;
mod start;
mod subscribe;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ensemblr_core::terminal::{TerminalConfig, TerminalId, TerminalKind, TerminalState};
use ensemblr_core::{WorkspaceId, WorktreeId};
use ensemblr_protocol::{Failure, Response, TerminalRequest, TerminalResponse};
use ensemblr_terminal::{Program, STOP_GRACE, StopHow, Terminal};

pub(crate) use env::environment;
pub(crate) use env::{ProjectEnvironment, environment_in, project_environment};
pub(crate) use registry::worktree_of;
pub(crate) use start::{start, start_as};

/// Stops the terminals that run in `worktree`, a Child worktree of
/// `workspace`, takes their tabs away and waits for them to end: a merge
/// back, a discard or a recovery of that child.
pub(crate) async fn stop_in_worktree(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) {
    let stopped = registry::take_worktree(shared, workspace, worktree);
    if !stopped.is_empty() {
        settle(stopped).await;
    }
}
pub(crate) use subscribe::{disconnected, subscribe, unsubscribe};

use crate::config::Config;
use crate::shared::Shared;
use crate::state::lock;

/// How long a stop waits past [`STOP_GRACE`] for the `SIGKILL` to land.
const KILL_WAIT: Duration = Duration::from_secs(1);

/// The shells scripts run in, the first that exists: a POSIX shell, as
/// committed scripts use `VAR=value cmd`, which fish rejects, and expect
/// `sh`'s rules rather than zsh's.
const SCRIPT_SHELLS: [&str; 3] = ["/bin/sh", "/bin/bash", "/bin/zsh"];

/// Every terminal the daemon runs, by Workspace.
#[derive(Debug)]
pub(crate) struct Terminals {
    registry: Mutex<HashMap<TerminalId, registry::Entry>>,
    subscriptions: Mutex<Vec<subscribe::Subscription>>,
    paths: login_path::LoginPaths,
    /// The user's login shell: the passwd record's, else `SHELL`'s.
    login_shell: PathBuf,
    /// The POSIX shell scripts run in.
    script_shell: PathBuf,
    /// Whether to ask the user's login shell for a worktree's `PATH`. Off
    /// where the daemon runs none of the user's own programs
    /// (`Config::harnesses`, off in tests): its startup files are theirs.
    capture: bool,
    /// `config.json`'s terminal settings, as last read.
    settings: Mutex<TerminalConfig>,
    /// Held from a nonconcurrent run script's stop of its siblings to its
    /// spawn, so two such starts can't both find the port free.
    /// shortcut: one lock for every Project; one per Project if starts in
    /// different Projects ever wait on each other noticeably.
    nonconcurrent: tokio::sync::Mutex<()>,
}

impl Terminals {
    /// The absolute shell scripts run in: the first of [`SCRIPT_SHELLS`]
    /// that exists. An automation's command runs in it too. Takes nothing
    /// and returns the shell's path.
    pub(crate) fn script_shell(&self) -> &Path {
        &self.script_shell
    }

    /// None yet; [`started`] brings back the ones the daemon kept.
    ///
    /// `config` says whether the user's login shell may be asked for its `PATH`.
    pub(crate) fn new(config: &Config) -> Self {
        Self {
            registry: Mutex::default(),
            subscriptions: Mutex::default(),
            paths: login_path::LoginPaths::default(),
            login_shell: login_shell(),
            script_shell: SCRIPT_SHELLS
                .iter()
                .map(PathBuf::from)
                .find(|shell| shell.is_file())
                .unwrap_or_else(|| PathBuf::from("/bin/sh")),
            capture: config.harnesses,
            settings: Mutex::default(),
            nonconcurrent: tokio::sync::Mutex::default(),
        }
    }
}

/// The user's login shell: the passwd record's, else `SHELL`, else `sh`.
fn login_shell() -> PathBuf {
    let recorded = nix::unistd::User::from_uid(nix::unistd::getuid())
        .ok()
        .flatten()
        .map(|user| user.shell)
        .filter(|shell| shell.is_file());
    recorded
        .or_else(|| {
            std::env::var_os("SHELL")
                .map(PathBuf::from)
                .filter(|shell| shell.is_file())
        })
        .unwrap_or_else(|| PathBuf::from("/bin/sh"))
}

/// A start's place among what runs, given back as its process ends.
#[derive(Debug)]
pub(crate) struct Permit {
    /// A heavy script's slot of the compute queue, freed when dropped.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "held for its drop, which frees the slot")
    )]
    slot: Option<crate::compute_queue::SlotHeld>,
}

/// The compute queue's seam (ADR 0114): every start of `program` as a `kind`
/// terminal is admitted here, and holds its [`Permit`] until its process ends.
/// The user's own work never waits: a heavy setup or run script, as `shared`'s
/// compute queue settings judge it, goes at once and holds one of the queue's
/// slots, so the agents' queued jobs wait for it (phase 11).
fn admit(shared: &Arc<Shared>, kind: &TerminalKind, program: &Program) -> Permit {
    let settings = shared.state.user_config().policy.compute_queue;
    let heavy = match program {
        Program::Script { command, .. } if kind.is_script() => {
            ensemblr_policy::shell::heavy(command, &settings).is_some()
        }
        _ => false,
    };
    Permit {
        slot: heavy.then(|| crate::compute_queue::hold_slot(shared)),
    }
}

/// The answer to a terminal request but `subscribe`, which the connection's
/// subscription lane sends to [`subscribe`].
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: TerminalRequest,
) -> Result<Response, Failure> {
    let answer = match request {
        TerminalRequest::Start {
            workspace,
            start,
            worktree,
        } => TerminalResponse::Started {
            info: start_as(shared, workspace, worktree, start, true, None).await?,
        },
        TerminalRequest::Stop { terminal, close } => {
            registry::stop(shared, terminal, close)?;
            return Ok(Response::Done);
        }
        TerminalRequest::List { workspace } => TerminalResponse::List {
            terminals: registry::infos(shared, workspace),
        },
        TerminalRequest::Subscribe { .. } => return Err(Failure::Unsupported),
        TerminalRequest::Op { terminal, op } => return ops::run(shared, terminal, op),
        TerminalRequest::Read {
            terminal,
            ansi,
            lines,
        } => TerminalResponse::Text {
            text: registry::get(shared, terminal)?
                .1
                .text(ansi, usize::try_from(lines).unwrap_or(usize::MAX)),
        },
    };
    Ok(Response::Terminal(answer))
}

/// Runs once the daemon's state is open: brings back each kept Shell of a
/// live Workspace, its saved scrollback above a dim
/// rule and a fresh process below, under its old id.
pub(crate) fn started(shared: &Arc<Shared>) {
    *lock(&shared.terminals.settings) = shared.state.user_config().terminal;
    registry::publish_all(shared);
    let owned = Arc::clone(shared);
    let task = tokio::spawn(async move { persist::restore(&owned).await });
    shared.state.keep_task(task.abort_handle());
}

/// Whether `entry` is a script still under way, or a terminal with a foreground
/// job or a line that waits for its shell.
fn holds_work(entry: &registry::Entry) -> bool {
    !entry.terminal.settled() && (entry.kind.is_script() || entry.terminal.has_restart_work())
}

/// Counts scripts and Dock jobs on this Machine, including lines waiting for the shell.
pub(crate) fn interrupted_by_restart(shared: &Shared) -> usize {
    lock(&shared.terminals.registry)
        .values()
        .filter(|entry| holds_work(entry))
        .count()
}

/// Whether a terminal of `workspace` in `shared` runs a script or a job, or has
/// a line that waits for its shell.
pub(crate) fn has_work(shared: &Shared, workspace: WorkspaceId) -> bool {
    lock(&shared.terminals.registry)
        .values()
        .any(|entry| entry.workspace == workspace && holds_work(entry))
}

/// Runs as the daemon stops: saves the scrollback of every Shell first, then hangs up every terminal and waits up to
/// `ensemblr_terminal::STOP_GRACE`, and the `SIGKILL` after it.
pub(crate) fn stopping(shared: &Shared) {
    let closing = registry::drain(shared, None);
    for entry in closing.iter().filter(|entry| entry.kind.is_kept()) {
        if let Some(worktree) = worktree(shared, entry.workspace) {
            persist::save(&worktree, &entry.terminal);
        }
    }
    for entry in &closing {
        entry.terminal.stop(StopHow::Hangup);
    }
    let deadline = Instant::now() + STOP_GRACE + KILL_WAIT;
    for entry in &closing {
        let _settled = entry
            .terminal
            .wait_settled(deadline.saturating_duration_since(Instant::now()));
    }
}

/// Before `workspace` is archived or deleted: saves its Shells' scrollback into its `.context/`, stops every one of
/// its terminals and waits for them, and forgets them.
pub(crate) async fn close_workspace(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let closing = registry::drain(shared, Some(workspace));
    if let Some(worktree) = worktree(shared, workspace) {
        for entry in closing.iter().filter(|entry| entry.kind.is_kept()) {
            persist::save(&worktree, &entry.terminal);
        }
        shared.terminals.paths.forget(&worktree);
    }
    for entry in &closing {
        entry.terminal.stop(stop_how(&entry.kind));
    }
    settle(closing.into_iter().map(|entry| entry.terminal).collect()).await;
    persist::forget_workspace(shared, workspace);
    registry::publish(shared, workspace);
}

/// `config.json` changed: each terminal takes the new scrollback, and each
/// dock the new font.
pub(crate) fn config_changed(shared: &Shared) {
    let next = shared.state.user_config().terminal;
    let before = std::mem::replace(&mut *lock(&shared.terminals.settings), next.clone());
    if before.scrollback_mb != next.scrollback_mb {
        for terminal in registry::all(shared) {
            terminal.set_scrollback(next.scrollback_bytes());
        }
    }
    if before.font != next.font {
        registry::publish_all(shared);
    }
}

/// Starts asking `workspace`'s login shell for its `PATH`, so its first
/// terminal doesn't wait: as the Workspace opens, alongside setup.
pub(crate) fn prefetch(shared: &Arc<Shared>, workspace: WorkspaceId) {
    if let Ok(worktree) = crate::workspaces::live_worktree(shared, workspace) {
        let owned = Arc::clone(shared);
        shared
            .tasks
            .clone()
            .spawn(async move { drop(login_path::get(&owned, &worktree).await) });
    }
}

/// The exit status of `terminal`'s process once it has ended, or `None`
/// if it isn't one the daemon knows or it was stopped by a signal.
pub(crate) async fn exit_code(shared: &Shared, terminal: TerminalId) -> Option<i32> {
    let mut exited = registry::get(shared, terminal).ok()?.1.exited();
    let state = *exited
        .wait_for(|state| *state != TerminalState::Running)
        .await
        .ok()?;
    match state {
        TerminalState::Exited { code, .. } => code,
        TerminalState::Running | TerminalState::Failed { .. } => None,
    }
}

/// How a Workspace's going stops one of its terminals: a hang-up for a
/// Shell, as closing one does; `SIGTERM` for a script.
const fn stop_how(kind: &TerminalKind) -> StopHow {
    if kind.is_kept() {
        StopHow::Hangup
    } else {
        StopHow::Term
    }
}

/// Waits, off the runtime's workers, up to [`STOP_GRACE`] and the kill
/// after it for `terminals` to settle: their processes ended and nothing
/// they left holding their PTYs.
async fn settle(terminals: Vec<Terminal>) {
    let waited = tokio::task::spawn_blocking(move || {
        let deadline = Instant::now() + STOP_GRACE + KILL_WAIT;
        for terminal in &terminals {
            let _settled =
                terminal.wait_settled(deadline.saturating_duration_since(Instant::now()));
        }
    })
    .await;
    if let Err(error) = waited {
        tracing::warn!(%error, "lost the wait for terminals to stop");
    }
}

/// `workspace`'s worktree, if it is one the daemon knows.
fn worktree(shared: &Shared, workspace: WorkspaceId) -> Option<PathBuf> {
    shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.place.path.clone())
}
