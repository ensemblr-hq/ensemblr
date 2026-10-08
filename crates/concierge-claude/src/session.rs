//! [`CliBackend`]: the [`Backend`] over the user's `claude` CLI.

use std::collections::HashMap;
use std::future::Future;
use std::io::{self, ErrorKind};
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use concierge_core::ClaudeSessionId;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time;

use crate::backend::{Backend, Exit, Session};
use crate::cli::{Cli, LoginStatus};
use crate::command;
use crate::control::{ControlRequest, ControlResponse};
use crate::error::{SessionError, StartError};
use crate::event::{self, Event, Incoming};
use crate::outgoing::{self, AskedPermission, Request};
use crate::permission::{PermissionDecision, PermissionRequestId};
use crate::settings::{PermissionMode, SessionStart, SpawnSettings};

/// How long a new process gets to answer the `initialize` handshake. Its
/// `SessionStart` hooks run first, and a user can have slow ones.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(60);

/// How long Claude Code gets to answer any other control request.
const CONTROL_TIMEOUT: Duration = Duration::from_secs(30);

/// How long a stopping process gets to exit by itself before it's killed.
const STOP_GRACE: Duration = Duration::from_secs(5);

/// How much of the end of stderr a session keeps for error reports.
const STDERR_TAIL: usize = 16 * 1024;

/// The [`Backend`] over the user's `claude` CLI: one long-lived process per
/// session, spoken to in stream-json.
#[derive(Debug, Clone)]
pub struct CliBackend {
    cli: Cli,
}

impl CliBackend {
    /// A backend that runs `cli`.
    #[must_use]
    pub const fn new(cli: Cli) -> Self {
        Self { cli }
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
        start_session(&self.cli, settings, start)
    }
}

async fn start_session(
    cli: &Cli,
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

    let mut command = cli.command();
    command
        .args(command::arguments(settings, start))
        .envs(command::ENVIRONMENT)
        .current_dir(directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let spawn_error = |source| StartError::Spawn {
        program: cli.program().to_owned(),
        source,
    };
    let child = command.spawn().map_err(spawn_error)?;
    let mut session = CliSession::attach(child, start.session_id())
        .ok_or_else(|| spawn_error(io::Error::other("claude's pipes weren't set up")))?;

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
        Ok(_) => Ok(session),
        Err(SessionError::Exited) => match session.stop().await {
            Ok(Exit { code, stderr }) => Err(StartError::Exited { code, stderr }),
            Err(error) => Err(StartError::Handshake(error)),
        },
        Err(error) => Err(StartError::Handshake(error)),
    }
}

/// A running `claude` process and the Claude Code session it holds.
///
/// Dropping it kills the process; [`Session::stop`] lets it exit cleanly.
#[derive(Debug)]
pub struct CliSession {
    session_id: ClaudeSessionId,
    child: Child,
    stdin: Stdin,
    events: mpsc::UnboundedReceiver<Event>,
    pending: Arc<Mutex<Pending>>,
    stderr: Arc<Mutex<String>>,
    stdout_reader: JoinHandle<()>,
    stderr_reader: JoinHandle<()>,
    requests_sent: u64,
}

/// The process's stdin, shared with the stdout reader so it can turn down
/// control requests by itself. `None` once the session closed it.
type Stdin = Arc<tokio::sync::Mutex<Option<ChildStdin>>>;

/// What the session waits on, shared with the stdout reader.
#[derive(Debug, Default)]
struct Pending {
    /// The session's own control requests, by id, until answered.
    controls: HashMap<String, oneshot::Sender<Result<Value, String>>>,
    /// Permission requests until the user answers or Claude Code withdraws
    /// them.
    permissions: HashMap<PermissionRequestId, AskedPermission>,
    /// Whether stdout has ended, after which nothing gets answered.
    closed: bool,
}

impl CliSession {
    /// Takes over a freshly spawned child, or gives `None` if its pipes
    /// weren't set up.
    fn attach(mut child: Child, session_id: ClaudeSessionId) -> Option<Self> {
        let stdin = Arc::new(tokio::sync::Mutex::new(Some(child.stdin.take()?)));
        let stdout = child.stdout.take()?;
        let stderr = child.stderr.take()?;
        let pending = Arc::default();
        let tail = Arc::default();
        let (sender, events) = mpsc::unbounded_channel();
        Some(Self {
            session_id,
            stdout_reader: tokio::spawn(read_stdout(
                stdout,
                sender,
                Arc::clone(&pending),
                Arc::clone(&stdin),
            )),
            stderr_reader: tokio::spawn(read_stderr(stderr, Arc::clone(&tail))),
            child,
            stdin,
            events,
            pending,
            stderr: tail,
            requests_sent: 0,
        })
    }

    /// Sends a control request and waits up to `timeout` for its answer.
    async fn control(
        &mut self,
        request: Request,
        timeout: Duration,
    ) -> Result<Value, SessionError> {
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
        if let Err(error) = write_line(&self.stdin, &outgoing::control_request(&id, request)).await
        {
            lock(&self.pending).controls.remove(&id);
            return Err(error);
        }
        match time::timeout(timeout, answer).await {
            Ok(Ok(Ok(payload))) => Ok(payload),
            Ok(Ok(Err(message))) => Err(SessionError::Refused(message)),
            // The stdout reader dropped the sender: the process is gone.
            Ok(Err(_)) => Err(SessionError::Exited),
            Err(_) => {
                lock(&self.pending).controls.remove(&id);
                Err(SessionError::Timeout(timeout))
            }
        }
    }
}

impl Session for CliSession {
    fn session_id(&self) -> ClaudeSessionId {
        self.session_id
    }

    async fn next_event(&mut self) -> Option<Event> {
        self.events.recv().await
    }

    async fn send_user_message(&mut self, text: &str) -> Result<(), SessionError> {
        write_line(&self.stdin, &outgoing::user_message(text)).await
    }

    async fn interrupt(&mut self) -> Result<(), SessionError> {
        self.control(Request::Interrupt, CONTROL_TIMEOUT)
            .await
            .map(drop)
    }

    async fn set_permission_mode(&mut self, mode: PermissionMode) -> Result<(), SessionError> {
        self.control(Request::SetPermissionMode(mode), CONTROL_TIMEOUT)
            .await
            .map(drop)
    }

    async fn answer_permission(
        &mut self,
        request: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> Result<(), SessionError> {
        let asked = lock(&self.pending).permissions.remove(request);
        let Some(asked) = asked else {
            return Err(SessionError::UnknownPermissionRequest(request.clone()));
        };
        let answer = outgoing::permission_answer(request.as_str(), decision, &asked);
        write_line(&self.stdin, &answer).await
    }

    fn has_exited(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }

    async fn stop(mut self) -> Result<Exit, SessionError> {
        // A print-mode session ends when its stdin does: Claude Code
        // finishes what it's doing and exits.
        drop(self.stdin.lock().await.take());
        let status = if let Ok(status) = time::timeout(STOP_GRACE, self.child.wait()).await {
            status.map_err(SessionError::Wait)?
        } else {
            self.child.kill().await.map_err(SessionError::Wait)?;
            self.child.wait().await.map_err(SessionError::Wait)?
        };
        // stderr ends with the process; let its reader drain it. A child
        // of claude still holding the pipe doesn't get to block the stop.
        if time::timeout(STOP_GRACE, &mut self.stderr_reader)
            .await
            .is_err()
        {
            self.stderr_reader.abort();
        }
        self.stdout_reader.abort();
        let stderr = std::mem::take(&mut *lock(&self.stderr));
        Ok(Exit {
            code: status.code(),
            stderr,
        })
    }
}

/// Reads stdout to the end: answers to the session's control requests go
/// to whoever waits on them, unsupported control requests get turned down,
/// and everything else becomes an event.
async fn read_stdout(
    stdout: ChildStdout,
    events: mpsc::UnboundedSender<Event>,
    pending: Arc<Mutex<Pending>>,
    stdin: Stdin,
) {
    let mut lines = Lines::new(stdout);
    while let Some(line) = lines.next_line().await {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match event::parse_line(line) {
            Ok(Incoming::Event(event)) => {
                track_permissions(&pending, &event);
                if events.send(event).is_err() {
                    // The session is gone, and its process with it.
                    break;
                }
            }
            Ok(Incoming::ControlResponse(response)) => deliver(&pending, response),
            Ok(Incoming::ControlRequest(request)) => turn_down(&stdin, request).await,
            Err(error) => tracing::warn!(%error, "skipping a line from claude"),
        }
    }
    let mut pending = lock(&pending);
    pending.closed = true;
    // Dropping the senders wakes every waiting control request.
    pending.controls.clear();
    pending.permissions.clear();
}

/// Keeps the inputs of open permission requests, so an answer can repeat
/// them, and forgets the ones Claude Code withdraws.
fn track_permissions(pending: &Mutex<Pending>, event: &Event) {
    match event {
        Event::PermissionRequest(request) => {
            let asked = AskedPermission {
                input: request.input.clone(),
                tool_use_id: request.tool_use_id.clone(),
            };
            lock(pending).permissions.insert(request.id.clone(), asked);
        }
        Event::PermissionCancelled(id) => {
            lock(pending).permissions.remove(id);
        }
        _ => {}
    }
}

fn deliver(pending: &Mutex<Pending>, response: ControlResponse) {
    let waiting = lock(pending).controls.remove(&response.request_id);
    let delivered = waiting.is_some_and(|sender| sender.send(response.outcome).is_ok());
    if !delivered {
        // It came after its request timed out, or answers nothing we sent.
        tracing::debug!(id = %response.request_id, "a control response nobody is waiting for");
    }
}

/// Answers a control request Concierge doesn't support with an error, so
/// Claude Code doesn't wait on it.
async fn turn_down(stdin: &Stdin, request: ControlRequest) {
    tracing::warn!(subtype = %request.subtype, "claude sent a control request Concierge doesn't support");
    let message = format!("Concierge doesn't support {}", request.subtype);
    let answer = outgoing::error_answer(&request.request_id, &message);
    if let Err(error) = write_line(stdin, &answer).await {
        tracing::debug!(%error, "couldn't turn down a control request");
    }
}

/// Keeps the end of stderr for error reports and logs every line.
async fn read_stderr(stderr: ChildStderr, tail: Arc<Mutex<String>>) {
    let mut lines = Lines::new(stderr);
    while let Some(line) = lines.next_line().await {
        tracing::debug!(line = %line.trim_end(), "claude stderr");
        let mut tail = lock(&tail);
        tail.push_str(&line);
        if tail.len() > STDERR_TAIL {
            let excess = tail.len() - STDERR_TAIL;
            let cut = (excess..tail.len())
                .find(|&index| tail.is_char_boundary(index))
                .unwrap_or(tail.len());
            tail.drain(..cut);
        }
    }
}

async fn write_line(stdin: &Stdin, line: &str) -> Result<(), SessionError> {
    let mut stdin = stdin.lock().await;
    let pipe = stdin.as_mut().ok_or(SessionError::Exited)?;
    let mut bytes = Vec::with_capacity(line.len() + 1);
    bytes.extend_from_slice(line.as_bytes());
    bytes.push(b'\n');
    let written = async {
        pipe.write_all(&bytes).await?;
        pipe.flush().await
    };
    written.await.map_err(|error| match error.kind() {
        ErrorKind::BrokenPipe => SessionError::Exited,
        _ => SessionError::Write(error),
    })
}

/// Lines of a pipe, with invalid UTF-8 replaced instead of ending the
/// stream. Each line keeps its newline.
struct Lines<R> {
    reader: BufReader<R>,
    buffer: Vec<u8>,
}

impl<R: AsyncRead + Unpin> Lines<R> {
    fn new(pipe: R) -> Self {
        Self {
            reader: BufReader::new(pipe),
            buffer: Vec::new(),
        }
    }

    /// The next line, or `None` at the end of the stream or on a read
    /// error.
    async fn next_line(&mut self) -> Option<String> {
        self.buffer.clear();
        match self.reader.read_until(b'\n', &mut self.buffer).await {
            Ok(0) => None,
            Ok(_) => Some(String::from_utf8_lossy(&self.buffer).into_owned()),
            Err(error) => {
                tracing::warn!(%error, "couldn't read from claude");
                None
            }
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
