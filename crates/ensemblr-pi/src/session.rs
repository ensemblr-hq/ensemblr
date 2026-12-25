//! [`PiBackend`]: the [`Backend`] over the user's `pi --mode rpc`.

mod pipes;

use std::collections::HashMap;
use std::collections::VecDeque;
use std::ffi::OsString;
use std::future::{Future, ready};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_base::{Model, SessionId, ThinkingLevel};
use ensemblr_harness::{
    Backend, Event, Exit, GroupLedger, HarnessProcess, Outbox, PendingMcpStatus, PendingTitle,
    PermissionDecision, PermissionMode, PermissionRequestId, Session, SessionError, SessionOptions,
    SessionStart, SpawnSettings, StartError, Turns, apply_environment,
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
    pub fn pi_home(&self) -> &Path {
        &self.pi_home
    }

    /// Where Concierge's extension is loaded from.
    #[must_use]
    pub fn extension(&self) -> &Path {
        &self.extension
    }

    /// What a Task's session would offer, read without starting one: the
    /// models Pi lists in `directory`, the one a session that names none
    /// runs on marked `isDefault`, the thinking level it runs each at
    /// under [`DEFAULT_EFFORT_KEY`](ensemblr_harness::DEFAULT_EFFORT_KEY),
    /// and Pi's slash commands. The `pi` it starts takes no message and
    /// keeps no session; it loads none of Concierge's extension and Skills,
    /// and is never moved off its model.
    ///
    /// # Errors
    ///
    /// The [`StartError`]s of [`Backend::start`], [`StartError::NotLoggedIn`]
    /// included.
    pub async fn offered(&self, directory: &Path) -> Result<SessionOptions, StartError> {
        self.offered_with(&SpawnSettings::new(directory)).await
    }

    /// [`PiBackend::offered`] in `settings.working_directory`, the process
    /// run as `settings` say: their
    /// [`environment`](SpawnSettings::environment) on top, say.
    ///
    /// # Errors
    ///
    /// As [`PiBackend::offered`].
    pub async fn offered_with(
        &self,
        settings: &SpawnSettings,
    ) -> Result<SessionOptions, StartError> {
        let arguments = vec!["--mode".into(), "rpc".into(), "--no-session".into()];
        let id = SessionStart::new_session().session_id();
        let mut session = spawn(self, settings, id, arguments).await?;
        let offer = match read_offer(&mut session, settings).await {
            Ok(offer) => offer,
            // Dropping the session kills the process.
            Err(Step::Failed(error)) => return Err(error),
            Err(Step::Exited) => return Err(exited(session).await),
        };
        if let Err(error) = session.stop().await {
            tracing::debug!(%error, "the probe's pi didn't stop cleanly");
        }
        Ok(offer.options)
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
    match handshake(&mut session, &settings).await {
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
        ensemblr_harness::mcp_servers(&settings.mcp_configs, "Pi", config::pi_server).await;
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
    // The caller's word stands over everything above (phase 6, D1).
    apply_environment(&mut command, &settings.environment);
    let home = launch_home(&command);
    let child = command.spawn().map_err(spawn_error)?;
    let (process, stdout, stdin) = HarnessProcess::attach(child, "pi", backend.ledger.clone())
        .await
        .ok_or_else(|| spawn_error(io::Error::other("pi's pipes weren't set up")))?;
    let paths = Paths {
        working_directory: settings.working_directory.clone(),
        home,
    };
    let translator = Translator::new(id.to_string(), paths);
    Ok(PiSession::attach(process, stdout, stdin, id, translator))
}

/// The `HOME` Pi gets, which its `~` paths start from: the one `command`
/// sets or removes, else the daemon's own.
fn launch_home(command: &tokio::process::Command) -> Option<PathBuf> {
    command
        .as_std()
        .get_envs()
        .filter(|(name, _)| *name == "HOME")
        .last()
        .map_or_else(
            || std::env::var_os("HOME").map(PathBuf::from),
            |(_, value)| value.map(PathBuf::from),
        )
}

/// What a new process offers.
struct Offer {
    /// Its models, with Pi's defaults marked, and its slash commands.
    options: SessionOptions,
    /// Each model's context window, by its value.
    windows: HashMap<String, u64>,
    /// The model a session runs on: Pi's own, or the first model when Pi's
    /// is Anthropic's or one it has no credentials for.
    model: String,
    /// Whether Pi has to be moved to `model` first.
    moves: bool,
}

/// Reads the session's state, models and slash commands. The defaults are
/// marked only where `settings` leave them to Pi: the model when they name
/// none, the thinking level when they name none.
async fn read_offer(session: &mut PiSession, settings: &SpawnSettings) -> Result<Offer, Step> {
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
    let moves = current.is_none();
    let model = match current {
        Some(model) => model,
        // Pi's default is Anthropic's, or none it has credentials for.
        None => models
            .options
            .first()
            .ok_or(Step::Failed(StartError::NotLoggedIn))?
            .value
            .clone(),
    };
    let default = settings.model.is_none().then_some(model.as_str());
    let thinking = state
        .get("thinkingLevel")
        .and_then(Value::as_str)
        .filter(|_| settings.effort.is_none());
    Ok(Offer {
        options: SessionOptions {
            models: options::with_defaults(models.options, default, thinking),
            commands,
        },
        windows,
        model,
        moves,
    })
}

/// Reads what the session offers, and moves it off a model it can't run
/// on.
async fn handshake(session: &mut PiSession, settings: &SpawnSettings) -> Result<(), Step> {
    let offer = read_offer(session, settings).await?;
    if offer.moves {
        session.switch_model(&offer.model).await?;
    }
    let names = offer
        .options
        .commands
        .iter()
        .map(|command| command.name.clone())
        .collect();
    session.options = offer.options;
    session.default_model = Some(offer.model.clone());
    session.translator.attach(offer.model, offer.windows, names);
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
async fn exited(mut session: PiSession) -> StartError {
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

#[async_trait::async_trait]
impl Session for PiSession {
    /// Returns whether denial text reaches this driver's model.
    fn refusal_reaches_model(&self) -> bool {
        true
    }

    /// Returns whether this process has been retired and must start no turn.
    fn retired(&self) -> bool {
        false
    }

    /// Returns this driver's supported activity operations.
    fn capabilities(&self) -> ensemblr_harness::SessionCapabilities {
        ensemblr_harness::SessionCapabilities::default()
    }

    /// Returns the conversation id this Session holds.
    fn session_id(&self) -> SessionId {
        self.session_id
    }

    /// Returns the next event, or `None` after the process ends; cancellation loses no event.
    async fn next_event(&mut self) -> Option<Event> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Some(event);
            }
            let outputs = if let Some(incoming) = self.incoming.recv().await {
                self.translator.incoming(incoming)
            } else {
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
    async fn send_user_message(&mut self, text: &str) -> Result<(), SessionError> {
        let sent = if lock(&self.waiting).is_none() {
            Err(SessionError::Exited)
        } else {
            let outputs = self.translator.user_message(text);
            self.deliver(outputs)
        };
        sent
    }

    /// Adds the message to the run going on (`steer`), which Pi takes in
    /// once the tool calls in progress finish; with no turn running it
    /// starts one.
    async fn steer(&mut self, text: &str) -> Result<(), SessionError> {
        match self.translator.steer(text) {
            Some((id, command)) => {
                self.send_request(id, &command, REQUEST_TIMEOUT)?.await?;
                self.translator.steered(text);
                Ok(())
            }
            None => self.send_user_message(text).await,
        }
    }

    /// Aborts the run, and waits until Pi has wound it down.
    async fn interrupt(&mut self) -> Result<(), SessionError> {
        match self.translator.interrupt() {
            Some((id, message)) => {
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
    async fn stop_background(&mut self, _id: &str) -> Result<(), SessionError> {
        Err(SessionError::Refused(
            "Pi has no Subagents; interrupt the turn instead".to_owned(),
        ))
    }

    /// Pi has no permission modes: Concierge's extension asks about every
    /// call, and the daemon decides by the Task's Approval mode.
    async fn set_permission_mode(&mut self, _mode: PermissionMode) -> Result<(), SessionError> {
        Ok(())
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

    /// Applies `level` to subsequent turns, or returns the control failure.
    async fn set_thinking_level(&mut self, level: ThinkingLevel) -> Result<(), SessionError> {
        let fields = json!({"level": level.word()});
        self.request("set_thinking_level", fields, REQUEST_TIMEOUT)?
            .await
            .map(drop)
    }

    /// Returns the models and commands offered by this Session.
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

    /// Answers `request` with `decision`, or returns an unknown-request or transport failure.
    async fn answer_permission(
        &mut self,
        request: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> Result<(), SessionError> {
        let answered = self
            .translator
            .answer(request, &decision)
            .and_then(|outputs| self.deliver(outputs));
        answered
    }

    /// Returns whether this Session's process has exited.
    fn has_exited(&mut self) -> bool {
        self.process.has_exited()
    }

    /// Pi ends when its stdin does.
    async fn stop(&mut self) -> Result<Exit, SessionError> {
        self.process.stop().await
    }

    /// Terminates the process group and returns its exit or a failure; the caller drops the Session next.
    async fn terminate(&mut self) -> Result<Exit, SessionError> {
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
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use ensemblr_base::{SessionId, ThinkingLevel};
    use ensemblr_harness::{Backend, Session, SessionStart, SpawnSettings, StartError};
    use serde_json::json;

    use super::{PiBackend, launch_home, session_not_found};
    use crate::pi::Pi;

    #[test]
    fn pis_home_is_the_one_its_launch_sets_or_removes() {
        let mut command = tokio::process::Command::new("pi");
        command.env("HOME", "/daemon").env("HOME", "/workspace");
        assert_eq!(launch_home(&command), Some("/workspace".into()));
        command.env_remove("HOME");
        assert_eq!(launch_home(&command), None);
    }

    fn id() -> SessionId {
        "28a5b85d-1e6e-45f4-a642-61ac2d4563c8".parse().unwrap()
    }

    /// A `pi` in `directory` that writes its arguments to `args` and its
    /// commands to `stdin` there, and answers as Pi does on a Claude model
    /// at `medium` with two other models listed.
    fn fake_pi(directory: &Path) -> Pi {
        let program = directory.join("pi");
        let script = r#"#!/bin/sh
echo "$*" >>"$(dirname "$0")/args"
printf '%s|%s\n' "${PI_SKIP_VERSION_CHECK-unset}" "${PI_PROBE-unset}" >"$(dirname "$0")/env"
model='{"provider":"anthropic","id":"claude-x","name":"Claude X"}'
luna='{"provider":"openai","id":"luna","name":"Luna","reasoning":true}'
sol='{"provider":"openai","id":"sol","name":"Sol","reasoning":false}'
while IFS= read -r line; do
	printf '%s\n' "$line" >>"$(dirname "$0")/stdin"
	id=$(printf '%s' "$line" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
	kind=$(printf '%s' "$line" | sed -n 's/.*"type":"\([^"]*\)".*/\1/p')
	case "$kind" in
	get_state) data="{\"model\":$model,\"thinkingLevel\":\"medium\"}" ;;
	get_available_models) data="{\"models\":[$model,$luna,$sol]}" ;;
	get_commands) data='{"commands":[]}' ;;
	*) data='{}' ;;
	esac
	printf '{"id":"%s","type":"response","command":"%s","success":true,"data":%s}\n' "$id" "$kind" "$data"
done
"#;
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        Pi::at(program)
    }

    /// The `(value, isDefault, default level)` of each model offered.
    fn defaults(
        models: &[ensemblr_harness::ModelOption],
    ) -> Vec<(&str, bool, Option<ThinkingLevel>)> {
        models
            .iter()
            .map(|model| {
                let marked = model.extra.get("isDefault") == Some(&json!(true));
                (model.value.as_str(), marked, model.default_level())
            })
            .collect()
    }

    #[tokio::test]
    async fn the_probe_reads_pis_defaults_without_a_session_a_message_or_a_model_switch() {
        let directory = tempfile::tempdir().unwrap();
        let backend = PiBackend::new(
            fake_pi(directory.path()),
            "/nonexistent/concierge.ts".into(),
            directory.path().join("pi-home"),
        );

        let offered = backend.offered(directory.path()).await.unwrap();

        assert_eq!(
            defaults(&offered.models),
            [
                ("openai/luna", true, Some(ThinkingLevel::Medium)),
                ("openai/sol", false, None)
            ]
        );
        let args = fs::read_to_string(directory.path().join("args")).unwrap();
        assert_eq!(args.trim(), "--mode rpc --no-session");
        let stdin = fs::read_to_string(directory.path().join("stdin")).unwrap();
        assert!(
            !stdin.contains("set_model") && !stdin.contains("prompt"),
            "{stdin}"
        );
        assert!(!directory.path().join("pi-home").exists());
    }

    #[tokio::test]
    async fn a_session_that_names_its_model_and_level_marks_no_default() {
        let directory = tempfile::tempdir().unwrap();
        let backend = PiBackend::new(
            fake_pi(directory.path()),
            "/nonexistent/concierge.ts".into(),
            directory.path().join("pi-home"),
        );
        let settings = SpawnSettings {
            model: Some("openai/sol".to_owned()),
            effort: Some(ThinkingLevel::High),
            ..SpawnSettings::new(directory.path())
        };

        let mut session = backend
            .start(&settings, SessionStart::New(id()))
            .await
            .unwrap();

        assert_eq!(
            defaults(&session.options().models),
            [("openai/luna", false, None), ("openai/sol", false, None)]
        );
        session.stop().await.unwrap();
    }

    #[tokio::test]
    async fn a_session_that_names_neither_marks_the_model_pi_moved_it_to() {
        let directory = tempfile::tempdir().unwrap();
        let backend = PiBackend::new(
            fake_pi(directory.path()),
            "/nonexistent/concierge.ts".into(),
            directory.path().join("pi-home"),
        );

        let mut session = backend
            .start(
                &SpawnSettings::new(directory.path()),
                SessionStart::New(id()),
            )
            .await
            .unwrap();

        assert_eq!(
            defaults(&session.options().models),
            [
                ("openai/luna", true, Some(ThinkingLevel::Medium)),
                ("openai/sol", false, None)
            ]
        );
        let stdin = fs::read_to_string(directory.path().join("stdin")).unwrap();
        assert!(stdin.contains("set_model"), "{stdin}");
        session.stop().await.unwrap();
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

    #[tokio::test]
    async fn the_sessions_environment_goes_on_top_of_pis_own() {
        let directory = tempfile::tempdir().unwrap();
        let backend = PiBackend::new(
            fake_pi(directory.path()),
            "/nonexistent/concierge.ts".into(),
            directory.path().join("pi-home"),
        );
        let settings = SpawnSettings {
            environment: vec![
                ("PI_SKIP_VERSION_CHECK".into(), None),
                ("PI_PROBE".into(), Some("set".into())),
            ],
            ..SpawnSettings::new(directory.path())
        };

        let mut session = backend
            .start(&settings, SessionStart::New(id()))
            .await
            .unwrap();

        let environment = fs::read_to_string(directory.path().join("env")).unwrap();
        assert_eq!(environment.trim(), "unset|set");
        session.stop().await.unwrap();
    }

    #[tokio::test]
    async fn a_steer_goes_into_the_turn_that_runs_and_starts_one_otherwise() {
        let directory = tempfile::tempdir().unwrap();
        let backend = PiBackend::new(
            fake_pi(directory.path()),
            "/nonexistent/concierge.ts".into(),
            directory.path().join("pi-home"),
        );
        let mut session = backend
            .start(
                &SpawnSettings::new(directory.path()),
                SessionStart::New(id()),
            )
            .await
            .unwrap();

        session.steer("first").await.unwrap();
        session.steer("more").await.unwrap();

        let stdin = fs::read_to_string(directory.path().join("stdin")).unwrap();
        let sent: Vec<(String, String)> = stdin
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .filter(|command| matches!(command["type"].as_str(), Some("prompt" | "steer")))
            .map(|command| {
                let text = |field: &str| command[field].as_str().unwrap_or_default().to_owned();
                (text("type"), text("message"))
            })
            .collect();
        assert_eq!(
            sent,
            [
                ("prompt".to_owned(), "first".to_owned()),
                ("steer".to_owned(), "more".to_owned())
            ]
        );
        session.stop().await.unwrap();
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
