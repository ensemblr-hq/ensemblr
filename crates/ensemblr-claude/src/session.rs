//! [`CliBackend`]: the [`Backend`] over the user's `claude` CLI.

mod activity;
mod chain;
mod pipes;

use std::future::Future;
use std::io;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_base::{Model, SessionId, ThinkingLevel};
use ensemblr_harness::{
    Backend, BackgroundStop, BranchPoint, Event, Exit, GoalCapability, GroupLedger, HarnessProcess,
    LoginStatus, PendingBackgroundOutput, PendingMcpStatus, PendingTitle, PermissionDecision,
    PermissionRequestId, Session, SessionCapabilities, SessionError, SessionOptions, SessionStart,
    SpawnSettings, StartError, apply_environment, await_reply, check_working_directory, lock,
};
use serde_json::Value;
use tokio::process::ChildStdout;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::cli::{Cli, OptionalFlags};
use crate::command::{self, Opening};
use crate::compact_window::{self, CompactWindow};
use crate::incoming::Runs;
use crate::mcp_status;
use crate::outgoing::{self, Request};
use crate::shell::ShellGate;
use crate::tracker::Tracker;
use chain::Chain;
use pipes::Pending;

/// How long a new process gets to answer the `initialize` handshake. Its
/// `SessionStart` hooks run first, and a user can have slow ones.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(60);

/// How long a start that failed waits for the rest of stdout: something
/// `claude` left running can hold the pipe open.
const REPORT_WAIT: Duration = Duration::from_secs(1);

/// How long Claude Code gets to answer any other control request.
const CONTROL_TIMEOUT: Duration = Duration::from_secs(30);

/// How long Claude Code gets to answer `get_settings` while the session
/// starts. It answers at once; a `claude` that doesn't only costs the
/// composer the name of its default effort, so the start waits no longer.
const SETTINGS_TIMEOUT: Duration = Duration::from_secs(5);

/// Maximum wait for a background activity control reply.
const ACTIVITY_CONTROL_TIMEOUT: Duration = Duration::from_secs(5);

/// How long Claude Code gets to title a session. It asks a model, so this
/// is a round trip to the API.
const TITLE_TIMEOUT: Duration = Duration::from_secs(60);

/// The most characters of a description a title request sends: as much of
/// the first prompt as Claude Code reads when it titles its own sessions.
const TITLE_DESCRIPTION: usize = 1000;

/// The [`Backend`] over the user's `claude` CLI: one long-lived process per
/// session, spoken to in stream-json.
#[derive(Debug, Clone)]
pub struct CliBackend {
    cli: Cli,
    ledger: Option<Arc<dyn GroupLedger>>,
    /// Whether every session asks for its settings at start, for the window
    /// it compacts at.
    reads_compact_window: bool,
}

impl CliBackend {
    /// A backend that runs `cli`.
    #[must_use]
    pub const fn new(cli: Cli) -> Self {
        Self {
            cli,
            ledger: None,
            reads_compact_window: false,
        }
    }

    /// Asks every session's `claude` for its settings as it starts, so its
    /// answers and results state the window it compacts at
    /// (`autoCompactWindow`, ADR 0176). Without it only a session left at
    /// Claude Code's own effort asks, and finds the window that way.
    #[must_use]
    pub const fn reading_compact_window(mut self) -> Self {
        self.reads_compact_window = true;
        self
    }

    /// Tells `ledger` about the process group of every `claude` it starts,
    /// until the process is reaped.
    #[must_use]
    pub fn with_ledger(mut self, ledger: Arc<dyn GroupLedger>) -> Self {
        self.ledger = Some(ledger);
        self
    }

    /// The CLI it runs.
    #[must_use]
    pub const fn cli(&self) -> &Cli {
        &self.cli
    }

    /// The models and slash commands Claude Code offers a session run as
    /// `settings` say, which it answers its handshake with. The process it
    /// starts for that gets no message, so it costs no API usage and leaves no
    /// conversation.
    ///
    /// # Errors
    ///
    /// The [`StartError`]s of [`Backend::start`].
    pub async fn offered_with(
        &self,
        settings: &SpawnSettings,
    ) -> Result<SessionOptions, StartError> {
        let mut session = self.start(settings, SessionStart::new_session()).await?;
        let options = session.options().clone();
        if let Err(error) = session.stop().await {
            tracing::debug!(%error, "the probe's claude didn't stop cleanly");
        }
        Ok(options)
    }
}

impl Backend for CliBackend {
    type Session = CliSession;

    /// Spawns `claude`, then runs the `initialize` handshake and the login
    /// check side by side.
    fn start(
        &self,
        settings: &SpawnSettings,
        start: SessionStart,
    ) -> impl Future<Output = Result<CliSession, StartError>> + Send {
        start_session(self, settings, start.into())
    }

    /// Resumes `from` as a fork under `new` that keeps the conversation up
    /// to and including the chain entry `at` (`--fork-session
    /// --resume-session-at`).
    fn branch(
        &self,
        settings: &SpawnSettings,
        from: SessionId,
        at: BranchPoint,
        new: SessionId,
    ) -> impl Future<Output = Result<CliSession, StartError>> + Send {
        let opening = Opening::Fork { from, at, new };
        start_session(self, settings, opening)
    }
}

/// The value `name` has in the environment a process started with
/// `settings` gets: the caller's word, the last one standing, else this
/// process's own.
fn inherited_variable(settings: &SpawnSettings, name: &str) -> Option<String> {
    match settings
        .environment
        .iter()
        .rev()
        .find(|(set, _)| set == name)
    {
        Some((_, value)) => value
            .as_ref()
            .and_then(|value| value.to_str())
            .map(str::to_owned),
        None => std::env::var(name).ok(),
    }
}

/// Starts the opening through this backend with the requested spawn settings.
///
/// The session has its own process group so it can stop descendants too.
/// The handshake proceeds if the login probe fails. Claude reports any login
/// failure again on the stream.
///
/// # Errors
///
/// Returns the startup problem if the directory, process, login or handshake fails.
async fn start_session(
    backend: &CliBackend,
    settings: &SpawnSettings,
    opening: Opening,
) -> Result<CliSession, StartError> {
    let cli = &backend.cli;
    let ledger = backend.ledger.clone();
    let directory = &settings.working_directory;
    check_working_directory(directory).await?;

    let (flags, version) = tokio::join!(cli.optional_flags(), cli.version());
    let flags = flags.unwrap_or_else(|error| {
        tracing::debug!(%error, "couldn't tell which optional flags claude has");
        OptionalFlags::default()
    });
    let version = version
        .inspect_err(|error| tracing::debug!(%error, "couldn't detect Claude's version"))
        .ok();
    let support = activity::support(version);
    let memory_settings = crate::memory::applied(settings);
    let settings = &*memory_settings;
    let shell = ShellGate::of(settings, version);
    let settings = &*shell.applied(settings)?;
    let mut command = cli.command_through(settings.wrapper.as_ref());
    let session_id = opening.session_id();
    command
        .args(command::arguments(settings, opening, flags))
        .envs(command::ENVIRONMENT)
        .current_dir(directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);
    apply_environment(&mut command, &settings.environment);
    if !settings.native_memory {
        command.env("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1");
    }
    let spawn_error = |source| StartError::Spawn {
        program: cli.program().to_owned(),
        source,
    };
    let child = command.spawn().map_err(spawn_error)?;
    let (process, stdout, stdin) = HarnessProcess::attach(child, "claude", ledger)
        .await
        .ok_or_else(|| spawn_error(io::Error::other("claude's pipes weren't set up")))?;
    let initialize = Request::Initialize {
        gate: settings.gate_tool_calls,
        skill_hook: shell == ShellGate::Hooks,
        per_task_stop: support.interrupt_spares_background,
    };
    let mut session = CliSession::attach(process, stdout, stdin, session_id, support, initialize);

    let (login, handshake) = tokio::join!(
        cli.login_status_with(&settings.environment, directory),
        session.control(session.initialize.clone(), HANDSHAKE_TIMEOUT),
    );
    match login {
        Ok(LoginStatus::LoggedIn) => {}
        Ok(LoginStatus::LoggedOut) => return Err(StartError::NotLoggedIn),
        Err(error) => tracing::warn!(%error, "couldn't check the Claude Code login; going ahead"),
    }
    match handshake {
        Ok(answer) => {
            session.options = Tracker::from_handshake(&answer);
            if settings.effort.is_none() || backend.reads_compact_window {
                session.learn_settings(settings).await;
            }
            Ok(session)
        }
        Err(SessionError::Exited) => match session.stop().await {
            Ok(Exit { code, stderr }) => Err(StartError::Exited {
                code,
                stderr: with_reasons_last(&stderr, &session.reported_errors().await),
            }),
            Err(error) => Err(StartError::Handshake(error)),
        },
        Err(error) => Err(StartError::Handshake(error)),
    }
}

/// A running `claude` process and the Claude Code session it holds.
///
/// Dropping it kills the process and everything it started;
/// [`Session::stop`] lets it exit cleanly first.
#[derive(Debug)]
pub struct CliSession {
    session_id: SessionId,
    process: HarnessProcess,
    events: mpsc::UnboundedReceiver<Event>,
    pending: Arc<Mutex<Pending>>,
    stdout_reader: JoinHandle<()>,
    runs: Arc<Mutex<Runs>>,
    requests_sent: u64,
    run_open: bool,
    interrupt_at_start: bool,
    /// The models and slash commands it offers.
    options: Tracker,
    support: SessionCapabilities,
    initialize: Request,
    /// The conversation's last entry, where a branch at the next prompt
    /// forks.
    chain: Chain,
    /// The window it compacts at, which its answers and results state.
    compact_window: CompactWindow,
}

impl CliSession {
    /// Returns the errors of the failed `result`s still unread from a process
    /// that has exited, waiting at most [`REPORT_WAIT`] for the last of them.
    async fn reported_errors(&mut self) -> Vec<String> {
        let mut errors = Vec::new();
        let _cut_short = tokio::time::timeout(REPORT_WAIT, async {
            while let Some(event) = self.events.recv().await {
                if let Event::Result(result) = event
                    && result.is_error
                {
                    errors.extend(result.errors);
                }
            }
        })
        .await;
        errors
    }

    /// Creates a Session from the attached process, its pipes, id, capabilities,
    /// and initialization request. The stdout reader keeps a weak stdin sender
    /// so the Session controls its lifetime.
    fn attach(
        process: HarnessProcess,
        stdout: ChildStdout,
        stdin: mpsc::WeakUnboundedSender<String>,
        session_id: SessionId,
        support: SessionCapabilities,
        initialize: Request,
    ) -> Self {
        let pending = Arc::new(Mutex::new(Pending {
            gated_shell: matches!(
                initialize,
                Request::Initialize {
                    skill_hook: true,
                    ..
                }
            ),
            ..Pending::default()
        }));
        let runs = Arc::default();
        let (events, received) = mpsc::unbounded_channel();
        Self {
            session_id,
            process,
            stdout_reader: tokio::spawn(pipes::read_stdout(
                stdout,
                events,
                Arc::clone(&pending),
                stdin,
                Arc::clone(&runs),
            )),
            runs,
            events: received,
            pending,
            requests_sent: 0,
            run_open: false,
            interrupt_at_start: false,
            options: Tracker::default(),
            support,
            initialize,
            chain: Chain::default(),
            compact_window: CompactWindow::default(),
        }
    }

    /// Queues a line for stdin.
    fn send(&self, line: String) -> Result<(), SessionError> {
        if lock(&self.pending).closed {
            return Err(SessionError::Exited);
        }
        self.process.send(line)
    }

    /// Sends a control request and waits up to `timeout` for its answer.
    async fn control(
        &mut self,
        request: Request,
        timeout: Duration,
    ) -> Result<Value, SessionError> {
        self.send_control(request, timeout)?.await
    }

    /// Queues `request` for task `id` and returns its detached control reply.
    /// Hold the run check through enqueueing so stdout cannot record a
    /// replacement between the check and dispatch.
    ///
    /// # Errors
    ///
    /// Returns a run-gone error on a `run` mismatch or a transport failure.
    fn send_background_control(
        &mut self,
        id: &str,
        run: Option<&str>,
        request: Request,
    ) -> Result<impl Future<Output = Result<Value, SessionError>> + Send + 'static, SessionError>
    {
        let runs = Arc::clone(&self.runs);
        let current = lock(&runs);
        if current.get(id) != run {
            return Err(SessionError::BackgroundRunGone);
        }
        self.send_control(request, ACTIVITY_CONTROL_TIMEOUT)
    }

    /// Repeats the same initialization to request a fresh membership snapshot.
    /// Current SDK hosts send the snapshot after the control reply. The normal
    /// event stream receives it independently of this best-effort request.
    fn refresh_background(&mut self) {
        let answer = self.send_control(self.initialize.clone(), ACTIVITY_CONTROL_TIMEOUT);
        match answer {
            Ok(answer) => {
                tokio::spawn(async move {
                    if let Err(error) = answer.await {
                        tracing::debug!(%error, "couldn't refresh Claude Code's background work");
                    }
                });
            }
            Err(error) => tracing::debug!(%error, "couldn't request Claude Code's background work"),
        }
    }

    /// Repeats an early Stop without holding up or changing cancellation of the event stream.
    fn repeat_interrupt(&mut self) {
        match self.send_control(Request::Interrupt, CONTROL_TIMEOUT) {
            Ok(answer) => {
                tokio::spawn(async move {
                    if let Err(error) = answer.await {
                        tracing::warn!(%error, "couldn't repeat an early Claude Code interrupt");
                    }
                });
            }
            Err(error) => tracing::warn!(%error, "couldn't send an early Claude Code interrupt"),
        }
    }

    /// Asks Claude Code for its settings: the window it compacts at, and,
    /// for a session left at its own effort, which effort it sends with the
    /// session's model, which marks the models that stand for that model.
    /// Only `claude` knows: both come from the user's settings, and the
    /// effort from the account and the model too. A `claude` that can't say
    /// leaves the models and the window as they are.
    async fn learn_settings(&mut self, settings: &SpawnSettings) {
        match self.control(Request::GetSettings, SETTINGS_TIMEOUT).await {
            Ok(answer) => {
                if settings.effort.is_none() {
                    self.options.note_default_effort(&answer);
                }
                let inherited = inherited_variable(settings, compact_window::VARIABLE);
                self.compact_window = CompactWindow::from_settings(&answer, inherited.as_deref());
            }
            Err(error) => {
                tracing::debug!(%error, "claude didn't say what its settings are");
            }
        }
    }

    /// Sends the control `request` and returns the wait for its answer, up to
    /// `timeout`. The wait doesn't borrow the session, and the request is
    /// forgotten however it ends, even when the caller gives up before
    /// `timeout` does.
    fn send_control(
        &mut self,
        request: Request,
        timeout: Duration,
    ) -> Result<impl Future<Output = Result<Value, SessionError>> + Send + 'static, SessionError>
    {
        self.requests_sent += 1;
        let id = format!("concierge-{}", self.requests_sent);
        let (sender, answer) = oneshot::channel();
        {
            let mut pending = lock(&self.pending);
            if pending.closed {
                return Err(SessionError::Exited);
            }
            pending.controls.insert(id.clone(), sender);
        }
        let forget = Forget {
            pending: Arc::clone(&self.pending),
            id: id.clone(),
        };
        self.send(outgoing::control_request(&id, request))?;
        Ok(async move {
            let _forget = forget;
            await_reply(answer, timeout)
                .await?
                .map_err(SessionError::Refused)
        })
    }
}

#[async_trait::async_trait]
impl Session for CliSession {
    /// Returns whether denial text reaches this driver's model.
    fn refusal_reaches_model(&self) -> bool {
        true
    }

    /// Returns whether this process has been retired and must start no turn.
    fn retired(&self) -> bool {
        false
    }

    /// Returns the conversation id this Session holds.
    fn session_id(&self) -> SessionId {
        self.session_id
    }

    /// Returns the next event, or `None` after the process ends; cancellation loses no event.
    async fn next_event(&mut self) -> Option<Event> {
        let mut event = self.events.recv().await?;
        match &event {
            Event::Init(_) => {
                self.run_open = true;
                if std::mem::take(&mut self.interrupt_at_start) {
                    self.repeat_interrupt();
                }
            }
            Event::Result(_) => {
                self.run_open = false;
                self.interrupt_at_start = false;
            }
            _ => {}
        }
        self.chain.note(&mut event);
        self.options.observe(&event);
        self.compact_window.apply(&mut event);
        Some(event)
    }

    /// Queues the message; the stdin writer sends it.
    async fn send_user_message(&mut self, text: &str) -> Result<(), SessionError> {
        self.interrupt_at_start = false;
        self.send(outgoing::user_message(text))
    }

    /// Interrupts the current or not-yet-started turn, or returns the control failure.
    async fn interrupt(&mut self) -> Result<(), SessionError> {
        self.interrupt_at_start = !self.run_open;
        self.control(Request::Interrupt, CONTROL_TIMEOUT)
            .await
            .map(drop)
    }

    /// Stops the task identified by `id`. A task that already left is done.
    ///
    /// # Errors
    ///
    /// Returns other refusals and transport failures.
    async fn stop_background(&mut self, id: &str) -> Result<(), SessionError> {
        let run = lock(&self.runs).get(id).map(str::to_owned);
        self.stop_background_run(id, run.as_deref()).await.map(drop)
    }

    /// Stops task `id` only while the expected Harness `run` owns it.
    /// Reports a missing or replaced run without sending a Stop.
    ///
    /// # Errors
    ///
    /// Returns other refusals and transport failures.
    async fn stop_background_run(
        &mut self,
        id: &str,
        run: Option<&str>,
    ) -> Result<BackgroundStop, SessionError> {
        let reply =
            match self.send_background_control(id, run, Request::StopBackground(id.to_owned())) {
                Ok(answer) => answer.await,
                Err(SessionError::BackgroundRunGone) => return Ok(BackgroundStop::RunGone),
                Err(error) => return Err(error),
            };
        if matches!(reply, Err(SessionError::Timeout(_))) && self.support.read_output {
            self.refresh_background();
        }
        activity::stop_result(id, reply).map(|()| BackgroundStop::Sent)
    }

    /// Moves the foreground command of the tool call `call` to the background.
    /// Returns whether Claude Code found it there.
    ///
    /// # Errors
    ///
    /// Returns a refusal, a reply that says neither or a transport failure.
    async fn move_to_background(&mut self, call: &str) -> Result<bool, SessionError> {
        let request = Request::MoveToBackground(call.to_owned());
        activity::moved(self.control(request, ACTIVITY_CONTROL_TIMEOUT).await)
    }

    /// Requests the plain-text tail for task `id`, including after it ends.
    ///
    /// # Errors
    ///
    /// The request or its reply may fail if the task is unknown or the transport is gone.
    fn request_background_output(
        &mut self,
        id: &str,
    ) -> Result<PendingBackgroundOutput, SessionError> {
        let run = lock(&self.runs).get(id).map(str::to_owned);
        self.request_background_output_run(id, run.as_deref())
    }

    /// Requests a detached output reply for task `id` and Harness `run`.
    ///
    /// # Errors
    ///
    /// Returns a run-gone error if replaced before dispatch or reply, or a control failure.
    fn request_background_output_run(
        &mut self,
        id: &str,
        run: Option<&str>,
    ) -> Result<PendingBackgroundOutput, SessionError> {
        let answer =
            self.send_background_control(id, run, Request::BackgroundOutput(id.to_owned()))?;
        let runs = Arc::clone(&self.runs);
        let id = id.to_owned();
        let run = run.map(str::to_owned);
        Ok(Box::pin(async move {
            let reply = answer.await;
            if lock(&runs).get(&id) != run.as_deref() {
                return Err(SessionError::BackgroundRunGone);
            }
            activity::output(reply)
        }))
    }

    /// Reports what the version supports and whether the Session offers /goal.
    fn capabilities(&self) -> SessionCapabilities {
        SessionCapabilities {
            goal: if self.options.offers_goal() {
                GoalCapability::SlashCommand
            } else {
                GoalCapability::None
            },
            ..self.support
        }
    }

    /// Applies `model` to subsequent turns, or returns an invalid-model or control failure.
    async fn set_model(&mut self, model: Option<&str>) -> Result<(), SessionError> {
        let model = model
            .map(|name| {
                Model::new(name)
                    .map(|model| model.as_str().to_owned())
                    .map_err(|invalid| SessionError::InvalidModel(invalid.0))
            })
            .transpose()?;
        self.control(Request::SetModel(model), CONTROL_TIMEOUT)
            .await
            .map(drop)
    }

    /// Applies `level` to subsequent turns, or returns the control failure.
    async fn set_thinking_level(&mut self, level: ThinkingLevel) -> Result<(), SessionError> {
        self.control(Request::SetEffort(level), CONTROL_TIMEOUT)
            .await
            .map(drop)
    }

    /// Returns the models and commands offered by this Session.
    fn options(&self) -> &SessionOptions {
        self.options.options()
    }

    /// Requests a title for `description`, returning a detached reply or a request failure.
    fn request_title(&mut self, description: &str) -> Result<PendingTitle, SessionError> {
        let description = description.chars().take(TITLE_DESCRIPTION).collect();
        let answer = self.send_control(Request::GenerateTitle(description), TITLE_TIMEOUT)?;
        Ok(Box::pin(async move {
            answer.await.map(|payload| {
                payload
                    .get("title")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|title| !title.is_empty())
                    .map(str::to_owned)
            })
        }))
    }

    /// Requests the loaded MCP servers, returning a detached reply or a request failure.
    fn request_mcp_status(&mut self) -> Result<PendingMcpStatus, SessionError> {
        let answer = self.send_control(Request::McpStatus, CONTROL_TIMEOUT)?;
        Ok(Box::pin(async move {
            answer.await.map(|payload| mcp_status::servers(&payload))
        }))
    }

    /// Queues `decision` on `request` for the stdin writer to send. Fails
    /// when the session has closed, nothing waits under that id or the line
    /// can't be queued.
    async fn answer_permission(
        &mut self,
        request: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> Result<(), SessionError> {
        let (gate, asked) = {
            let mut pending = lock(&self.pending);
            if pending.closed {
                return Err(SessionError::Exited);
            }
            (
                pending.gates.remove(request),
                pending.permissions.remove(request),
            )
        };
        if let Some(gated) = gate {
            return self.send(outgoing::gate_answer(request.as_str(), decision, gated));
        }
        let Some(asked) = asked else {
            return Err(SessionError::UnknownPermissionRequest(request.clone()));
        };
        self.send(outgoing::permission_answer(
            request.as_str(),
            decision,
            &asked,
        ))
    }

    /// Returns whether this Session's process has exited.
    fn has_exited(&mut self) -> bool {
        self.process.has_exited()
    }

    /// A print-mode session ends when its stdin does: the writer sends
    /// what's queued, closes stdin, and Claude Code finishes and exits.
    async fn stop(&mut self) -> Result<Exit, SessionError> {
        self.process.stop().await
    }

    /// Terminates the whole group, never the process alone: under a
    /// sandbox or a wrapper the process is not `claude` itself. If the
    /// process hasn't exited once the grace is over, the group is killed;
    /// if it has, what it left running is its own business, as after
    /// `stop`.
    async fn terminate(&mut self) -> Result<Exit, SessionError> {
        self.process.terminate().await
    }
}

impl Drop for CliSession {
    fn drop(&mut self) {
        // The process itself goes with `process`.
        self.stdout_reader.abort();
        // The reader may not have reached the end of stdout yet: the
        // process can be reaped first, or something it left running can
        // hold the pipe. A request still waiting would otherwise wait out
        // its whole timeout; it ends as `Exited`, as it would have.
        pipes::close(&self.pending);
    }
}

/// A control request the session waits on, forgotten when the wait ends.
/// An answer that arrives later has nobody to go to and is dropped.
struct Forget {
    pending: Arc<Mutex<Pending>>,
    id: String,
}

impl Drop for Forget {
    fn drop(&mut self) {
        lock(&self.pending).controls.remove(&self.id);
    }
}

/// Returns `stderr` with `reasons`, the errors of the `result` Claude Code
/// printed before it exited, as its last lines and no earlier. An error's
/// message ends with that last line, so a warning `claude` printed after the
/// reason, or a reason it printed only on stdout, doesn't hide why. A refusal
/// to resume another sign-in's session goes last of all, wherever `claude`
/// printed it: it says how to continue. An error of several lines is ordered
/// line by line.
fn with_reasons_last(stderr: &str, reasons: &[String]) -> String {
    let reasons: Vec<&str> = reasons.iter().flat_map(|reason| reason.lines()).collect();
    let (refusals, others): (Vec<&str>, Vec<&str>) = stderr
        .lines()
        .filter(|line| !reasons.contains(line))
        .chain(reasons.iter().copied())
        .partition(|line| line.contains(OTHER_SIGN_IN));
    others
        .into_iter()
        .chain(refusals)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `error` is Claude Code refusing to resume a session another
/// account or API key started, so starting it any other way under the same
/// id can't help. The reason in the error says how the user can continue.
///
/// Claude Code 2.1.341 and later print `Failed to resume session: This
/// session was started with …` and exit 1
/// (`tests/fixtures/resume-other-account.jsonl`).
#[must_use]
pub fn resume_refused(error: &StartError) -> bool {
    matches!(error, StartError::Exited { stderr, .. } if stderr.contains(OTHER_SIGN_IN))
}

/// How Claude Code starts its reason for that refusal.
const OTHER_SIGN_IN: &str = "This session was started with";

/// Whether `error` is Claude Code saying it has no conversation to resume
/// under the id `--resume` named, rather than failing to start for another
/// reason (phase 6, D8). A daemon that resumes a session fails on it with a
/// code, and never starts a fresh one in its place.
///
/// Claude Code 2.1.309 writes `No conversation found with session ID: <id>`
/// on stderr and exits 1 (`tests/fixtures/resume-not-found.stderr`).
#[must_use]
pub fn session_not_found(error: &StartError) -> bool {
    matches!(error, StartError::Exited { stderr, .. } if stderr.contains(NOT_FOUND))
}

/// What Claude Code says when `--resume` names no conversation it has.
const NOT_FOUND: &str = "No conversation found with session ID";
