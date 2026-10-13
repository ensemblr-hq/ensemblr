//! [`CliBackend`]: the [`Backend`] over the user's `claude` CLI.

mod pipes;

use std::future::{Future, ready};
use std::io::{self, ErrorKind};
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use concierge_core::{ClaudeSessionId, Model, ThinkingLevel};
use rustix::process::{Pid, Signal, kill_process_group};
use serde_json::Value;
use tokio::process::Child;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time;

use crate::backend::{Backend, Exit, PendingMcpStatus, PendingTitle, Session};
use crate::cli::{Cli, LoginStatus, OptionalFlags};
use crate::command;
use crate::error::{SessionError, StartError};
use crate::event::Event;
use crate::ledger::{GroupLedger, Registration};
use crate::mcp;
use crate::options::{SessionOptions, Tracker};
use crate::outgoing::{self, Request};
use crate::permission::{PermissionDecision, PermissionRequestId};
use crate::settings::{PermissionMode, SessionStart, SpawnSettings};
use pipes::{Pending, lock};

/// How long a new process gets to answer the `initialize` handshake. Its
/// `SessionStart` hooks run first, and a user can have slow ones.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(60);

/// How long Claude Code gets to answer any other control request.
const CONTROL_TIMEOUT: Duration = Duration::from_secs(30);

/// How long Claude Code gets to title a session. It asks a model, so this
/// is a round trip to the API.
const TITLE_TIMEOUT: Duration = Duration::from_secs(60);

/// The most characters of a description a title request sends: as much of
/// the first prompt as Claude Code reads when it titles its own sessions.
const TITLE_DESCRIPTION: usize = 1000;

/// How long a stopping process gets to exit by itself before it's killed.
const STOP_GRACE: Duration = Duration::from_secs(5);

/// How long a terminated process group gets to exit before it's killed.
const TERMINATE_GRACE: Duration = Duration::from_secs(2);

/// The [`Backend`] over the user's `claude` CLI: one long-lived process per
/// session, spoken to in stream-json.
#[derive(Debug, Clone)]
pub struct CliBackend {
    cli: Cli,
    ledger: Option<Arc<dyn GroupLedger>>,
}

impl CliBackend {
    /// A backend that runs `cli`.
    #[must_use]
    pub const fn new(cli: Cli) -> Self {
        Self { cli, ledger: None }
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
        start_session(&self.cli, self.ledger.clone(), settings, start)
    }
}

async fn start_session(
    cli: &Cli,
    ledger: Option<Arc<dyn GroupLedger>>,
    settings: &SpawnSettings,
    start: SessionStart,
) -> Result<CliSession, StartError> {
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

    // Asked once per `claude` binary, then remembered.
    let flags = cli.optional_flags().await.unwrap_or_else(|error| {
        tracing::debug!(%error, "couldn't tell which optional flags claude has");
        OptionalFlags::default()
    });
    let mut command = cli.command_through(settings.wrapper.as_ref());
    command
        .args(command::arguments(settings, start, flags))
        .envs(command::ENVIRONMENT)
        .current_dir(directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // A group of its own, so stopping a session also stops the MCP
        // servers, hooks and commands Claude Code started. Run from a
        // terminal, as in development, that makes it a background group: a
        // tool that reads /dev/tty stops until its own timeout. A daemon
        // under systemd or launchd has no terminal. A sandbox that starts
        // `claude` in its own session ends what runs inside it when its
        // own process dies.
        .process_group(0)
        .kill_on_drop(true);
    let spawn_error = |source| StartError::Spawn {
        program: cli.program().to_owned(),
        source,
    };
    let child = command.spawn().map_err(spawn_error)?;
    // Before anything can go wrong: a daemon that dies from here on leaves
    // the group on the ledger for the next one.
    let registration = register(ledger, child.id()).await;
    let mut session = CliSession::attach(child, start.session_id())
        .ok_or_else(|| spawn_error(io::Error::other("claude's pipes weren't set up")))?;
    session.registration = registration;

    let (login, handshake) = tokio::join!(
        cli.login_status(),
        session.control(Request::Initialize, HANDSHAKE_TIMEOUT),
    );
    match login {
        Ok(LoginStatus::LoggedIn) => {}
        // Dropping the session kills the process.
        Ok(LoginStatus::LoggedOut) => return Err(StartError::NotLoggedIn),
        // The in-stream error still reaches the user if the login is bad.
        Err(error) => tracing::warn!(%error, "couldn't check the Claude Code login; going ahead"),
    }
    match handshake {
        Ok(answer) => {
            session.options = Tracker::from_handshake(&answer);
            Ok(session)
        }
        Err(SessionError::Exited) => match session.stop().await {
            Ok(Exit { code, stderr }) => Err(StartError::Exited { code, stderr }),
            Err(error) => Err(StartError::Handshake(error)),
        },
        Err(error) => Err(StartError::Handshake(error)),
    }
}

/// Tells `ledger` of the group `group` leads, off the async threads: a
/// ledger writes a file and may ask the system about the process.
async fn register(
    ledger: Option<Arc<dyn GroupLedger>>,
    group: Option<u32>,
) -> Option<Registration> {
    let (ledger, group) = ledger.zip(group)?;
    match tokio::task::spawn_blocking(move || ledger.started(group)).await {
        Ok(registration) => Some(registration),
        Err(error) => {
            tracing::warn!(%error, "couldn't record claude's process group");
            None
        }
    }
}

/// A running `claude` process and the Claude Code session it holds.
///
/// Dropping it kills the process and everything it started;
/// [`Session::stop`] lets it exit cleanly first.
#[derive(Debug)]
pub struct CliSession {
    session_id: ClaudeSessionId,
    child: Child,
    /// Lines for the stdin writer. `None` once the session closed stdin.
    stdin: Option<mpsc::UnboundedSender<String>>,
    events: mpsc::UnboundedReceiver<Event>,
    pending: Arc<Mutex<Pending>>,
    stderr: Arc<Mutex<String>>,
    stdin_writer: JoinHandle<()>,
    stdout_reader: JoinHandle<()>,
    stderr_reader: JoinHandle<()>,
    requests_sent: u64,
    /// The models and slash commands it offers.
    options: Tracker,
    /// Its process group's entry on the daemon's ledger, if there is one.
    /// Dropped when the child is reaped, or with the session.
    registration: Option<Registration>,
}

impl CliSession {
    /// Takes over a freshly spawned child, or gives `None` if its pipes
    /// weren't set up.
    fn attach(mut child: Child, session_id: ClaudeSessionId) -> Option<Self> {
        let stdin = child.stdin.take()?;
        let stdout = child.stdout.take()?;
        let stderr = child.stderr.take()?;
        let pending = Arc::default();
        let tail = Arc::default();
        let (lines, unwritten) = mpsc::unbounded_channel();
        let (events, received) = mpsc::unbounded_channel();
        Some(Self {
            session_id,
            stdin_writer: tokio::spawn(pipes::write_stdin(stdin, unwritten)),
            // The reader only holds on weakly, so stdin closes when the
            // session lets go of it.
            stdout_reader: tokio::spawn(pipes::read_stdout(
                stdout,
                events,
                Arc::clone(&pending),
                lines.downgrade(),
            )),
            stderr_reader: tokio::spawn(pipes::read_stderr(stderr, Arc::clone(&tail))),
            child,
            stdin: Some(lines),
            events: received,
            pending,
            stderr: tail,
            requests_sent: 0,
            options: Tracker::default(),
            registration: None,
        })
    }

    /// Queues a line for stdin.
    fn send(&self, line: String) -> Result<(), SessionError> {
        if lock(&self.pending).closed {
            return Err(SessionError::Exited);
        }
        let stdin = self.stdin.as_ref().ok_or(SessionError::Exited)?;
        stdin.send(line).map_err(|_| SessionError::Exited)
    }

    /// Sends a control request and waits up to `timeout` for its answer.
    async fn control(
        &mut self,
        request: Request,
        timeout: Duration,
    ) -> Result<Value, SessionError> {
        self.send_control(request, timeout)?.await
    }

    /// Sends a control request and returns the wait for its answer, up to
    /// `timeout`. The wait doesn't borrow the session.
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
        // Forgets the request however this ends, even when the caller gives
        // up waiting before `timeout` does.
        let forget = Forget {
            pending: Arc::clone(&self.pending),
            id: id.clone(),
        };
        self.send(outgoing::control_request(&id, request))?;
        Ok(async move {
            let _forget = forget;
            match time::timeout(timeout, answer).await {
                Ok(Ok(Ok(payload))) => Ok(payload),
                Ok(Ok(Err(message))) => Err(SessionError::Refused(message)),
                // The stdout reader dropped the sender: the process is gone.
                Ok(Err(_)) => Err(SessionError::Exited),
                Err(_) => Err(SessionError::Timeout(timeout)),
            }
        })
    }

    fn answer(
        &self,
        request: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> Result<(), SessionError> {
        let asked = {
            let mut pending = lock(&self.pending);
            if pending.closed {
                return Err(SessionError::Exited);
            }
            pending.permissions.remove(request)
        };
        let Some(asked) = asked else {
            return Err(SessionError::UnknownPermissionRequest(request.clone()));
        };
        self.send(outgoing::permission_answer(
            request.as_str(),
            decision,
            &asked,
        ))
    }

    /// Kills the process group, or the process alone if that fails.
    fn kill(&mut self) {
        let killed = self.signal_group(Signal::KILL);
        if !killed && let Err(error) = self.child.start_kill() {
            tracing::debug!(%error, "couldn't kill claude");
        }
    }

    /// Sends `signal` to the process group, and says whether it went.
    ///
    /// Only while the child isn't reaped: until then its pid, and with it
    /// the group's id, can't belong to anything else. That holds as long as
    /// nothing else in the daemon reaps children behind tokio's back. Once
    /// Claude Code has exited by itself, what it left running is its own
    /// business.
    fn signal_group(&self, signal: Signal) -> bool {
        self.child
            .id()
            .and_then(|pid| i32::try_from(pid).ok())
            .filter(|&pid| pid > 1)
            .and_then(Pid::from_raw)
            .is_some_and(|group| kill_process_group(group, signal).is_ok())
    }

    /// Reaps the child after `wait`, or kills its group and reaps it if it
    /// hasn't exited by the end of `grace`.
    async fn reap(&mut self, grace: Duration) -> Result<ExitStatus, SessionError> {
        let status = if let Ok(status) = time::timeout(grace, self.child.wait()).await {
            status
        } else {
            self.kill();
            self.child.wait().await
        };
        // Gone, or at least reaped: the group is nobody's to clean up.
        self.registration = None;
        status.map_err(SessionError::Wait)
    }

    /// How the reaped process ended, with the end of its stderr.
    async fn exit(&mut self, status: ExitStatus) -> Exit {
        // stderr ends with the process; let its reader drain it. Something
        // claude left running that still holds the pipe doesn't get to
        // block the stop.
        if time::timeout(STOP_GRACE, &mut self.stderr_reader)
            .await
            .is_err()
        {
            self.stderr_reader.abort();
        }
        let stderr = std::mem::take(&mut *lock(&self.stderr));
        Exit {
            code: status.code(),
            stderr,
        }
    }
}

impl Session for CliSession {
    fn session_id(&self) -> ClaudeSessionId {
        self.session_id
    }

    async fn next_event(&mut self) -> Option<Event> {
        let event = self.events.recv().await?;
        self.options.observe(&event);
        Some(event)
    }

    /// Queues the message; the stdin writer sends it.
    fn send_user_message(
        &mut self,
        text: &str,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        ready(self.send(outgoing::user_message(text)))
    }

    async fn interrupt(&mut self) -> Result<(), SessionError> {
        self.control(Request::Interrupt, CONTROL_TIMEOUT)
            .await
            .map(drop)
    }

    async fn stop_background(&mut self, id: &str) -> Result<(), SessionError> {
        self.control(Request::StopBackground(id.to_owned()), CONTROL_TIMEOUT)
            .await
            .map(drop)
    }

    async fn set_permission_mode(&mut self, mode: PermissionMode) -> Result<(), SessionError> {
        self.control(Request::SetPermissionMode(mode), CONTROL_TIMEOUT)
            .await
            .map(drop)
    }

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

    async fn set_thinking_level(&mut self, level: ThinkingLevel) -> Result<(), SessionError> {
        self.control(Request::SetEffort(level), CONTROL_TIMEOUT)
            .await
            .map(drop)
    }

    fn options(&self) -> &SessionOptions {
        self.options.options()
    }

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

    fn request_mcp_status(&mut self) -> Result<PendingMcpStatus, SessionError> {
        let answer = self.send_control(Request::McpStatus, CONTROL_TIMEOUT)?;
        Ok(Box::pin(async move {
            answer.await.map(|payload| mcp::servers(&payload))
        }))
    }

    /// Queues the answer; the stdin writer sends it.
    fn answer_permission(
        &mut self,
        request: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> impl Future<Output = Result<(), SessionError>> + Send {
        ready(self.answer(request, decision))
    }

    fn has_exited(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }

    async fn stop(mut self) -> Result<Exit, SessionError> {
        // A print-mode session ends when its stdin does: the writer sends
        // what's queued, closes stdin, and Claude Code finishes and exits.
        self.stdin = None;
        let status = self.reap(STOP_GRACE).await?;
        Ok(self.exit(status).await)
    }

    /// Terminates the whole group, never the process alone: under a
    /// sandbox or a wrapper the process is not `claude` itself. If the
    /// process hasn't exited once the grace is over, the group is killed;
    /// if it has, what it left running is its own business, as after
    /// `stop`.
    async fn terminate(mut self) -> Result<Exit, SessionError> {
        if !self.signal_group(Signal::TERM) {
            tracing::debug!("couldn't terminate claude's process group");
        }
        let status = self.reap(TERMINATE_GRACE).await?;
        Ok(self.exit(status).await)
    }
}

impl Drop for CliSession {
    fn drop(&mut self) {
        // Does nothing after `stop`, which reaped the child.
        self.kill();
        self.stdin_writer.abort();
        self.stdout_reader.abort();
        self.stderr_reader.abort();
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
