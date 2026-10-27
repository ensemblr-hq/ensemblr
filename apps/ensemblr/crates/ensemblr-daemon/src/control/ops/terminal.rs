//! The terminal ops (Builder A): Terminal agents, the setup and run
//! scripts and shells through phase 9's terminal service, the compute
//! queue's ops on phase 11's queue (and the heavy gate on `write_terminal`),
//! and `redactText`. The guardrails' counts of what a tree holds are here.
//!
//! Every start goes through `crate::terminals`, so the queue's admission,
//! the environment and the terminal origin apply as they do to the user's.
//! A `terminalId` names a terminal of the caller's own Workspace; another
//! Workspace's is `denied-scope`. What a model reads is English and ends
//! with what to do instead; it names tools as the caller spells them.

mod queue;
mod redact;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use ensemblr_control::args::terminal::{
    Args, LaunchHarness, ListTerminals, ReadTerminalOutput, ScriptKind, StartKind, StartTerminal,
    StopTerminal, WriteTerminal,
};
use ensemblr_control::fit::{self, MAX_AGENT_PAYLOAD_CHARS};
use ensemblr_control::{Code, Envelope, Origin, Reply, Tree};
use ensemblr_core::terminal::{Input, TerminalId, TerminalKind, TerminalState, TuiHarness};
use ensemblr_core::{Lifecycle, WorkspaceId};
use ensemblr_policy::Spelling;
use ensemblr_protocol::{
    Failure, Response, StartTerminal as Start, TerminalFailure, TerminalInfo, TerminalOp,
    TerminalRequest, TerminalResponse,
};
use serde_json::{Value, json};

pub(crate) use self::redact::redact;
use crate::control::server;
use crate::shared::Shared;
use crate::state::lock;
use crate::terminals;

/// How many lines `read_terminal_output` reads back, before the fit.
const READ_LINES: u32 = 2_000;

/// How long a setup restart waits for the running one to stop.
const RESTART_WAIT: Duration = Duration::from_secs(15);

/// Runs a terminal op.
pub(crate) async fn run(shared: &Arc<Shared>, origin: &Origin, args: Args) -> Reply {
    match args {
        Args::LaunchHarness(args) => launch_harness(shared, origin, &args).await,
        Args::StartTerminal(args) => start_terminal(shared, origin, args).await,
        Args::ListRunScripts(_) => list_run_scripts(shared, origin),
        Args::StopTerminal(args) => stop_terminal(shared, origin, &args).await,
        Args::WriteTerminal(args) => write_terminal(shared, origin, args).await,
        Args::ReadTerminalOutput(args) => read_terminal_output(shared, origin, &args).await,
        Args::ListTerminals(args) => list_terminals(shared, origin, &args).await,
        Args::RunQueued(args) => queue::run_queued(shared, origin, args).await,
        Args::WaitForJob(args) => queue::wait_for_job(shared, origin, args).await,
        Args::CancelJob(args) => queue::cancel_job(shared, origin, &args),
        Args::RedactText(args) => Ok(redact::redact_text(shared, origin, &args.text)),
    }
}

/// How many terminals `tree` holds open (a dock terminal while listed, a
/// script terminal while it runs), for B's terminal guardrail. Forgets the
/// ones that are gone.
pub(crate) fn open_terminals(shared: &Shared, tree: &Tree) -> usize {
    let Some(daemon) = server::daemon(shared) else {
        return 0;
    };
    let started: Vec<(TerminalId, WorkspaceId)> = lock(&shared.control.server.started)
        .iter()
        .filter(|(_, (_, held))| held == tree)
        .map(|(id, (workspace, _))| (*id, *workspace))
        .collect();
    let mut docks: HashMap<WorkspaceId, Vec<TerminalInfo>> = HashMap::new();
    let mut open = 0;
    let mut gone = Vec::new();
    for (id, workspace) in started {
        let dock = docks
            .entry(workspace)
            .or_insert_with(|| listed_now(&daemon, workspace));
        match dock.iter().find(|info| info.id == id) {
            Some(info) if info.kind.is_kept() || info.state == TerminalState::Running => open += 1,
            Some(_) => {}
            None => gone.push(id),
        }
    }
    let mut started = lock(&shared.control.server.started);
    for id in gone {
        started.remove(&id);
    }
    open
}

/// How many of `tree`'s compute-queue jobs haven't finished, for B's
/// queue guardrail.
pub(crate) fn unfinished_jobs(shared: &Shared, tree: &Tree) -> usize {
    crate::compute_queue::unfinished(shared, tree)
}

/// `workspace`'s terminals, read without waiting: the terminal service's
/// list answers at once.
fn listed_now(shared: &Arc<Shared>, workspace: WorkspaceId) -> Vec<TerminalInfo> {
    let listing = pin!(terminals::handle(
        shared,
        TerminalRequest::List { workspace }
    ));
    match poll_once(listing) {
        Some(Ok(Response::Terminal(TerminalResponse::List { terminals }))) => terminals,
        _ => Vec::new(),
    }
}

/// `future`'s output if it is ready on its first poll.
fn poll_once<F: Future>(future: std::pin::Pin<&mut F>) -> Option<F::Output> {
    match future.poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(output) => Some(output),
        Poll::Pending => None,
    }
}

/// `launch_harness`: a Terminal agent in the caller's Workspace. Its dock
/// tab is the tab it shows in, so its `chatTabId` is its terminal's id.
async fn launch_harness(shared: &Arc<Shared>, origin: &Origin, args: &LaunchHarness) -> Reply {
    let workspace = own_workspace(origin)?;
    let harness = match args.harness_id.as_str() {
        "claude" => TuiHarness::Claude,
        "codex" => TuiHarness::Codex,
        _ => TuiHarness::Vibe,
    };
    let info = terminals::start(shared, workspace, Start::Agent { harness })
        .await
        .map_err(|failure| refused(&failure, origin.spelling))?;
    started(shared, origin, workspace, info.id);
    Ok(json!({"chatTabId": info.id, "terminalId": info.id}))
}

/// `start_terminal`: the setup script, a run script or a shell.
async fn start_terminal(shared: &Arc<Shared>, origin: &Origin, args: StartTerminal) -> Reply {
    let workspace = own_workspace(origin)?;
    let restart = args.restart.unwrap_or(false);
    let start = match args.kind {
        StartKind::Spawn => Start::Shell,
        StartKind::Run => Start::Run {
            script: args.script_name,
            restart,
        },
        StartKind::Setup => {
            if restart {
                stop_running_setup(shared, workspace).await?;
            }
            Start::Setup
        }
    };
    let info = match terminals::start(shared, workspace, start).await {
        Ok(info) => info,
        Err(Failure::Terminal(TerminalFailure::UnknownRunScript { name })) => {
            return Err(unknown_script(shared, workspace, &name));
        }
        Err(failure) => return Err(refused(&failure, origin.spelling)),
    };
    started(shared, origin, workspace, info.id);
    Ok(json!({"terminalId": info.id}))
}

/// Stops the setup script that runs in `workspace`, if one does, and
/// waits for it.
async fn stop_running_setup(shared: &Arc<Shared>, workspace: WorkspaceId) -> Result<(), Envelope> {
    let running = listed(shared, workspace)
        .await
        .into_iter()
        .find(|info| info.kind == TerminalKind::Setup && info.state == TerminalState::Running);
    let Some(running) = running else {
        return Ok(());
    };
    let stop = TerminalRequest::Stop {
        terminal: running.id,
        close: false,
    };
    terminals::handle(shared, stop)
        .await
        .map_err(|failure| refused(&failure, Spelling::Bare))?;
    if tokio::time::timeout(RESTART_WAIT, terminals::exit_code(shared, running.id))
        .await
        .is_err()
    {
        return Err(Envelope::new(
            Code::Timeout,
            "The setup script didn't stop in time, so it wasn't started again. Check its \
             terminal before you retry.",
        ));
    }
    Ok(())
}

/// Notes that `origin`'s tree started `terminal`, for the guardrail.
fn started(shared: &Shared, origin: &Origin, workspace: WorkspaceId, terminal: TerminalId) {
    lock(&shared.control.server.started).insert(terminal, (workspace, origin.tree()));
}

/// `list_run_scripts`: the caller's Workspace's run scripts.
fn list_run_scripts(shared: &Shared, origin: &Origin) -> Reply {
    let workspace = own_workspace(origin)?;
    let scripts: Vec<Value> = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| {
            let scripts = &entry.settings.settings.scripts;
            let default = scripts.default_script().map(|script| script.name.clone());
            scripts
                .run
                .iter()
                .map(|script| {
                    json!({
                        "name": script.name,
                        "command": script.command,
                        "default": default.as_deref() == Some(script.name.as_str()),
                        "icon": script.icon,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({"scripts": scripts}))
}

/// `stop_terminal`: stops one, and closes its dock tab with `close`.
async fn stop_terminal(shared: &Arc<Shared>, origin: &Origin, args: &StopTerminal) -> Reply {
    let (_, info) = find(shared, origin, args.terminal_id.as_deref(), args.kind).await?;
    let close = args.close.unwrap_or(false);
    let stop = TerminalRequest::Stop {
        terminal: info.id,
        close,
    };
    terminals::handle(shared, stop)
        .await
        .map_err(|failure| refused(&failure, origin.spelling))?;
    if close {
        lock(&shared.control.server.typed).remove(&info.id);
    }
    Ok(json!({
        "terminalId": info.id,
        "stopped": info.state == TerminalState::Running,
        "closed": close,
    }))
}

/// `write_terminal`: types `input`, a `\n` submitting the line. A heavy
/// command line typed at a shell is refused, nothing typed: it goes
/// through `run_queued`. A Terminal agent's input is never classified.
async fn write_terminal(shared: &Arc<Shared>, origin: &Origin, args: WriteTerminal) -> Reply {
    let (_, info) = find(shared, origin, Some(&args.terminal_id), None).await?;
    if info.kind.is_script() {
        return Err(Envelope::new(
            Code::Conflict,
            format!(
                "A script's terminal takes no input. Start a shell with {} and type there.",
                origin.spelling.tool("start_terminal")
            ),
        ));
    }
    let text = submitted(&args.input);
    let typed = lock(&shared.control.server.typed)
        .get(&info.id)
        .cloned()
        .unwrap_or_default();
    let (lines, rest) = lines(&typed, &text);
    if matches!(info.kind, TerminalKind::Shell { .. }) {
        let settings = shared.state.user_config().policy.compute_queue;
        for line in &lines {
            if let Some(heavy) = ensemblr_policy::shell::heavy(line, &settings) {
                return Err(heavy_refusal(line, &heavy.label, origin.spelling));
            }
        }
    }
    let op = TerminalRequest::Op {
        terminal: info.id,
        op: TerminalOp::Input {
            input: Input::Text(text),
        },
    };
    terminals::handle(shared, op)
        .await
        .map_err(|failure| refused(&failure, origin.spelling))?;
    let mut typed = lock(&shared.control.server.typed);
    if rest.is_empty() {
        typed.remove(&info.id);
    } else {
        typed.insert(info.id, rest);
    }
    Ok(json!({"terminalId": info.id, "written": true}))
}

/// `input` as a keyboard types it: a newline submits with a return.
fn submitted(input: &str) -> String {
    input.replace("\r\n", "\r").replace('\n', "\r")
}

/// What `typed` and `text` submit: each whole line, and what stays
/// unsubmitted after the last return.
fn lines(typed: &str, text: &str) -> (Vec<String>, String) {
    let joined = format!("{typed}{text}");
    let mut parts: Vec<&str> = joined.split('\r').collect();
    let rest = parts.pop().unwrap_or_default().to_owned();
    let lines = parts
        .into_iter()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect();
    (lines, rest)
}

/// What a heavy line typed at a shell is told.
fn heavy_refusal(line: &str, label: &str, spelling: Spelling) -> Envelope {
    let queued = spelling.tool("run_queued");
    let command = serde_json::to_string(line.trim()).unwrap_or_default();
    Envelope::new(
        Code::DeniedScope,
        format!(
            "`{}` is a heavy command ({label}), and Ensemblr runs those through its compute \
             queue so the machine stays usable. Nothing was typed. Run it with {queued} \
             instead: {queued}({{\"command\": {command}}}).",
            line.trim()
        ),
    )
}

/// `read_terminal_output`: the terminal's text, readable unless `ansi`,
/// its end kept when it is long, live tokens taken out.
async fn read_terminal_output(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &ReadTerminalOutput,
) -> Reply {
    let (workspace, info) = find(shared, origin, args.terminal_id.as_deref(), args.kind).await?;
    let read = TerminalRequest::Read {
        terminal: info.id,
        ansi: args.ansi.unwrap_or(false),
        lines: READ_LINES,
    };
    let text = match terminals::handle(shared, read).await {
        Ok(Response::Terminal(TerminalResponse::Text { text })) => text,
        Ok(_) => String::new(),
        Err(failure) => return Err(refused(&failure, origin.spelling)),
    };
    let (text, _) = redact(shared, Some(workspace), &text);
    let fitted = fit::tail(&text, MAX_AGENT_PAYLOAD_CHARS);
    Ok(json!({
        "terminalId": info.id,
        "output": fitted.text,
        "truncated": fitted.omitted > 0,
    }))
}

/// `list_terminals`: a Workspace's terminals, the caller's own by default.
async fn list_terminals(shared: &Arc<Shared>, origin: &Origin, args: &ListTerminals) -> Reply {
    let workspace = match &args.workspace_id {
        Some(named) => known_workspace(shared, named, origin.spelling)?,
        None => own_workspace(origin)?,
    };
    let terminals: Vec<Value> = listed(shared, workspace)
        .await
        .iter()
        .map(|info| {
            let (kind, script) = match &info.kind {
                TerminalKind::Setup => ("setup", None),
                TerminalKind::Run { script } => ("run", Some(script.as_str())),
                TerminalKind::Shell { .. } => ("shell", None),
                TerminalKind::Agent { .. } => ("agent", None),
            };
            let exit = match info.state {
                TerminalState::Exited { code, .. } => code,
                TerminalState::Running | TerminalState::Failed { .. } => None,
            };
            let mut entry = json!({
                "terminalId": info.id,
                "kind": kind,
                "running": info.state == TerminalState::Running,
            });
            if let Some(fields) = entry.as_object_mut() {
                if let Some(script) = script {
                    fields.insert("scriptName".to_owned(), script.into());
                }
                if let Some(code) = exit {
                    fields.insert("exitCode".to_owned(), code.into());
                }
            }
            entry
        })
        .collect();
    Ok(json!({"terminals": terminals}))
}

/// `workspace`'s terminals.
async fn listed(shared: &Arc<Shared>, workspace: WorkspaceId) -> Vec<TerminalInfo> {
    match terminals::handle(shared, TerminalRequest::List { workspace }).await {
        Ok(Response::Terminal(TerminalResponse::List { terminals })) => terminals,
        _ => Vec::new(),
    }
}

/// The terminal a call names, by its id or as the caller's Workspace's
/// setup or run script, and its Workspace. Another Workspace's terminal is
/// `denied-scope` (the Concierge may name any).
async fn find(
    shared: &Arc<Shared>,
    origin: &Origin,
    id: Option<&str>,
    kind: Option<ScriptKind>,
) -> Result<(WorkspaceId, TerminalInfo), Envelope> {
    if let Some(kind) = kind {
        let workspace = own_workspace(origin)?;
        let wanted = |info: &TerminalInfo| match kind {
            ScriptKind::Setup => info.kind == TerminalKind::Setup,
            ScriptKind::Run => matches!(info.kind, TerminalKind::Run { .. }),
        };
        return listed(shared, workspace)
            .await
            .into_iter()
            .find(wanted)
            .map(|info| (workspace, info))
            .ok_or_else(|| {
                Envelope::new(
                    Code::NotFound,
                    format!(
                        "No such script runs in your Workspace. Start it with {}, or read {}.",
                        origin.spelling.tool("start_terminal"),
                        origin.spelling.tool("list_terminals")
                    ),
                )
            });
    }
    let listing = origin.spelling.tool("list_terminals");
    let id: TerminalId = id.unwrap_or_default().parse().map_err(|_| {
        Envelope::new(
            Code::InvalidArgs,
            format!("`terminalId` isn't a terminal's id. Read {listing} for them."),
        )
    })?;
    let workspaces = live_workspaces(shared, origin.workspace);
    for workspace in workspaces {
        if let Some(info) = listed(shared, workspace)
            .await
            .into_iter()
            .find(|info| info.id == id)
        {
            if origin.workspace.is_some_and(|own| own != workspace) {
                return Err(Envelope::new(
                    Code::DeniedScope,
                    "That terminal is another Workspace's. Use your own Workspace's terminals.",
                ));
            }
            return Ok((workspace, info));
        }
    }
    Err(Envelope::new(
        Code::NotFound,
        format!("No terminal {id}. Read {listing} for the ones there are."),
    ))
}

/// The live Workspaces, `first` first.
fn live_workspaces(shared: &Shared, first: Option<WorkspaceId>) -> Vec<WorkspaceId> {
    let records = shared.state.records();
    let others = records
        .workspaces
        .values()
        .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
        .map(|entry| entry.workspace.id)
        .filter(|id| Some(*id) != first);
    first.into_iter().chain(others).collect()
}

/// The caller's Workspace; the Concierge has none.
fn own_workspace(origin: &Origin) -> Result<WorkspaceId, Envelope> {
    origin.workspace.ok_or_else(|| {
        Envelope::new(
            Code::InvalidArgs,
            "Name the Workspace with `workspaceId`: you have none of your own.",
        )
    })
}

/// The Workspace `named` names, if the daemon knows it.
fn known_workspace(
    shared: &Shared,
    named: &str,
    spelling: Spelling,
) -> Result<WorkspaceId, Envelope> {
    named
        .parse::<WorkspaceId>()
        .ok()
        .filter(|id| shared.state.records().workspaces.contains_key(id))
        .ok_or_else(|| {
            Envelope::new(
                Code::NotFound,
                format!(
                    "No Workspace {named}. Read {} for the ones there are.",
                    spelling.tool("list_workspaces")
                ),
            )
        })
}

/// `name` isn't one of `workspace`'s run scripts: the ones it has.
fn unknown_script(shared: &Shared, workspace: WorkspaceId, name: &str) -> Envelope {
    let names: Vec<String> = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| {
            entry
                .settings
                .settings
                .scripts
                .run
                .iter()
                .map(|script| format!("`{}`", script.name))
                .collect()
        })
        .unwrap_or_default();
    Envelope::new(
        Code::NotFound,
        format!(
            "No run script `{name}`. The configured ones: {}.",
            names.join(", ")
        ),
    )
}

/// What the model is told of a terminal service's `failure`.
fn refused(failure: &Failure, spelling: Spelling) -> Envelope {
    let (code, error) = match failure {
        Failure::Terminal(failure) => terminal_refusal(failure, spelling),
        Failure::UnknownWorkspace { .. } => (
            Code::NotFound,
            format!(
                "The Workspace is gone. Read {}.",
                spelling.tool("list_workspaces")
            ),
        ),
        Failure::AlreadyArchived | Failure::NoLiveWorkspace => (
            Code::NotFound,
            "The Workspace has no live worktree: it is archived or missing.".to_owned(),
        ),
        Failure::WorkspaceBusy { .. } => (
            Code::Conflict,
            "The Workspace is being archived or deleted. Wait, then check it.".to_owned(),
        ),
        other => {
            tracing::warn!(?other, "a control terminal op failed");
            (
                Code::Internal,
                "Ensemblr couldn't do it. Check the terminal's state before you retry.".to_owned(),
            )
        }
    };
    Envelope::new(code, error)
}

fn terminal_refusal(failure: &TerminalFailure, spelling: Spelling) -> (Code, String) {
    let stop = spelling.tool("stop_terminal");
    match failure {
        TerminalFailure::UnknownTerminal { terminal } => (
            Code::NotFound,
            format!(
                "No terminal {terminal}. Read {} for the ones there are.",
                spelling.tool("list_terminals")
            ),
        ),
        TerminalFailure::Conflict { holder } => (
            Code::Conflict,
            format!(
                "Terminal {holder} already runs one. Stop it with {stop}, or pass \
                 `restart: true`."
            ),
        ),
        TerminalFailure::NoSetupScript => (
            Code::NotFound,
            "The repository's settings name no setup script.".to_owned(),
        ),
        TerminalFailure::NoRunScripts => (
            Code::NotFound,
            "The repository's settings name no run scripts.".to_owned(),
        ),
        TerminalFailure::UnknownRunScript { name } => (
            Code::NotFound,
            format!(
                "No run script `{name}`. Read {} for the ones there are.",
                spelling.tool("list_run_scripts")
            ),
        ),
        TerminalFailure::NotAvailableLocally { name } => (
            Code::NotFound,
            format!("The run script `{name}` isn't offered on this machine. Pick another."),
        ),
        TerminalFailure::ReadOnly => (
            Code::Conflict,
            "A script's terminal takes no input. Type in a shell instead.".to_owned(),
        ),
        TerminalFailure::Exited => (
            Code::Conflict,
            format!(
                "The terminal's process has ended. Start another with {}.",
                spelling.tool("start_terminal")
            ),
        ),
        TerminalFailure::Busy => (
            Code::Conflict,
            "The terminal is busy taking input. Try again in a moment.".to_owned(),
        ),
        TerminalFailure::PasteTooLarge { limit } => (
            Code::InvalidArgs,
            format!("The input is over {limit} bytes. Type it in parts."),
        ),
        TerminalFailure::SpawnFailed { .. } => (
            Code::Internal,
            "The terminal didn't start. Check the Workspace before you retry.".to_owned(),
        ),
        TerminalFailure::AgentsDisabled => (
            Code::DeniedScope,
            "Terminal agents are off in Ensemblr's settings. Ask the user to turn them on."
                .to_owned(),
        ),
        TerminalFailure::HarnessNotFound { harness } => (
            Code::NotFound,
            format!(
                "`{}` isn't installed on this machine. Pick another, or ask the user to \
                 install it.",
                harness.program()
            ),
        ),
    }
}
