//! [`CodexBackend`]: the [`Backend`] over the user's `codex app-server`.

#[cfg(test)]
mod fake_codex;
mod pipes;

use std::collections::HashMap;
use std::collections::VecDeque;
use std::future::{Future, ready};
use std::io::{self, ErrorKind};
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_base::{Model, SessionId, ThinkingLevel};
use ensemblr_harness::{
    Backend, BranchPoint, Event, Exit, GroupLedger, HarnessProcess, McpServerStatus, Outbox,
    PendingMcpStatus, PendingTitle, PermissionDecision, PermissionMode, PermissionRequestId,
    Session, SessionError, SessionOptions, SessionStart, SpawnSettings, StartError, Turns,
    apply_environment,
};
use serde_json::{Value, json};
use tokio::process::ChildStdout;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time;

use crate::codex::Codex;
use crate::translate::Translator;
use crate::wire::{self, Incoming};
use crate::{config, options};
use pipes::{Waiting, lock};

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
            // Dropping the session kills the process.
            Err(Step::Failed(error)) => return Err(error),
            Err(Step::Exited(why)) => return Err(exited(session, why).await),
        }
        list_skills(&mut session, &settings.working_directory).await;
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

/// How many pages of `mcpServerStatus/list` a probe reads at most.
const MAX_STATUS_PAGES: usize = 20;

/// Every page of `mcpServerStatus/list` with no thread, as servers.
async fn list_mcp_servers(
    session: &mut CodexSession,
) -> Result<Vec<McpServerStatus>, SessionError> {
    let mut servers = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..MAX_STATUS_PAGES {
        let params = json!({"detail": "toolsAndAuthOnly", "cursor": cursor.take()});
        let answer = session
            .call("mcpServerStatus/list", params, THREAD_TIMEOUT)
            .await?;
        servers.extend(options::mcp_status(&answer));
        cursor = answer
            .get("nextCursor")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if cursor.is_none() {
            break;
        }
    }
    Ok(servers)
}

impl Backend for CodexBackend {
    type Session = CodexSession;

    /// A declined approval carries no text (`translate/asks.rs`).
    const REFUSAL_REACHES_MODEL: bool = false;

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

    fn params(
        &self,
        settings: &SpawnSettings,
        mcp_servers: serde_json::Map<String, Value>,
    ) -> Value {
        match self {
            Self::Thread(start) => config::thread_params(settings, *start, mcp_servers),
            Self::Fork { from, at, .. } => config::fork_params(settings, *from, at, mcp_servers),
        }
    }
}

async fn start_session(
    codex: &Codex,
    ledger: Option<Arc<dyn GroupLedger>>,
    settings: &SpawnSettings,
    opening: Opening,
) -> Result<CodexSession, StartError> {
    let directory = &settings.working_directory;
    let usable = match tokio::fs::metadata(directory).await {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(io::Error::from(ErrorKind::NotADirectory)),
        Err(error) => Err(error),
    };
    usable.map_err(|source| StartError::WorkingDirectory {
        path: directory.clone(),
        source,
    })?;
    let mcp_servers =
        ensemblr_harness::mcp_servers(&settings.mcp_configs, "Codex", config::codex_server).await;
    let mut session = spawn(codex, ledger, settings, opening.session_id()).await?;
    let started = match handshake(&mut session).await {
        Ok(()) => open_thread(&mut session, settings, &opening, mcp_servers).await,
        Err(step) => Err(step),
    };
    match started {
        Ok(()) => Ok(session),
        // Dropping the session kills the process.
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
        // A group of its own, so stopping a session also stops the
        // commands and MCP servers Codex started, as for `claude`.
        .process_group(0)
        .kill_on_drop(true);
    // The caller's word stands over everything above (phase 6, D1).
    apply_environment(&mut command, &settings.environment);
    let child = command.spawn().map_err(spawn_error)?;
    let (process, stdout, _) = HarnessProcess::attach(child, "codex", ledger)
        .await
        .ok_or_else(|| spawn_error(io::Error::other("codex's pipes weren't set up")))?;
    let translator = Translator::new(settings.effort, config::sandbox_policy(settings));
    Ok(CodexSession::attach(process, stdout, id, translator))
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

/// Lists the skills Codex offers in `directory` as the session's slash
/// commands, for the translator to load the one a message names. A Codex
/// that can't list them still runs, with none.
async fn list_skills(session: &mut CodexSession, directory: &Path) {
    let params = json!({"cwds": [directory.to_string_lossy()]});
    match session.call("skills/list", params, REQUEST_TIMEOUT).await {
        Ok(answer) => {
            let skills = options::skills(&answer);
            session.options.commands = skills.iter().map(options::Skill::command).collect();
            session.translator.set_skills(skills);
        }
        Err(error) => tracing::warn!(%error, "couldn't list Codex's skills"),
    }
}

/// Starts, resumes or forks the session's thread, which names the
/// session.
async fn open_thread(
    session: &mut CodexSession,
    settings: &SpawnSettings,
    opening: &Opening,
    mcp_servers: serde_json::Map<String, Value>,
) -> Result<(), Step> {
    // Concierge Skills, beside the user's own, for this process's threads
    // (ADR 0090). A Codex that can't take them still runs the Task.
    if let Some(root) = settings.skill_root() {
        let roots = json!({"extraRoots": [root.to_string_lossy()]});
        if let Err(error) = session
            .call("skills/extraRoots/set", roots, REQUEST_TIMEOUT)
            .await
        {
            tracing::warn!(%error, "Codex didn't take Concierge's Skills; going ahead without them");
        }
    }
    // After the extra root, so its Skills are among the commands.
    list_skills(session, &settings.working_directory).await;
    let params = opening.params(settings, mcp_servers);
    let answer = match session.call(opening.method(), params, THREAD_TIMEOUT).await {
        Ok(answer) => answer,
        Err(error) => return Err(thread_refused(opening.reopens(), error)),
    };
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
    // A resumed or forked thread lists its turns; a new one has none.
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
async fn exited(session: CodexSession, why: Option<String>) -> StartError {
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
    translator: Translator,
    waiting: Arc<Mutex<Waiting>>,
    stdout_reader: JoinHandle<()>,
    options: SessionOptions,
    /// The model Codex picks when none is, for going back to it.
    default_model: Option<String>,
}

impl CodexSession {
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
            translator,
            waiting,
            options: SessionOptions::default(),
            default_model: None,
        }
    }

    /// Sends a request and returns the wait for its answer, up to
    /// `timeout`. The wait doesn't borrow the session.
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

    fn send_request(
        &mut self,
        id: u64,
        message: &Value,
        timeout: Duration,
    ) -> Result<impl Future<Output = Result<Value, SessionError>> + Send + use<>, SessionError>
    {
        let (sender, answer) = oneshot::channel();
        lock(&self.waiting)
            .as_mut()
            .ok_or(SessionError::Exited)?
            .insert(id, sender);
        let forget = Forget {
            waiting: Arc::clone(&self.waiting),
            id,
        };
        self.send_value(message)?;
        Ok(async move {
            let _forget = forget;
            match time::timeout(timeout, answer).await {
                Ok(Ok(Ok(result))) => Ok(result),
                Ok(Ok(Err(message))) => Err(SessionError::Refused(message)),
                Ok(Err(_)) => Err(SessionError::Exited),
                Err(_) => Err(SessionError::Timeout(timeout)),
            }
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

impl Session for CodexSession {
    fn session_id(&self) -> SessionId {
        self.session_id
    }

    async fn next_event(&mut self) -> Option<Event> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Some(event);
            }
            // Cancel safe: nothing is taken until `recv` gives it, and the
            // rest doesn't wait.
            let outputs = if let Some(incoming) = self.incoming.recv().await {
                self.translator.incoming(incoming)
            } else {
                // Codex's output ended: what it said last goes on first.
                let outputs = self.translator.ended();
                if outputs.is_empty() {
                    return None;
                }
                outputs
            };
            if let Err(error) = self.deliver(outputs) {
                tracing::debug!(%error, "couldn't answer codex");
            }
        }
    }

    /// Starts a turn on the message, or keeps it for the next one while a
    /// turn runs.
    fn send_user_message(
        &mut self,
        text: &str,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        let sent = if lock(&self.waiting).is_none() {
            Err(SessionError::Exited)
        } else {
            let outputs = self.translator.user_message(text);
            self.deliver(outputs)
        };
        ready(sent)
    }

    /// Adds the message to the turn that runs (`turn/steer`), or starts a
    /// turn on it when none runs. Codex refuses a Steer into a turn it
    /// can't steer, such as a review or a compaction, or one that has
    /// ended; the message then isn't sent.
    async fn steer(&mut self, text: &str) -> Result<(), SessionError> {
        let Some((id, message)) = self.translator.steer(text)? else {
            return self.send_user_message(text).await;
        };
        self.send_request(id, &message, REQUEST_TIMEOUT)?.await?;
        let replay = self.translator.steered(text);
        self.ready.push_back(replay);
        Ok(())
    }

    async fn interrupt(&mut self) -> Result<(), SessionError> {
        match self.translator.interrupt() {
            Some((id, message)) => self
                .send_request(id, &message, REQUEST_TIMEOUT)?
                .await
                .map(drop),
            None => Ok(()),
        }
    }

    /// Codex 0.163 has no way to stop one Subagent: only the whole turn.
    fn stop_background(
        &mut self,
        _id: &str,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        ready(Err(SessionError::Refused(
            "Codex can't stop one Subagent; interrupt the turn instead".to_owned(),
        )))
    }

    /// Codex has no permission modes: every command and edit asks.
    fn set_permission_mode(
        &mut self,
        _mode: PermissionMode,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        ready(Ok(()))
    }

    /// Takes effect from the next turn, which names the model.
    fn set_model(
        &mut self,
        model: Option<&str>,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        let model = match model {
            Some(name) => Model::new(name)
                .map(|model| model.as_str().to_owned())
                .map_err(|invalid| SessionError::InvalidModel(invalid.0)),
            // shortcut: with no default listed, the last model a turn
            // named stays; Codex keeps a turn's model for the next.
            None => Ok(self.default_model.clone().unwrap_or_default()),
        };
        ready(model.map(|model| self.translator.set_model(model)))
    }

    /// Takes effect from the next turn, which names the effort.
    fn set_thinking_level(
        &mut self,
        level: ThinkingLevel,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        self.translator.set_effort(level);
        ready(Ok(()))
    }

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

    fn request_mcp_status(&mut self) -> Result<PendingMcpStatus, SessionError> {
        let params = json!({"threadId": self.translator.thread(), "detail": "toolsAndAuthOnly"});
        let answer = self.request("mcpServerStatus/list", params, REQUEST_TIMEOUT)?;
        Ok(Box::pin(async move {
            answer.await.map(|answer| options::mcp_status(&answer))
        }))
    }

    fn answer_permission(
        &mut self,
        request: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        let answered = self
            .translator
            .answer(request, &decision)
            .and_then(|outputs| self.deliver(outputs));
        ready(answered)
    }

    fn has_exited(&mut self) -> bool {
        self.process.has_exited()
    }

    /// App-server ends when its stdin does.
    async fn stop(mut self) -> Result<Exit, SessionError> {
        self.process.stop().await
    }

    async fn terminate(mut self) -> Result<Exit, SessionError> {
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

/// A request the session waits on, forgotten when the wait ends.
struct Forget {
    waiting: Arc<Mutex<Waiting>>,
    id: u64,
}

impl Drop for Forget {
    fn drop(&mut self) {
        if let Some(answers) = lock(&self.waiting).as_mut() {
            answers.remove(&self.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use ensemblr_base::{SessionId, ThinkingLevel};
    use ensemblr_harness::{SessionError, StartError, default_model};

    use super::{
        CodexBackend, Step, exited_with, state_arguments, thread_not_found, thread_refused,
    };
    use crate::codex::Codex;

    fn id() -> SessionId {
        "01a15d9d-9385-7c73-9d4b-e17628db38e0".parse().unwrap()
    }

    // Phase 11, D11: a declined approval carries no text, so whoever
    // refuses a call tells the model some other way.
    const _: () = assert!(!<CodexBackend as ensemblr_harness::Backend>::REFUSAL_REACHES_MODEL);

    #[test]
    fn only_codexs_no_such_thread_is_a_missing_session() {
        let missing = format!("no rollout found for thread id {}", id());
        let Step::Exited(why) = thread_refused(true, SessionError::Refused(missing.clone())) else {
            panic!("a missing thread isn't a failed start")
        };
        assert!(thread_not_found(&exited_with(
            Some(0),
            "a log line".to_owned(),
            why
        )));

        let other = thread_refused(
            true,
            SessionError::Refused("invalid config: mcp_servers".to_owned()),
        );
        let Step::Failed(error) = other else {
            panic!("any other refusal fails the start")
        };
        assert!(matches!(
            error,
            StartError::Handshake(SessionError::Refused(_))
        ));
        assert!(!thread_not_found(&error));
        // A new thread is never a missing one, nor a process that died.
        assert!(matches!(
            thread_refused(false, SessionError::Refused(missing)),
            Step::Failed(_)
        ));
        assert!(!thread_not_found(&exited_with(
            Some(1),
            "panicked".to_owned(),
            None
        )));
    }

    #[test]
    fn the_state_directory_holds_codexs_databases_and_logs_as_toml_strings() {
        let arguments = state_arguments(Path::new("/tmp/state \"dir\"")).unwrap();

        assert_eq!(
            arguments,
            [
                "-c",
                r#"sqlite_home="/tmp/state \"dir\"""#,
                "-c",
                r#"log_dir="/tmp/state \"dir\"/log""#,
            ]
        );
    }

    #[tokio::test]
    async fn the_probe_lists_codexs_models_defaults_and_skills_without_starting_a_thread() {
        let directory = tempfile::tempdir().unwrap();
        let program = directory.path().join("codex");
        let script = r#"#!/bin/sh
echo "$*" >>"$(dirname "$0")/args"
while IFS= read -r line; do
	printf '%s\n' "$line" >>"$(dirname "$0")/stdin"
	id=$(printf '%s' "$line" | sed -n 's/^{"id":\([0-9][0-9]*\),"method":.*/\1/p')
	[ -n "$id" ] || continue
	method=$(printf '%s' "$line" | sed -n 's/^{"id":[0-9]*,"method":"\([^"]*\)".*/\1/p')
	case "$method" in
	account/read) result='{"account":{"type":"chatgpt"}}' ;;
	model/list) result='{"data":[{"id":"gpt-sol","displayName":"Sol","isDefault":true,"defaultReasoningEffort":"high","supportedReasoningEfforts":[{"reasoningEffort":"low"},{"reasoningEffort":"high"}]}]}' ;;
	skills/list) result='{"data":[{"cwd":"/w","errors":[],"skills":[{"name":"review","path":"/w/review/SKILL.md","enabled":true,"scope":"repo","description":"Reviews"}]}]}' ;;
	*) result='{}' ;;
	esac
	printf '{"id":%s,"result":%s}\n' "$id" "$result"
done
"#;
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let backend = CodexBackend::new(Codex::at(program));

        let offered = backend.offered(directory.path()).await.unwrap();

        assert_eq!(default_model(&offered.models), Some("gpt-sol"));
        let commands: Vec<&str> = offered.commands.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(commands, ["review"]);
        assert_eq!(offered.models[0].default_level(), Some(ThinkingLevel::High));
        let args = fs::read_to_string(directory.path().join("args")).unwrap();
        assert_eq!(args.trim(), "app-server");
        let stdin = fs::read_to_string(directory.path().join("stdin")).unwrap();
        assert!(stdin.contains("model/list"), "{stdin}");
        assert!(!stdin.contains("thread/"), "{stdin}");
    }

    #[tokio::test]
    async fn the_probe_lists_every_page_of_mcp_servers_without_starting_a_thread() {
        let directory = tempfile::tempdir().unwrap();
        let program = directory.path().join("codex");
        let script = r#"#!/bin/sh
while IFS= read -r line; do
	printf '%s\n' "$line" >>"$(dirname "$0")/stdin"
	id=$(printf '%s' "$line" | sed -n 's/^{"id":\([0-9][0-9]*\),"method":.*/\1/p')
	[ -n "$id" ] || continue
	method=$(printf '%s' "$line" | sed -n 's/^{"id":[0-9]*,"method":"\([^"]*\)".*/\1/p')
	case "$method:$line" in
	account/read:*) result='{"account":{"type":"chatgpt"}}' ;;
	mcpServerStatus/list:*'"cursor":"'*) result='{"data":[{"name":"echo","runtimeStatus":null,"tools":{}}],"nextCursor":null}' ;;
	mcpServerStatus/list:*) result='{"data":[{"name":"codex_apps","runtimeStatus":null,"tools":{"github.get_issue":{"name":"github.get_issue","_meta":{"connector_id":"connector_76","connector_name":"GitHub"}}}}],"nextCursor":"2"}' ;;
	*) result='{}' ;;
	esac
	printf '{"id":%s,"result":%s}\n' "$id" "$result"
done
"#;
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let backend = CodexBackend::new(Codex::at(program));

        let servers = backend.mcp_servers(directory.path()).await.unwrap();

        let names: Vec<&str> = servers.iter().map(|server| server.name.as_str()).collect();
        assert_eq!(names, ["Codex GitHub", "echo"]);
        let stdin = fs::read_to_string(directory.path().join("stdin")).unwrap();
        assert!(!stdin.contains("thread/"), "{stdin}");
        assert!(!stdin.contains("threadId"), "{stdin}");
    }
}
