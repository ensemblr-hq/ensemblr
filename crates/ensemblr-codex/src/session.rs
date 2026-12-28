//! [`CodexBackend`]: the [`Backend`] over the user's `codex app-server`.

mod activity;
#[cfg(test)]
mod fake_codex;
mod mcp;
mod pipes;

use std::collections::HashMap;
use std::collections::VecDeque;
use std::future::{Future, ready};
use std::io::{self, ErrorKind};
use std::path::Path;
use std::pin::Pin;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_base::{Model, SessionId, ThinkingLevel};
use ensemblr_harness::{
    Backend, BranchPoint, Event, Exit, Forget, GoalChange, GroupLedger, HarnessProcess,
    McpServerStatus, Outbox, PendingBackgroundOutput, PendingMcpStatus, PendingTitle,
    PermissionDecision, PermissionRequestId, Session, SessionCapabilities, SessionError,
    SessionOptions, SessionStart, SpawnSettings, StartError, Turns, apply_environment, await_reply,
    check_working_directory, factory_files, lock,
};
use serde_json::{Value, json};
use tokio::process::ChildStdout;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::codex::Codex;
use crate::gate::{self, FAILURE_POLICY_SINCE, Relay, probe};
use crate::translate::Translator;
use crate::wire::{self, Incoming};
use crate::{config, options};
use activity::Activity;
use mcp::{MAX_STATUS_PAGES, list_mcp_servers, status_pages};
use pipes::{Waiter, Waiting};

/// How long a new process gets to answer `initialize`.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(60);

/// How long Codex gets to start or resume a thread: it starts the thread's
/// MCP servers first.
const THREAD_TIMEOUT: Duration = Duration::from_secs(120);

/// How long Codex gets to answer any other request.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// The [`Backend`] over the user's `codex`: one `codex app-server` per
/// session, holding one thread.
#[derive(Debug, Clone)]
pub struct CodexBackend {
    codex: Codex,
    ledger: Option<Arc<dyn GroupLedger>>,
}

impl CodexBackend {
    /// A backend that runs `codex`.
    #[must_use]
    pub const fn new(codex: Codex) -> Self {
        Self {
            codex,
            ledger: None,
        }
    }

    /// Tells `ledger` about the process group of every `codex` it starts,
    /// until the process is reaped.
    #[must_use]
    pub fn with_ledger(mut self, ledger: Arc<dyn GroupLedger>) -> Self {
        self.ledger = Some(ledger);
        self
    }

    /// The `codex` it runs.
    #[must_use]
    pub const fn codex(&self) -> &Codex {
        &self.codex
    }

    /// What a Task's session would offer, read without starting one: the
    /// models `codex app-server` lists in `directory`, with Codex's
    /// `isDefault` and `defaultReasoningEffort` on them. The process it
    /// starts says hello, checks the sign-in and lists the models; it
    /// starts no thread. It keeps its state where Codex does by itself.
    ///
    /// # Errors
    ///
    /// The [`StartError`]s of [`Backend::start`] before the thread,
    /// [`StartError::NotLoggedIn`] included.
    pub async fn offered(&self, directory: &Path) -> Result<SessionOptions, StartError> {
        self.offered_with(&SpawnSettings::new(directory)).await
    }

    /// [`CodexBackend::offered`] in `settings.working_directory`, the
    /// process run as `settings` say: their
    /// [`environment`](SpawnSettings::environment) on top, say.
    ///
    /// # Errors
    ///
    /// As [`CodexBackend::offered`].
    pub async fn offered_with(
        &self,
        settings: &SpawnSettings,
    ) -> Result<SessionOptions, StartError> {
        let id = SessionStart::new_session().session_id();
        let mut session = spawn(&self.codex, self.ledger.clone(), settings, id).await?;
        match handshake(&mut session).await {
            Ok(()) => {}
            Err(Step::Failed(error)) => return Err(error),
            Err(Step::Exited(why)) => return Err(exited(session, why).await),
        }
        register_skills(&mut session, settings).await;
        list_skills(&mut session, settings).await;
        let options = std::mem::take(&mut session.options);
        if let Err(error) = session.stop().await {
            tracing::debug!(%error, "the probe's codex didn't stop cleanly");
        }
        Ok(options)
    }

    /// The MCP servers `codex app-server` would load in `directory`, read
    /// without starting a thread, the apps of the user's Codex account
    /// among them as [`options::mcp_status`] reports them (ADR 0096). It
    /// sends no message, so it costs no API usage, and Codex's history
    /// gains nothing.
    ///
    /// # Errors
    ///
    /// The [`StartError`]s of [`Backend::start`] before the thread,
    /// [`StartError::NotLoggedIn`] included, and
    /// [`StartError::Handshake`] when Codex doesn't list its servers.
    pub async fn mcp_servers(&self, directory: &Path) -> Result<Vec<McpServerStatus>, StartError> {
        let settings = SpawnSettings::new(directory);
        let id = SessionStart::new_session().session_id();
        let mut session = spawn(&self.codex, self.ledger.clone(), &settings, id).await?;
        match handshake(&mut session).await {
            Ok(()) => {}
            // Dropping the session kills the process.
            Err(Step::Failed(error)) => return Err(error),
            Err(Step::Exited(why)) => return Err(exited(session, why).await),
        }
        let listed = list_mcp_servers(&mut session).await;
        if let Err(error) = session.stop().await {
            tracing::debug!(%error, "the probe's codex didn't stop cleanly");
        }
        listed.map_err(StartError::Handshake)
    }
}

/// Sends the JSON request `message` under `id` through `send` and returns the
/// wait for its answer, up to `timeout`, which keeps the RPC error code.
///
/// # Errors
///
/// [`SessionError::Exited`] when the process takes no more requests.
fn rpc(
    waiting: &Arc<Mutex<Waiting>>,
    id: u64,
    message: &Value,
    timeout: Duration,
    send: &dyn Fn(&Value) -> Result<(), SessionError>,
) -> Result<impl Future<Output = Result<Value, CallError>> + Send + use<>, SessionError> {
    let (sender, answer) = oneshot::channel();
    let goal_thread = message
        .get("method")
        .and_then(Value::as_str)
        .filter(|method| *method == activity::GOAL_GET)
        .and_then(|_| message.pointer("/params/threadId")?.as_str())
        .map(str::to_owned);
    lock(waiting).as_mut().ok_or(SessionError::Exited)?.insert(
        id,
        Waiter {
            answer: sender,
            goal_thread,
        },
    );
    let forget = Forget::new(Arc::clone(waiting), id);
    send(message)?;
    Ok(async move {
        let _forget = forget;
        await_reply(answer, timeout)
            .await
            .map_err(CallError::Session)?
            .map_err(CallError::Rpc)
    })
}

impl Backend for CodexBackend {
    type Session = CodexSession;

    /// Spawns `codex app-server`, checks the sign-in, and starts or resumes
    /// the thread.
    ///
    /// Codex picks a new thread's id itself, so for
    /// [`SessionStart::New`] the session's
    /// [`session_id`](Session::session_id) is Codex's, not the one asked
    /// for. A thread to resume that Codex doesn't have fails as
    /// [`StartError::Exited`], as a `claude --resume` of a missing session
    /// does, and [`thread_not_found`] tells it apart; any other refusal is
    /// a [`StartError::Handshake`] with Codex's message.
    fn start(
        &self,
        settings: &SpawnSettings,
        start: SessionStart,
    ) -> impl Future<Output = Result<CodexSession, StartError>> + Send {
        let opening = Opening::Thread(start);
        start_session(&self.codex, self.ledger.clone(), settings, opening)
    }

    /// Spawns `codex app-server` and forks `from` through the turn `at`
    /// (`thread/fork`'s `lastTurnId`) into a new thread. Codex names it, as
    /// it names a new thread: the session's
    /// [`session_id`](Session::session_id) is Codex's, not `new`. A thread
    /// `from` Codex doesn't have fails as a resume of one does, which
    /// [`thread_not_found`] tells apart.
    fn branch(
        &self,
        settings: &SpawnSettings,
        from: SessionId,
        at: BranchPoint,
        new: SessionId,
    ) -> impl Future<Output = Result<CodexSession, StartError>> + Send {
        let opening = Opening::Fork {
            from,
            at: at.0,
            new,
        };
        start_session(&self.codex, self.ledger.clone(), settings, opening)
    }
}

/// The thread a new process holds.
enum Opening {
    /// A new thread, or one to resume.
    Thread(SessionStart),
    /// A fork of `from` through its turn `at`.
    Fork {
        from: SessionId,
        at: String,
        /// The id the session holds until Codex names the fork.
        new: SessionId,
    },
}

impl Opening {
    /// The id the session holds until Codex names its thread.
    const fn session_id(&self) -> SessionId {
        match self {
            Self::Thread(start) => start.session_id(),
            Self::Fork { new, .. } => *new,
        }
    }

    /// Whether it opens a thread Codex already has, which it may not find.
    const fn reopens(&self) -> bool {
        !matches!(self, Self::Thread(SessionStart::New(_)))
    }

    const fn method(&self) -> &'static str {
        match self {
            Self::Thread(SessionStart::New(_)) => "thread/start",
            Self::Thread(SessionStart::Resume(_)) => "thread/resume",
            Self::Fork { .. } => "thread/fork",
        }
    }

    /// Builds the requested thread opening from its settings, servers,
    /// effective Codex configuration and optional gate hook.
    fn params(
        &self,
        settings: &SpawnSettings,
        mcp_servers: serde_json::Map<String, Value>,
        effective: &Value,
        hooks: Option<&Value>,
    ) -> Value {
        match self {
            Self::Thread(start) => {
                config::thread_params(settings, *start, mcp_servers, effective, hooks)
            }
            Self::Fork { from, at, .. } => {
                config::fork_params(settings, *from, at, mcp_servers, effective, hooks)
            }
        }
    }
}

/// Starts `codex`'s app-server with `settings`, puts it on `ledger` and opens
/// the thread `opening` names. Returns the session; on a failure it is dropped,
/// which kills the process.
async fn start_session(
    codex: &Codex,
    ledger: Option<Arc<dyn GroupLedger>>,
    settings: &SpawnSettings,
    opening: Opening,
) -> Result<CodexSession, StartError> {
    let directory = &settings.working_directory;
    check_working_directory(directory).await?;
    let mcp_servers =
        ensemblr_harness::mcp_servers(&settings.mcp_configs, "Codex", config::codex_server).await;
    let mut session = spawn(codex, ledger, settings, opening.session_id()).await?;
    let started = match handshake(&mut session).await {
        Ok(()) => open_thread(&mut session, settings, &opening, mcp_servers).await,
        Err(step) => Err(step),
    };
    let started = match started {
        Ok(()) => check_gate(&mut session).await,
        Err(step) => Err(step),
    };
    let started = match started {
        Ok(()) => probe_gate(&mut session, codex, settings).await,
        Err(step) => Err(step),
    };
    match started {
        Ok(()) => {
            session.open_activity(opening.reopens()).await;
            Ok(session)
        }
        Err(Step::Failed(error)) => Err(error),
        Err(Step::Exited(why)) => Err(exited(session, why).await),
    }
}

/// How a step of starting a session failed.
enum Step {
    /// With this error.
    Failed(StartError),
    /// The process exited, or should: Codex refused the thread for the
    /// reason given, if it gave one.
    Exited(Option<String>),
}

impl From<SessionError> for Step {
    fn from(error: SessionError) -> Self {
        match error {
            SessionError::Exited => Self::Exited(None),
            error => Self::Failed(StartError::Handshake(error)),
        }
    }
}

/// Starts `codex`'s app-server for a session under `id` with `settings`, in a
/// process group of its own, so stopping a session also stops the commands and
/// MCP servers Codex started, as for `claude`. The caller's environment stands
/// over everything else (phase 6, D1). A gate is opened before the process, so
/// one that can't open fails the start. Returns the attached session, with no
/// thread yet.
///
/// # Errors
///
/// Why the gate or the process couldn't be set up.
async fn spawn(
    codex: &Codex,
    ledger: Option<Arc<dyn GroupLedger>>,
    settings: &SpawnSettings,
    id: SessionId,
) -> Result<CodexSession, StartError> {
    let spawn_error = |source| StartError::Spawn {
        program: codex.program().to_owned(),
        source,
    };
    let mut command = codex.command_through(settings.wrapper.as_ref());
    command.arg("app-server");
    if let Some(directory) = &settings.state_directory {
        command.args(state_arguments(directory).map_err(spawn_error)?);
    }
    command
        .current_dir(&settings.working_directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);
    apply_environment(&mut command, &settings.environment);
    let gate = if settings.gate_tool_calls {
        let blocks = settings.gate_fails_closed && blocks_on_failure(codex).await?;
        let parent = settings.state_directory.as_deref();
        Some(Relay::open(parent, blocks).map_err(spawn_error)?)
    } else {
        None
    };
    let child = command.spawn().map_err(spawn_error)?;
    let (process, stdout, _) = HarnessProcess::attach(child, "codex", ledger)
        .await
        .ok_or_else(|| spawn_error(io::Error::other("codex's pipes weren't set up")))?;
    let translator = Translator::new(settings.effort, config::sandbox_policy(settings));
    let mut session = CodexSession::attach(process, stdout, id, translator);
    session.gate = gate;
    Ok(session)
}

/// Whether `codex` takes `onFailure: block` for the hook of a session that
/// has to fail closed.
///
/// # Errors
///
/// A startup error when Codex doesn't say its version: assuming an older one
/// would run a call whose hook fails.
async fn blocks_on_failure(codex: &Codex) -> Result<bool, StartError> {
    match codex.version().await {
        Ok(version) => Ok(version >= FAILURE_POLICY_SINCE),
        Err(error) => Err(StartError::Handshake(SessionError::Refused(format!(
            "Codex didn't say its version, which a session that checks every command needs: \
             {error}"
        )))),
    }
}

/// The flags that keep Codex's databases and logs in `directory`, the
/// Task's own, rather than in `CODEX_HOME` (ADR 0087). Each value is a TOML
/// string, which a JSON string of a path is.
fn state_arguments(directory: &Path) -> io::Result<[String; 4]> {
    let directory = directory.to_str().ok_or_else(|| {
        io::Error::new(
            ErrorKind::InvalidInput,
            "Codex's state directory isn't UTF-8",
        )
    })?;
    let toml = |path: &str| Value::from(path).to_string();
    Ok([
        "-c".to_owned(),
        format!("sqlite_home={}", toml(directory)),
        "-c".to_owned(),
        format!("log_dir={}", toml(&format!("{directory}/log"))),
    ])
}

/// Says hello, checks the sign-in and reads the models.
async fn handshake(session: &mut CodexSession) -> Result<(), Step> {
    let client = json!({
        "clientInfo": {"name": "concierge", "title": "Concierge", "version": env!("CARGO_PKG_VERSION")},
        "capabilities": {"experimentalApi": true},
    });
    session
        .call("initialize", client, HANDSHAKE_TIMEOUT)
        .await?;
    session.send_value(&wire::notification("initialized"))?;
    let account = session.request(
        "account/read",
        json!({"refreshToken": false}),
        REQUEST_TIMEOUT,
    )?;
    let models = session.request(
        "model/list",
        json!({"includeHidden": false}),
        REQUEST_TIMEOUT,
    )?;
    let (account, models) = tokio::join!(account, models);
    match account {
        Ok(answer) if answer.get("account").is_some_and(Value::is_null) => {
            return Err(Step::Failed(StartError::NotLoggedIn));
        }
        Ok(_) => {}
        // A bad sign-in still reaches the user as the turn's error.
        Err(error) => tracing::warn!(%error, "couldn't check the Codex sign-in; going ahead"),
    }
    match models {
        Ok(answer) => {
            let (options, default) = options::models(&answer);
            session.options = options;
            session.default_model = default;
        }
        Err(error) => tracing::warn!(%error, "couldn't list Codex's models"),
    }
    Ok(())
}

/// Registers every plugin in `settings` before listing skills on `session`.
/// Logs a registration refusal while preserving the user's ordinary skills.
async fn register_skills(session: &mut CodexSession, settings: &SpawnSettings) {
    if !settings.skills.is_empty() {
        let roots = json!({"extraRoots": settings.skill_roots()});
        if let Err(error) = session
            .call("skills/extraRoots/set", roots, REQUEST_TIMEOUT)
            .await
        {
            tracing::warn!(%error, "Codex didn't take the additional skills roots; going ahead without them");
        }
    }
}

/// Lists the skills Codex offers in the working directory of `settings` as
/// the session's slash commands, for the translator to load the one a
/// message names. A Codex that can't list them still runs, with none.
///
/// A first answer that times out is asked for once more: a loaded machine
/// can take longer than [`REQUEST_TIMEOUT`], and without the list every
/// Factory command of the session is refused.
async fn list_skills(session: &mut CodexSession, settings: &SpawnSettings) {
    let params = json!({"cwds": [settings.working_directory.to_string_lossy()]});
    let mut listed = session
        .call("skills/list", params.clone(), REQUEST_TIMEOUT)
        .await;
    if matches!(listed, Err(SessionError::Timeout(_))) {
        listed = session.call("skills/list", params, REQUEST_TIMEOUT).await;
    }
    match listed {
        Ok(answer) => {
            let skills = options::skills(&answer, &factory_files(&settings.skills));
            session.options.commands = skills.iter().map(options::Skill::command).collect();
            session.translator.set_skills(skills);
        }
        Err(error) => tracing::warn!(%error, "couldn't list Codex's skills"),
    }
}

/// Starts, resumes or forks the session's thread, which names the
/// session.
/// Opens a thread with the effective settings and MCP servers, then verifies
/// the reported reviewer before the session can receive a prompt. Lists
/// Skills after setting any extra root. Resumes and forks remember the
/// last turn Codex returned.
async fn open_thread(
    session: &mut CodexSession,
    settings: &SpawnSettings,
    opening: &Opening,
    mcp_servers: serde_json::Map<String, Value>,
) -> Result<(), Step> {
    register_skills(session, settings).await;
    list_skills(session, settings).await;
    let effective = user_config(session, settings).await?;
    let servers = config::layer_servers(config::ask_on_users_servers(&effective), mcp_servers);
    let hooks = session.gate.as_ref().map(Relay::thread_config);
    let params = opening.params(settings, servers, &effective, hooks.as_ref());
    let answer = match session.call(opening.method(), params, THREAD_TIMEOUT).await {
        Ok(answer) => answer,
        Err(error) => return Err(thread_refused(opening.reopens(), error)),
    };
    if answer.get("approvalsReviewer").and_then(Value::as_str) != Some(config::USER_REVIEWER) {
        return Err(SessionError::Refused(config::REVIEWER_REFUSAL.to_owned()).into());
    }
    let thread = answer
        .pointer("/thread/id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    session.session_id = thread.parse().map_err(|_| {
        Step::Failed(StartError::Handshake(SessionError::Refused(format!(
            "Codex named its thread {thread:?}, which isn't a session id"
        ))))
    })?;
    let model = answer
        .get("model")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| settings.model.clone())
        .unwrap_or_default();
    session.translator.attach(thread, model);
    let last_turn = answer
        .pointer("/thread/turns")
        .and_then(Value::as_array)
        .and_then(|turns| turns.last())
        .and_then(|turn| turn.get("id"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    session.translator.set_previous_turn(last_turn);
    Ok(())
}

/// Returns Codex's configuration reply from `session` for the working directory
/// in `settings`, so the thread can set the user's apps and MCP servers to ask.
///
/// # Errors
///
/// Propagates an RPC failure or rejects a reply without a config object.
async fn user_config(session: &mut CodexSession, settings: &SpawnSettings) -> Result<Value, Step> {
    let params = json!({"cwd": settings.working_directory.to_string_lossy()});
    let answer = session.call("config/read", params, REQUEST_TIMEOUT).await?;
    if answer.get("config").is_some_and(Value::is_object) {
        Ok(answer)
    } else {
        Err(SessionError::Refused("Codex returned no config.".to_owned()).into())
    }
}

/// Verifies that Codex reports the hook of a gated `session`, with our
/// matcher, as enabled and trusted. Returns a startup error if it doesn't.
async fn check_gate(session: &mut CodexSession) -> Result<(), Step> {
    if session.gate.is_none() {
        return Ok(());
    }
    let params = json!({"threadId": session.translator.thread()});
    let answer = session.call("hooks/list", params, REQUEST_TIMEOUT).await?;
    if gate::is_trusted(&answer) {
        return Ok(());
    }
    tracing::warn!("Codex didn't report the expected gate hook as enabled and trusted");
    Err(Step::Failed(StartError::Handshake(SessionError::Refused(
        gate::untrusted(),
    ))))
}

/// Runs the hook of a `session` that has to fail closed once, through the
/// shell and the wrapper Codex will run it with, before any message.
///
/// # Errors
///
/// A startup error saying why the hook can't be relied on.
async fn probe_gate(
    session: &mut CodexSession,
    codex: &Codex,
    settings: &SpawnSettings,
) -> Result<(), Step> {
    let Some(relay) = session.gate.as_mut().filter(|_| settings.gate_fails_closed) else {
        return Ok(());
    };
    let mut shell = codex.hook_shell(settings.wrapper.as_ref(), &settings.environment);
    shell.current_dir(&settings.working_directory);
    probe::run(relay, shell, probe::SHELL_FLAG, probe::PROBE_WAIT)
        .await
        .map_err(|why| Step::Failed(StartError::Handshake(SessionError::Refused(why))))
}

/// How a refused `thread/start`, `thread/resume` or `thread/fork` fails
/// the start: only Codex's answer that it has no such thread, for one it
/// `reopens`, is a missing session, which [`thread_not_found`] tells
/// apart. Anything else, a bad configuration say, fails the start with
/// Codex's message, so nothing reads it as leave to start the Task's
/// conversation over.
fn thread_refused(reopens: bool, error: SessionError) -> Step {
    match error {
        SessionError::Refused(why) if reopens && says_not_found(&why) => Step::Exited(Some(why)),
        error => error.into(),
    }
}

/// Codex 0.163's word for a thread it has no rollout of.
const NOT_FOUND: &str = "no rollout found for thread id";

fn says_not_found(why: &str) -> bool {
    why.contains(NOT_FOUND)
}

/// Whether `error` is Codex saying it has no thread to resume, rather than
/// failing to start for another reason. Only then may a Task start a new
/// thread in its place.
#[must_use]
pub fn thread_not_found(error: &StartError) -> bool {
    match error {
        StartError::Exited { stderr, .. } => stderr.lines().last().is_some_and(says_not_found),
        _ => false,
    }
}

/// The start error for a process that ended, or is ended now, before the
/// session started; `why` is Codex's own word for it, which goes last so
/// the error's summary quotes it.
async fn exited(mut session: CodexSession, why: Option<String>) -> StartError {
    match session.stop().await {
        Ok(Exit { code, stderr }) => exited_with(code, stderr, why),
        Err(error) => StartError::Handshake(error),
    }
}

/// [`StartError::Exited`] with Codex's own word last, if it gave one.
fn exited_with(code: Option<i32>, mut stderr: String, why: Option<String>) -> StartError {
    if let Some(why) = why {
        if !stderr.is_empty() && !stderr.ends_with('\n') {
            stderr.push('\n');
        }
        stderr.push_str(&why);
    }
    StartError::Exited { code, stderr }
}

/// A running `codex app-server` and the thread it holds.
///
/// Dropping it kills the process and everything it started;
/// [`Session::stop`] lets it exit cleanly first.
#[derive(Debug)]
pub struct CodexSession {
    session_id: SessionId,
    process: HarnessProcess,
    incoming: mpsc::UnboundedReceiver<Incoming>,
    /// Events translated and not handed on yet.
    ready: VecDeque<Event>,
    /// The driver retired this process and will deliver its final events.
    retired: bool,
    /// A turn-start timeout has closed the stream and must finish retiring the process.
    expiring: bool,
    translator: Translator,
    waiting: Arc<Mutex<Waiting>>,
    stdout_reader: JoinHandle<()>,
    options: SessionOptions,
    activity: Activity,
    /// The model Codex picks when none is, for going back to it.
    default_model: Option<String>,
    /// The gate's hook, when the caller gates tool calls (ADR 0169).
    gate: Option<Relay>,
}

impl CodexSession {
    /// Returns a Session with `session_id` and `translator` for `process`,
    /// reading incoming frames from `stdout`.
    fn attach(
        process: HarnessProcess,
        stdout: ChildStdout,
        session_id: SessionId,
        translator: Translator,
    ) -> Self {
        let waiting = Arc::new(Mutex::new(Some(HashMap::new())));
        let (incoming, received) = mpsc::unbounded_channel();
        Self {
            session_id,
            process,
            stdout_reader: tokio::spawn(pipes::read_stdout(stdout, incoming, Arc::clone(&waiting))),
            incoming: received,
            ready: VecDeque::new(),
            retired: false,
            expiring: false,
            translator,
            waiting,
            options: SessionOptions::default(),
            activity: Activity::new(),
            default_model: None,
            gate: None,
        }
    }

    /// Sends `message`, the request `id`, and returns the wait for its answer,
    /// up to `timeout`. The wait doesn't borrow the session.
    fn request(
        &mut self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<impl Future<Output = Result<Value, SessionError>> + Send + use<>, SessionError>
    {
        let (id, message) = self.translator.request(method, params);
        self.send_request(id, &message, timeout)
    }

    /// Sends the JSON request under `id`; the returned wait maps RPC refusals to Session errors.
    fn send_request(
        &mut self,
        id: u64,
        message: &Value,
        timeout: Duration,
    ) -> Result<impl Future<Output = Result<Value, SessionError>> + Send + use<>, SessionError>
    {
        let pending = self.send_rpc(id, message, timeout)?;
        Ok(async move { pending.await.map_err(SessionError::from) })
    }

    /// [`rpc`] on the process this Session holds.
    fn send_rpc(
        &mut self,
        id: u64,
        message: &Value,
        timeout: Duration,
    ) -> Result<impl Future<Output = Result<Value, CallError>> + Send + use<>, SessionError> {
        rpc(&self.waiting, id, message, timeout, &|message| {
            self.process.send(message.to_string())
        })
    }

    async fn call(
        &mut self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, SessionError> {
        self.request(method, params, timeout)?.await
    }
}

/// A reply failure, preserving the server's code until capability detection.
enum CallError {
    Rpc(wire::RpcError),
    Session(SessionError),
}

impl From<CallError> for SessionError {
    /// Converts a coded RPC reply or local failure to the public Session error.
    fn from(error: CallError) -> Self {
        match error {
            CallError::Rpc(error) => Self::Refused(error.message),
            CallError::Session(error) => error,
        }
    }
}

/// What answering a permission request still waits on.
type Answering = Pin<Box<dyn Future<Output = Result<(), SessionError>> + Send>>;

impl CodexSession {
    /// After the gate's hook took its answer: a deny that stops the turn
    /// interrupts it, as the hook only refuses the one call.
    fn after_gate(&mut self, decision: &PermissionDecision) -> Answering {
        if !matches!(
            decision,
            PermissionDecision::Deny {
                interrupt: true,
                ..
            }
        ) {
            return Box::pin(ready(Ok(())));
        }
        let Some((id, message)) = self.translator.interrupt() else {
            return Box::pin(ready(Ok(())));
        };
        match self.send_request(id, &message, REQUEST_TIMEOUT) {
            Ok(wait) => Box::pin(async move { wait.await.map(drop) }),
            Err(error) => Box::pin(ready(Err(error))),
        }
    }
}

impl Outbox for CodexSession {
    fn ready(&mut self) -> &mut VecDeque<Event> {
        &mut self.ready
    }

    fn send_value(&self, message: &Value) -> Result<(), SessionError> {
        if lock(&self.waiting).is_none() {
            return Err(SessionError::Exited);
        }
        self.process.send(message.to_string())
    }
}

#[async_trait::async_trait]
impl Session for CodexSession {
    /// Returns false: a declined Codex approval carries no denial text.
    fn refusal_reaches_model(&self) -> bool {
        false
    }

    /// Returns whether this process has been retired and must start no turn.
    fn retired(&self) -> bool {
        self.retired
    }

    /// Returns the conversation id this Session holds.
    fn session_id(&self) -> SessionId {
        self.session_id
    }

    /// Returns the next translated event, or `None` once the stream ends.
    async fn next_event(&mut self) -> Option<Event> {
        self.poll_event().await
    }

    /// Starts a turn on the message, or keeps it for the next one while a
    /// turn runs.
    async fn send_user_message(&mut self, text: &str) -> Result<(), SessionError> {
        if lock(&self.waiting).is_none() {
            Err(SessionError::Exited)
        } else {
            let outputs = self.translator.user_message(text);
            self.deliver(outputs)
        }
    }

    /// The Factory command `text` opens with, when the list this process
    /// gave at startup doesn't hold it; `None` otherwise.
    fn unavailable_command<'a>(&self, text: &'a str) -> Option<&'a str> {
        self.translator.unavailable_command(text)
    }

    /// Adds the message to the turn that runs (`turn/steer`), or starts a
    /// turn on it when none runs. Codex refuses a Steer into a turn it
    /// can't steer, such as a review or a compaction, or one that has
    /// ended; the message then isn't sent.
    async fn steer(&mut self, text: &str) -> Result<(), SessionError> {
        let Some((id, message)) = self.translator.steer(text)? else {
            return self.send_user_message(text).await;
        };
        self.send_request(id, &message, REQUEST_TIMEOUT)?
            .await
            .map_err(SessionError::after_write)?;
        let replay = self.translator.replay(text);
        self.ready.push_back(replay);
        Ok(())
    }

    /// Interrupts the current turn while leaving its background terminals running.
    async fn interrupt(&mut self) -> Result<(), SessionError> {
        let Some((id, message)) = self.translator.interrupt() else {
            return Ok(());
        };
        let result = self.send_rpc(id, &message, REQUEST_TIMEOUT)?.await;
        self.activity
            .decode_reply("turn/interrupt", result)
            .map(drop)
    }

    /// Requests a stop for background terminal `id`; Codex cannot stop individual Subagents.
    async fn stop_background(&mut self, id: &str) -> Result<(), SessionError> {
        self.stop_terminal(id).await
    }

    /// Returns a ready reply with the retained plain-text tail for terminal `id`.
    fn request_background_output(
        &mut self,
        id: &str,
    ) -> Result<PendingBackgroundOutput, SessionError> {
        Ok(Box::pin(ready(self.activity.output(id))))
    }

    /// Applies the user's native goal mutation for the attached thread.
    async fn change_goal(&mut self, change: GoalChange) -> Result<(), SessionError> {
        self.mutate_goal(change).await
    }

    /// Reports the activity support still available on this Session.
    fn capabilities(&self) -> SessionCapabilities {
        self.activity.capabilities
    }

    /// Takes effect from the next turn, which names the model.
    async fn set_model(&mut self, model: Option<&str>) -> Result<(), SessionError> {
        let model = match model {
            Some(name) => Model::new(name)
                .map(|model| model.as_str().to_owned())
                .map_err(|invalid| SessionError::InvalidModel(invalid.0)),
            // shortcut: with no default listed, the last model a turn
            None => Ok(self.default_model.clone().unwrap_or_default()),
        };
        model.map(|model| self.translator.set_model(model))
    }

    /// Takes effect from the next turn, which names the effort.
    async fn set_thinking_level(&mut self, level: ThinkingLevel) -> Result<(), SessionError> {
        self.translator.set_effort(level);
        Ok(())
    }

    /// Returns the models and commands offered by this Session.
    fn options(&self) -> &SessionOptions {
        &self.options
    }

    /// Codex doesn't title threads; the wait ends at once with `None`.
    fn request_title(&mut self, _description: &str) -> Result<PendingTitle, SessionError> {
        if lock(&self.waiting).is_none() {
            return Err(SessionError::Exited);
        }
        Ok(Box::pin(ready(Ok(None))))
    }

    /// Requests every page of the loaded MCP servers, returning a detached reply or a request failure.
    fn request_mcp_status(&mut self) -> Result<PendingMcpStatus, SessionError> {
        let thread = self.translator.thread().to_owned();
        let ids: Vec<u64> = (0..MAX_STATUS_PAGES)
            .map(|_| self.translator.request_id())
            .collect();
        let mut ids = ids.into_iter();
        let stdin = self.process.line_sender()?;
        let waiting = Arc::clone(&self.waiting);
        let mut ask = move |cursor: Option<String>| {
            let id = ids.next()?;
            let params =
                json!({"threadId": thread, "detail": "toolsAndAuthOnly", "cursor": cursor});
            let message = wire::request(id, "mcpServerStatus/list", params);
            let page = rpc(&waiting, id, &message, REQUEST_TIMEOUT, &|message| {
                let stdin = stdin.upgrade().ok_or(SessionError::Exited)?;
                stdin
                    .send(message.to_string())
                    .map_err(|_| SessionError::Exited)
            });
            Some(page.map(|page| async move { page.await.map_err(SessionError::from) }))
        };
        let first = ask(None).ok_or(SessionError::Exited)??;
        Ok(Box::pin(status_pages(first, move |cursor| {
            ask(Some(cursor))
        })))
    }

    /// Answers `request` with `decision`, or returns an unknown-request or transport failure.
    async fn answer_permission(
        &mut self,
        request: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> Result<(), SessionError> {
        if self
            .gate
            .as_mut()
            .is_some_and(|gate| gate.answer(request, &decision))
        {
            return self.after_gate(&decision).await;
        }
        self.translator
            .answer(request, &decision)
            .and_then(|outputs| self.deliver(outputs))
    }

    /// Returns whether this Session's process has exited.
    fn has_exited(&mut self) -> bool {
        self.process.has_exited()
    }

    /// Reaps app-server after closing stdin, or terminates its group after grace expired.
    /// Returns the process exit and retained stderr, or a wait error.
    async fn stop(&mut self) -> Result<Exit, SessionError> {
        if self.retired {
            self.process.terminate().await
        } else {
            self.process.stop().await
        }
    }

    /// Terminates the process group and returns its exit or a failure; the caller drops the Session next.
    async fn terminate(&mut self) -> Result<Exit, SessionError> {
        self.process.terminate().await
    }
}

impl Drop for CodexSession {
    fn drop(&mut self) {
        // The process itself goes with `process`.
        self.stdout_reader.abort();
        pipes::close(&self.waiting);
    }
}

#[cfg(test)]
mod tests;
