//! The terminal ops (Builder A): the setup and run scripts and shells
//! through phase 9's terminal service, the compute queue's ops on phase 11's queue (and the heavy gate on `write_terminal`),
//! and `redactText`. The guardrails' counts of what a tree holds are here.
//!
//! Every start goes through `crate::terminals`, so the queue's admission,
//! the environment and the terminal origin apply as they do to the user's.
//! A `terminalId` names a terminal of the caller's own Workspace; another
//! Workspace's is `denied-scope`. The Concierge names the Workspace with
//! `workspaceId`, reaches only its linked Projects' terminals, and starts
//! only setup and run scripts. What a model reads is English and ends
//! with what to do instead; it names tools as the caller spells them.

mod queue;
mod redact;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_control::args::terminal::{
    Args, ListTerminals, ReadTerminalOutput, ScriptKind, StartKind, StartTerminal, StopTerminal,
    WriteTerminal,
};
use ensemblr_control::fit::{self, MAX_AGENT_PAYLOAD_CHARS};
use ensemblr_control::policy;
use ensemblr_control::{Code, Envelope, Origin, OriginKind, Reply, Tree};
use ensemblr_core::queue::QueueSettings;
use ensemblr_core::terminal::{Input, TerminalId, TerminalKind, TerminalState};
use ensemblr_core::{Lifecycle, WorkspaceId, WorktreeId};
use ensemblr_policy::{Refusal, Role, Spelling, shell};
use ensemblr_protocol::{
    Failure, Response, StartTerminal as Start, TerminalFailure, TerminalInfo, TerminalOp,
    TerminalRequest, TerminalResponse,
};
use futures_util::FutureExt as _;
use serde_json::{Value, json};

use crate::control::dispatch::look;
use crate::control::dispatch::scope::target;
use crate::control::server;
use crate::integrations::secrets::redact_text as redact;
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
        Args::StartTerminal(args) => start_terminal(shared, origin, args).await,
        Args::ListRunScripts(args) => {
            list_run_scripts(shared, origin, args.workspace_id.as_deref())
        }
        Args::StopTerminal(args) => stop_terminal(shared, origin, &args).await,
        Args::WriteTerminal(args) => write_terminal(shared, origin, args).await,
        Args::ReadTerminalOutput(args) => read_terminal_output(shared, origin, &args).await,
        Args::ListTerminals(args) => list_terminals(shared, origin, &args).await,
        Args::RunQueued(args) => queue::run_queued(shared, origin, args).await,
        Args::WaitForJob(args) => queue::wait_for_job(shared, origin, args).await,
        Args::CancelJob(args) => queue::cancel_job(shared, origin, &args).await,
        Args::RedactText(args) => Ok(redact::redact_text(shared, origin, &args.text)),
    }
}

/// How many terminals `tree` holds open (a dock terminal while listed, a
/// script terminal while it runs), for B's terminal guardrail. Forgets the
/// ones that are gone.
///
/// `shared` holds the terminals and which tree started each.
pub(crate) fn open_terminals(shared: &Shared, tree: &Tree) -> usize {
    let Some(daemon) = server::daemon(shared) else {
        return 0;
    };
    let started: Vec<(TerminalId, WorkspaceId)> = lock(&shared.control.server.started)
        .iter()
        .filter(|(_, (_, held, _))| held == tree)
        .map(|(id, (workspace, _, _))| (*id, *workspace))
        .collect();
    let mut docks: HashMap<WorkspaceId, Vec<TerminalInfo>> = HashMap::new();
    let mut open = 0;
    let mut gone = Vec::new();
    for (id, workspace) in started {
        let dock = docks.entry(workspace).or_insert_with(|| {
            listed(&daemon, workspace)
                .now_or_never()
                .unwrap_or_default()
        });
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

/// Starts the setup script, a run script or a shell for `origin` using `args`.
/// Shells open in the caller's worktree. Only the Root receives a control token;
/// every kind carries `origin`'s agent mark, which keeps it off the daemon's
/// sockets (ADR 0237).
async fn start_terminal(shared: &Arc<Shared>, origin: &Origin, args: StartTerminal) -> Reply {
    if args.kind == StartKind::Spawn && matches!(origin.kind, OriginKind::Concierge { .. }) {
        return Err(Envelope::new(
            Code::DeniedPermission,
            "Only a Workspace's setup and run scripts are the Concierge's to start; a shell is \
             its agents'. Start a conversation in that Workspace and ask it to run what you need.",
        ));
    }
    let workspace = acting(shared, origin, args.workspace_id.as_deref())?;
    let restart = args.restart.unwrap_or(false);
    let worktree = super::worktree::callers_worktree(shared, origin);
    let start = match args.kind {
        StartKind::Spawn => Start::Shell,
        StartKind::Run => Start::Run {
            script: args.script_name,
            restart,
        },
        StartKind::Setup => {
            if restart {
                if shared.updates.admit().is_none() {
                    return Err(refused(&Failure::UpdateInProgress, origin.spelling));
                }
                stop_running_setup_as(shared, workspace, worktree, origin.spelling).await?;
            }
            Start::Setup
        }
    };
    let tokenless = origin.role() != Role::Root;
    let mark = Some(crate::agent_mark::for_origin(shared, origin));
    let info = match terminals::start_as(shared, workspace, worktree, start, !tokenless, mark).await
    {
        Ok(info) => info,
        Err(Failure::Terminal(TerminalFailure::UnknownRunScript { name })) => {
            return Err(unknown_script(shared, workspace, &name));
        }
        Err(failure) => return Err(refused(&failure, origin.spelling)),
    };
    started(shared, origin, workspace, info.id, tokenless);
    Ok(json!({"terminalId": info.id}))
}

/// Stops the setup script that runs in `worktree` of `workspace`, through
/// `shared`'s terminals, if one does, and waits for it. A sibling worktree's
/// Setup is left alone. A refusal names tools as `spelling` has them.
async fn stop_running_setup_as(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    spelling: Spelling,
) -> Result<(), Envelope> {
    let running = listed(shared, workspace).await.into_iter().find(|info| {
        info.kind == TerminalKind::Setup
            && info.state == TerminalState::Running
            && info.worktree == worktree
    });
    let Some(running) = running else {
        return Ok(());
    };
    let stop = TerminalRequest::Stop {
        terminal: running.id,
        close: false,
    };
    terminals::handle(shared, stop)
        .await
        .map_err(|failure| refused(&failure, spelling))?;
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

/// Notes that `origin`'s tree started `terminal`, for the guardrail, and
/// whether it holds no control token.
fn started(
    shared: &Shared,
    origin: &Origin,
    workspace: WorkspaceId,
    terminal: TerminalId,
    tokenless: bool,
) {
    lock(&shared.control.server.started).insert(terminal, (workspace, origin.tree(), tokenless));
}

/// A Manager or Leaf types only into a tokenless shell its own tree
/// started. Any other Dock shell may hold a Root's control token in its
/// environment, so typing there would act as a Root (ADR 0121, 0177).
fn may_type(shared: &Shared, origin: &Origin, terminal: TerminalId) -> Result<(), Envelope> {
    if origin.role() == Role::Root {
        return Ok(());
    }
    let tree = origin.tree();
    // And only in its own worktree: a sibling in another child is no peer.
    let here = terminals::worktree_of(shared, terminal)
        == super::worktree::callers_worktree(shared, origin);
    let own = here
        && lock(&shared.control.server.started)
            .get(&terminal)
            .is_some_and(|(_, held, tokenless)| *tokenless && *held == tree);
    if own {
        return Ok(());
    }
    Err(Envelope::new(
        Code::DeniedScope,
        format!(
            "You can type only into a shell you or your own sub-agents started. Start one with \
             {}, or read this one with {}.",
            origin.spelling.tool("start_terminal"),
            origin.spelling.tool("read_terminal_output")
        ),
    ))
}

/// `list_run_scripts`: the caller's Workspace's run scripts, or the named
/// one's.
fn list_run_scripts(shared: &Shared, origin: &Origin, named: Option<&str>) -> Reply {
    let workspace = acting(shared, origin, named)?;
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
    let named = args.workspace_id.as_deref();
    let (_, info) = find(
        shared,
        origin,
        args.terminal_id.as_deref(),
        args.kind,
        named,
    )
    .await?;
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

/// `write_terminal`: types `input`, a `\n` submitting the line. When
/// [`line_refusal`] refuses a line typed at a shell, nothing is typed.
async fn write_terminal(shared: &Arc<Shared>, origin: &Origin, args: WriteTerminal) -> Reply {
    let (_, info) = find(shared, origin, Some(&args.terminal_id), None, None).await?;
    may_type(shared, origin, info.id)?;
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
        let afk = look::afk(shared, origin);
        let queue = shared.state.user_config().policy.compute_queue;
        let refusal = lines
            .iter()
            .find_map(|line| line_refusal(line, afk, &queue, origin.spelling));
        if let Some(refusal) = refusal {
            return Err(refusal);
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

/// The refusal of `line`, typed at a shell, if it may not run there: one
/// that starts a Harness CLI (ADR 0235), since an agent starts other agents
/// as Sessions; one that runs the `ensemblr` CLI (ADR 0237), since a Root may
/// type into a shell the user opened, which carries no agent mark; one on
/// AFK's list while `afk` is on for the caller (ADR 0197); and one that is
/// heavy by the `queue` settings, which goes through `run_queued`. It names
/// tools in `spelling`.
fn line_refusal(
    line: &str,
    afk: bool,
    queue: &QueueSettings,
    spelling: Spelling,
) -> Option<Envelope> {
    if let Some(launch) = shell::harness_launch(line) {
        let refusal = Refusal::harness_launch(spelling, &launch);
        return Some(Envelope::new(
            Code::DeniedScope,
            format!("{} Nothing was typed.", refusal.message),
        ));
    }
    if shell::runs_ensemblr(line) {
        return Some(Envelope::new(
            Code::DeniedScope,
            "That line runs the `ensemblr` CLI, which talks to Ensemblr's daemon socket. Agents \
             reach Ensemblr through its control tools, not its socket. Nothing was typed.",
        ));
    }
    if afk && let Some(refusal) = Refusal::afk_history(line) {
        return Some(Envelope::new(
            Code::DeniedPermission,
            format!("{} Nothing was typed.", refusal.message),
        ));
    }
    shell::heavy(line, queue).map(|heavy| heavy_refusal(line, &heavy.label, spelling))
}

/// `input` as a keyboard types it: a newline submits with a return.
fn submitted(input: &str) -> String {
    input.replace("\r\n", "\r").replace('\n', "\r")
}

/// What `typed` and `text` submit: each whole line as the shell reads it
/// ([`kept`]), and what stays unsubmitted after the last return. A return
/// after a backslash continues its line, as it does in the shell.
fn lines(typed: &str, text: &str) -> (Vec<String>, String) {
    let joined = format!("{typed}{text}");
    let (whole, last) = joined.rsplit_once('\r').unwrap_or(("", joined.as_str()));
    let mut lines = Vec::new();
    let mut line = String::new();
    for part in whole.split('\r') {
        line.push_str(part);
        let backslashes = line.len() - line.trim_end_matches('\\').len();
        if backslashes % 2 == 1 {
            line.pop();
            continue;
        }
        let submitted = kept(&line).to_owned();
        line.clear();
        if !submitted.trim().is_empty() {
            lines.push(submitted);
        }
    }
    line.push_str(last);
    (lines, kept(&line).to_owned())
}

/// What a shell keeps of `line` as typed: what follows the last Ctrl+C or
/// Ctrl+U, which drop the line so far, without the control characters
/// before its first word (a Ctrl+D that left a program, say).
fn kept(line: &str) -> &str {
    line.rsplit(['\u{3}', '\u{15}'])
        .next()
        .unwrap_or_default()
        .trim_start_matches(char::is_control)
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
    let (workspace, info) =
        find(shared, origin, args.terminal_id.as_deref(), args.kind, None).await?;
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
    let mut answer = json!({
        "terminalId": info.id,
        "output": fitted.text,
        "truncated": fitted.omitted > 0,
    });
    with_command(&mut answer, &info);
    Ok(answer)
}

/// Adds `command` to `entry` while `info`'s Shell runs a program in its
/// foreground, as the terminal last saw it: how an agent watching what the
/// user's `!` typed knows a program still runs (ADR 0188). Its absence
/// proves nothing alone: a builtin, or a line not started yet, shows none.
fn with_command(entry: &mut Value, info: &TerminalInfo) {
    if let (Some(command), Some(fields)) = (&info.command, entry.as_object_mut()) {
        fields.insert("command".to_owned(), command.as_str().into());
    }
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
            with_command(&mut entry, info);
            entry
        })
        .collect();
    Ok(json!({"terminals": terminals}))
}

/// `workspace`'s terminals, as `shared`'s terminal service lists them, which
/// it does at once; empty when it can't.
async fn listed(shared: &Arc<Shared>, workspace: WorkspaceId) -> Vec<TerminalInfo> {
    match terminals::handle(shared, TerminalRequest::List { workspace }).await {
        Ok(Response::Terminal(TerminalResponse::List { terminals })) => terminals,
        _ => Vec::new(),
    }
}

/// The terminal a call by `origin` names, by its `id` or as the setup or run
/// script (`kind`) of its Workspace (or the one `named` names), and its
/// Workspace, as `shared`'s terminals list them. A setup is the one of the
/// caller's own worktree, since each has its own. Another Workspace's
/// terminal is `denied-scope`; the Concierge may name any of its linked
/// Projects'.
async fn find(
    shared: &Arc<Shared>,
    origin: &Origin,
    id: Option<&str>,
    kind: Option<ScriptKind>,
    named: Option<&str>,
) -> Result<(WorkspaceId, TerminalInfo), Envelope> {
    if let Some(kind) = kind {
        let workspace = acting(shared, origin, named)?;
        let worktree = super::worktree::callers_worktree(shared, origin);
        let wanted = |info: &TerminalInfo| match kind {
            ScriptKind::Setup => info.kind == TerminalKind::Setup && info.worktree == worktree,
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
            let project = look::project(&shared.state.records(), workspace);
            project.map_or(Ok(()), |project| policy::linked(origin, &project))?;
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

/// The Workspace a call acts in: the live one `named` names, else the
/// caller's own. The dispatcher refused a Workspace agent's write naming
/// another, and the Concierge's naming one outside its linked Projects.
fn acting(shared: &Shared, origin: &Origin, named: Option<&str>) -> Result<WorkspaceId, Envelope> {
    match named {
        Some(_) => target(shared, origin, named),
        None => own_workspace(origin),
    }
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
        Failure::UpdateInProgress => (
            Code::Conflict,
            "Ensemblr is installing an update, so nothing new starts. Retry once it has restarted."
                .to_owned(),
        ),
        Failure::WorktreeNotFound => (
            Code::NotFound,
            "Your worktree is gone (merged or discarded), so nothing can run there.".to_owned(),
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
                "Terminal {holder} already runs one, and the user and every agent of the \
                 Workspace share it. If it's the one you need, use it: {} reads it. If not, \
                 leave it running and use a shell. Pass `restart: true`, or stop it with \
                 {stop}, only when your change needs it started afresh.",
                spelling.tool("read_terminal_output")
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
    }
}
