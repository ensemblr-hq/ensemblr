//! [`PiBackend`]: the [`Backend`] over the user's `pi --mode rpc`.

mod pipes;

use std::collections::HashMap;
use std::collections::VecDeque;
use std::ffi::OsString;
use std::future::{Future, ready};
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use concierge_core::{Model, SessionId, ThinkingLevel};
use concierge_harness::{
    Backend, Event, Exit, GroupLedger, HarnessProcess, Outbox, PendingMcpStatus, PendingTitle,
    PermissionDecision, PermissionMode, PermissionRequestId, Session, SessionError, SessionOptions,
    SessionStart, SpawnSettings, StartError, Turns,
};
use serde_json::{Value, json};
use tokio::process::ChildStdout;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time;

use crate::config::{self, Opening};
use crate::options;
use crate::pi::Pi;
use crate::translate::{Paths, Translator};
use crate::wire::Incoming;
use pipes::{Waiting, lock};

/// How long a new process gets to answer its first commands: Pi loads the
/// user's extensions and starts its MCP servers first.
const FIRST_ANSWER_TIMEOUT: Duration = Duration::from_secs(120);

/// How long Pi gets to answer any other command. `abort` waits for the run
/// to wind down.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Concierge's word for a session it has no file of, the last line of
/// the [`StartError::Exited`] that [`session_not_found`] tells apart.
const NOT_FOUND: &str = "Concierge found no Pi session file for session";

/// The [`Backend`] over the user's `pi`: one `pi --mode rpc` per session.
#[derive(Debug, Clone)]
pub struct PiBackend {
    pi: Pi,
    extension: PathBuf,
    pi_home: PathBuf,
    ledger: Option<Arc<dyn GroupLedger>>,
}

impl PiBackend {
    /// A backend that runs `pi` with Concierge's extension at `extension`
    /// ([`EXTENSION`](crate::EXTENSION), written out by the daemon), keeping
    /// sessions under Pi's home `pi_home`
    /// ([`Pi::home_directory`]).
    #[must_use]
    pub const fn new(pi: Pi, extension: PathBuf, pi_home: PathBuf) -> Self {
        Self {
            pi,
            extension,
            pi_home,
            ledger: None,
        }
    }

    /// Tells `ledger` about the process group of every `pi` it starts,
    /// until the process is reaped.
    #[must_use]
    pub fn with_ledger(mut self, ledger: Arc<dyn GroupLedger>) -> Self {
        self.ledger = Some(ledger);
        self
    }

    /// The `pi` it runs.
    #[must_use]
    pub const fn pi(&self) -> &Pi {
        &self.pi
    }

    /// Pi's home, where its sessions are.
    #[must_use]
    pub fn pi_home(&self) -> &std::path::Path {
        &self.pi_home
    }

    /// Where Concierge's extension is loaded from.
    #[must_use]
    pub fn extension(&self) -> &std::path::Path {
        &self.extension
    }
}

impl Backend for PiBackend {
    type Session = PiSession;

    /// Spawns `pi --mode rpc` on the session, reads its models and slash
    /// commands, and moves it off a model of Anthropic's.
    ///
    /// Pi takes the session id asked for. The session's directory is made
    /// first; Pi writes its file there with the first message. A link or a
    /// file in its place fails as [`StartError::SessionDirectory`]. A
    /// session to resume whose file isn't there fails as
    /// [`StartError::Exited`], as a `claude --resume` of a missing session
    /// does, and [`session_not_found`] tells it apart: it never starts a new
    /// session in its place. A Pi with no model left once Anthropic's are
    /// gone fails as [`StartError::NotLoggedIn`].
    fn start(
        &self,
        settings: &SpawnSettings,
        start: SessionStart,
    ) -> impl Future<Output = Result<PiSession, StartError>> + Send {
        start_session(self.clone(), settings.clone(), start)
    }
}

async fn start_session(
    backend: PiBackend,
    settings: SpawnSettings,
    start: SessionStart,
) -> Result<PiSession, StartError> {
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
    let id = start.session_id();
    // Refused when a link stands in its place, as a Task below Full access
    // can write it; made for a new session.
    let new = matches!(start, SessionStart::New(_));
    let sessions = config::ensure_session_directory(&backend.pi_home, id, new)
        .await
        .map_err(|source| StartError::SessionDirectory {
            path: config::session_directory(&backend.pi_home, id),
            source,
        })?;
    let file = match start {
        // A session the daemon thought was new can exist already, when Pi
        // took a message the daemon never heard of. Pi would start a second
        // file under the same id from another working directory, so the
        // one there is opened instead.
        SessionStart::New(_) => config::session_file(&backend.pi_home, id).await,
        SessionStart::Resume(_) => Some(
            config::session_file(&backend.pi_home, id)
                .await
                .ok_or_else(|| StartError::Exited {
                    code: None,
                    stderr: format!("{NOT_FOUND} {id} in {}", sessions.display()),
                })?,
        ),
    };
    let opening = file.as_deref().map_or(Opening::New(id), Opening::Resume);
    let arguments = config::arguments(&settings, &backend.extension, &sessions, opening);
    let mut session = spawn(&backend, &settings, id, arguments).await?;
    match handshake(&mut session).await {
        Ok(()) => Ok(session),
        // Dropping the session kills the process.
        Err(Step::Failed(error)) => Err(error),
        Err(Step::Exited) => Err(exited(session).await),
    }
}

/// How a step of starting a session failed.
enum Step {
    /// With this error.
    Failed(StartError),
    /// The process exited.
    Exited,
}

impl From<SessionError> for Step {
    fn from(error: SessionError) -> Self {
        match error {
            SessionError::Exited => Self::Exited,
            error => Self::Failed(StartError::Handshake(error)),
        }
    }
}

async fn spawn(
    backend: &PiBackend,
    settings: &SpawnSettings,
    id: SessionId,
    arguments: Vec<OsString>,
) -> Result<PiSession, StartError> {
    let spawn_error = |source| StartError::Spawn {
        program: backend.pi.program().to_owned(),
        source,
    };
    let mut environment: Vec<(OsString, OsString)> = vec![
        ("PI_SKIP_VERSION_CHECK".into(), "1".into()),
        // jiti, which compiles the extension, caches in a shared temporary
        // directory another account could fill first; it compiles afresh.
        ("JITI_FS_CACHE".into(), "false".into()),
    ];
    let servers =
        concierge_harness::mcp_servers(&settings.mcp_configs, "Pi", config::pi_server).await;
    if !servers.is_empty() {
        environment.push((
            config::MCP_SERVERS_VARIABLE.into(),
            Value::Object(servers).to_string().into(),
        ));
    }
    let mut command = backend
        .pi
        .command_through(settings.wrapper.as_ref(), &environment);
    command
        .args(arguments)
        .current_dir(&settings.working_directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // A group of its own, so stopping a session also stops the
        // commands and MCP servers Pi started, as for `claude`.
        .process_group(0)
        .kill_on_drop(true);
    let child = command.spawn().map_err(spawn_error)?;
    let (process, stdout, stdin) = HarnessProcess::attach(child, "pi", backend.ledger.clone())
        .await
        .ok_or_else(|| spawn_error(io::Error::other("pi's pipes weren't set up")))?;
    let paths = Paths {
        working_directory: settings.working_directory.clone(),
        home: std::env::var_os("HOME").map(PathBuf::from),
    };
    let translator = Translator::new(id.to_string(), paths);
    Ok(PiSession::attach(process, stdout, stdin, id, translator))
}

/// Reads the session's state, models and slash commands, and moves it off
/// a model it can't run on.
async fn handshake(session: &mut PiSession) -> Result<(), Step> {
    let state = session.request("get_state", json!({}), FIRST_ANSWER_TIMEOUT)?;
    let models = session.request("get_available_models", json!({}), FIRST_ANSWER_TIMEOUT)?;
    let commands = session.request("get_commands", json!({}), FIRST_ANSWER_TIMEOUT)?;
    let (state, models, commands) = tokio::join!(state, models, commands);
    let (state, models) = (state?, options::models(&models?));
    let commands = commands.map_or_else(
        |error| {
            tracing::warn!(%error, "couldn't list Pi's slash commands");
            Vec::new()
        },
        |answer| options::commands(&answer),
    );
    let mut windows: HashMap<String, u64> = models.windows;
    let current = state
        .get("model")
        .filter(|model| !model.is_null() && !options::is_anthropic(model));
    if let Some((value, window)) =
        current.and_then(|model| Some((options::value(model)?, options::window(model)?)))
    {
        windows.entry(value).or_insert(window);
    }
    let current = current
        .and_then(options::value)
        .filter(|value| models.options.iter().any(|option| option.value == *value));
    let model = if let Some(model) = current {
        model
    } else {
        // Pi's default is Anthropic's, or none it has credentials for.
        let first = models
            .options
            .first()
            .ok_or(Step::Failed(StartError::NotLoggedIn))?
            .value
            .clone();
        session.switch_model(&first).await?;
        first
    };
    let names = commands
        .iter()
        .map(|command| command.name.clone())
        .collect();
    session.options = SessionOptions {
        models: models.options,
        commands,
    };
    session.default_model = Some(model.clone());
    session.translator.attach(model, windows, names);
    Ok(())
}

/// Whether `error` is Concierge finding no file for a Pi session it was
/// asked to resume, rather than Pi failing to start for another reason.
/// Only then may a Task start a new session in its place.
#[must_use]
pub fn session_not_found(error: &StartError) -> bool {
    match error {
        StartError::Exited { stderr, .. } => stderr
            .lines()
            .last()
            .is_some_and(|line| line.contains(NOT_FOUND)),
        _ => false,
    }
}

/// The start error for a process that ended before the session started.
async fn exited(session: PiSession) -> StartError {
    match session.stop().await {
        Ok(Exit { code, stderr }) => StartError::Exited { code, stderr },
        Err(error) => StartError::Handshake(error),
    }
}

/// A running `pi --mode rpc` and the session it holds.
///
/// Dropping it kills the process and everything it started;
/// [`Session::stop`] lets it exit cleanly first.
#[derive(Debug)]
pub struct PiSession {
    session_id: SessionId,
    process: HarnessProcess,
    incoming: mpsc::UnboundedReceiver<Incoming>,
    /// Events translated and not handed on yet.
    ready: VecDeque<Event>,
    translator: Translator,
    waiting: Arc<Mutex<Waiting>>,
    stdout_reader: JoinHandle<()>,
    options: SessionOptions,
    /// The model the session started on, for going back to it.
    default_model: Option<String>,
}

impl PiSession {
    fn attach(
        process: HarnessProcess,
        stdout: ChildStdout,
        stdin: mpsc::WeakUnboundedSender<String>,
        session_id: SessionId,
        translator: Translator,
    ) -> Self {
        let waiting = Arc::new(Mutex::new(Some(HashMap::new())));
        let (incoming, received) = mpsc::unbounded_channel();
        let reader = pipes::read_stdout(stdout, incoming, Arc::clone(&waiting), stdin);
        Self {
            session_id,
            process,
            stdout_reader: tokio::spawn(reader),
            incoming: received,
            ready: VecDeque::new(),
            translator,
            waiting,
            options: SessionOptions::default(),
            default_model: None,
        }
    }

    /// Sends a command and returns the wait for its answer, up to
    /// `timeout`. The wait doesn't borrow the session.
    fn request(
        &mut self,
        kind: &str,
        fields: Value,
        timeout: Duration,
    ) -> Result<impl Future<Output = Result<Value, SessionError>> + Send + use<>, SessionError>
    {
        let (id, message) = self.translator.command(kind, fields);
        self.send_request(id, &message, timeout)
    }

    fn send_request(
        &mut self,
        id: String,
        message: &Value,
        timeout: Duration,
    ) -> Result<impl Future<Output = Result<Value, SessionError>> + Send + use<>, SessionError>
    {
        let (sender, answer) = oneshot::channel();
        lock(&self.waiting)
            .as_mut()
            .ok_or(SessionError::Exited)?
            .insert(id.clone(), sender);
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

    /// Switches Pi to `model`, a `<provider>/<id>`, from its next request
    /// on.
    async fn switch_model(&mut self, model: &str) -> Result<(), SessionError> {
        let checked = Model::new(model).map_err(|invalid| SessionError::InvalidModel(invalid.0))?;
        let (provider, id) = options::split(checked.as_str())
            .ok_or_else(|| SessionError::InvalidModel(model.to_owned()))?;
        if options::is_anthropic(&json!({"provider": provider, "id": id})) {
            return Err(SessionError::Refused(
                "Claude runs on Claude Code, not on Pi".to_owned(),
            ));
        }
        let fields = json!({"provider": provider, "modelId": id});
        self.request("set_model", fields, REQUEST_TIMEOUT)?.await?;
        self.translator.set_model(checked.as_str().to_owned());
        Ok(())
    }
}

impl Outbox for PiSession {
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

impl Session for PiSession {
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
                // Pi's output ended: what it said last goes on first.
                let outputs = self.translator.ended();
                if outputs.is_empty() {
                    return None;
                }
                outputs
            };
            if let Err(error) = self.deliver(outputs) {
                tracing::debug!(%error, "couldn't answer pi");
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

    /// Aborts the run, and waits until Pi has wound it down.
    async fn interrupt(&mut self) -> Result<(), SessionError> {
        match self.translator.interrupt() {
            Some((id, message)) => {
                // Pi's abort keeps its own follow-up queue. Concierge holds
                // waiting messages itself, so one Pi queued in a race goes
                // with the turn instead of turning up in a later run.
                let (_, clear) = self.translator.command("clear_queue", json!({}));
                self.send_value(&clear)?;
                self.send_request(id, &message, REQUEST_TIMEOUT)?
                    .await
                    .map(drop)
            }
            None => Ok(()),
        }
    }

    /// Pi has no Subagents, so there's none to stop.
    fn stop_background(
        &mut self,
        _id: &str,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        ready(Err(SessionError::Refused(
            "Pi has no Subagents; interrupt the turn instead".to_owned(),
        )))
    }

    /// Pi has no permission modes: Concierge's extension asks about every
    /// call, and the daemon decides by the Task's Approval mode.
    fn set_permission_mode(
        &mut self,
        _mode: PermissionMode,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        ready(Ok(()))
    }

    /// Switches to `model`, a `<provider>/<id>` from
    /// [`Session::options`], or back to the model the session started on.
    async fn set_model(&mut self, model: Option<&str>) -> Result<(), SessionError> {
        let model = match model {
            Some(model) => model.to_owned(),
            None => match self.default_model.clone() {
                Some(model) => model,
                None => return Ok(()),
            },
        };
        self.switch_model(&model).await
    }

    async fn set_thinking_level(&mut self, level: ThinkingLevel) -> Result<(), SessionError> {
        let fields = json!({"level": level.word()});
        self.request("set_thinking_level", fields, REQUEST_TIMEOUT)?
            .await
            .map(drop)
    }

    fn options(&self) -> &SessionOptions {
        &self.options
    }

    /// Pi doesn't title sessions; the wait ends at once with `None`.
    fn request_title(&mut self, _description: &str) -> Result<PendingTitle, SessionError> {
        if lock(&self.waiting).is_none() {
            return Err(SessionError::Exited);
        }
        Ok(Box::pin(ready(Ok(None))))
    }

    /// Pi 1.3 has no RPC command that reports its MCP servers, so the
    /// wait ends at once with none.
    fn request_mcp_status(&mut self) -> Result<PendingMcpStatus, SessionError> {
        if lock(&self.waiting).is_none() {
            return Err(SessionError::Exited);
        }
        Ok(Box::pin(ready(Ok(Vec::new()))))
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

    /// Pi ends when its stdin does.
    async fn stop(mut self) -> Result<Exit, SessionError> {
        self.process.stop().await
    }

    async fn terminate(mut self) -> Result<Exit, SessionError> {
        self.process.terminate().await
    }
}

impl Drop for PiSession {
    fn drop(&mut self) {
        // The process itself goes with `process`.
        self.stdout_reader.abort();
        pipes::close(&self.waiting);
    }
}

/// A command the session waits on, forgotten when the wait ends.
struct Forget {
    waiting: Arc<Mutex<Waiting>>,
    id: String,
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
    use concierge_core::SessionId;
    use concierge_harness::{Backend, SessionStart, SpawnSettings, StartError};

    use super::{PiBackend, session_not_found};
    use crate::pi::Pi;

    fn id() -> SessionId {
        "28a5b85d-1e6e-45f4-a642-61ac2d4563c8".parse().unwrap()
    }

    #[tokio::test]
    async fn resuming_a_session_without_a_file_fails_as_not_found_without_starting_pi() {
        let home = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        // Never run: the start fails before it would be.
        let backend = PiBackend::new(
            Pi::at("/nonexistent/pi"),
            "/nonexistent/concierge.ts".into(),
            home.path().to_owned(),
        );

        let error = backend
            .start(&SpawnSettings::new(work.path()), SessionStart::Resume(id()))
            .await
            .expect_err("there is no file");

        assert!(session_not_found(&error), "{error:?}");
        assert!(!home.path().join("sessions").exists());
    }

    #[tokio::test]
    async fn a_new_session_gets_its_directory_before_pi_runs() {
        let home = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let backend = PiBackend::new(
            Pi::at("/nonexistent/pi"),
            "/nonexistent/concierge.ts".into(),
            home.path().to_owned(),
        );

        let error = backend
            .start(&SpawnSettings::new(work.path()), SessionStart::New(id()))
            .await
            .expect_err("there is no pi");

        assert!(matches!(error, StartError::Spawn { .. }), "{error:?}");
        assert!(!session_not_found(&error));
        assert!(
            home.path()
                .join(format!("sessions/concierge-{}", id()))
                .is_dir()
        );
    }

    #[test]
    fn only_concierges_own_missing_file_is_a_missing_session() {
        assert!(!session_not_found(&StartError::Exited {
            code: Some(1),
            stderr: "Error: something else".to_owned(),
        }));
        assert!(!session_not_found(&StartError::NotLoggedIn));
    }
}
