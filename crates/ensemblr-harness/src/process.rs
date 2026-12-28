//! A Harness's running process: `claude`, or another Harness's program
//! such as `codex app-server`, in a process group of its own.
//!
//! Every Harness runs the same way: one long-lived child, lines in on
//! stdin, lines out on stdout, stderr kept for error reports, the group on
//! the daemon's [`GroupLedger`]. [`HarnessProcess`] owns all of it but
//! stdout, which each Harness reads in its own protocol.

use std::collections::HashMap;
use std::fmt::{self, Debug};
use std::hash::Hash;
use std::io::ErrorKind;
use std::process::ExitStatus;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rustix::process::{Pid, Signal, kill_process_group};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time;

use crate::backend::Exit;
use crate::error::SessionError;
use crate::ledger::{GroupLedger, Registration};
use crate::leftovers::{self, empties_within};

/// How much of the end of stderr a process keeps for error reports.
const STDERR_TAIL: usize = 16 * 1024;

/// How long a stopping process gets to exit by itself before it's killed.
const STOP_GRACE: Duration = Duration::from_secs(5);

/// How long a terminated process group gets to exit before it's killed.
const TERMINATE_GRACE: Duration = Duration::from_secs(2);

/// The longest line [`Lines`] keeps; the rest of a longer one is skipped.
const MAX_LINE: usize = 64 * 1024 * 1024;

/// A line buffer bigger than this after a line is let go, not kept for the
/// next one.
const KEEP_BUFFER: usize = 1024 * 1024;

/// A Harness's process, in a group of its own, with a writer that owns its
/// stdin and a reader that keeps the end of its stderr.
///
/// Dropping it kills the group; [`HarnessProcess::stop`] lets the process
/// exit cleanly first.
pub struct HarnessProcess {
    /// The program's name, for the log.
    name: &'static str,
    child: Child,
    /// Lines for the stdin writer. `None` once stdin is closed.
    stdin: Option<mpsc::UnboundedSender<String>>,
    stdin_writer: JoinHandle<()>,
    stderr: Arc<Mutex<String>>,
    stderr_reader: JoinHandle<()>,
    exit: Option<Exit>,
    termination_deadline: Option<time::Instant>,
    /// Its group's entry on the daemon's ledger, if there is one. Dropped
    /// when the child is reaped, or with the process.
    registration: Option<Registration>,
    /// The group the process leads, until it is told to end after the
    /// process is reaped.
    group: Option<Pid>,
    /// Ends what the reaped process left running in its group, if anything
    /// was: a stop waits for it.
    leftovers: Option<JoinHandle<()>>,
}

impl Debug for HarnessProcess {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HarnessProcess")
            .field("name", &self.name)
            .field("child", &self.child)
            .field("registration", &self.registration)
            .finish_non_exhaustive()
    }
}

impl HarnessProcess {
    /// Takes over a freshly spawned `child` named `name` in the log, with
    /// its stdin, stdout and stderr piped: tells `ledger` of its group,
    /// then writes stdin and reads stderr from here on. Registration follows
    /// construction so cancellation during registration drops and kills the
    /// group. Returns its stdout
    /// for the caller's reader, with a weak handle on stdin that lets the
    /// reader answer the process without keeping stdin open. `None` when
    /// its pipes weren't set up.
    pub async fn attach(
        mut child: Child,
        name: &'static str,
        ledger: Option<Arc<dyn GroupLedger>>,
    ) -> Option<(Self, ChildStdout, mpsc::WeakUnboundedSender<String>)> {
        let pid = child.id();
        let group = child
            .id()
            .and_then(|pid| i32::try_from(pid).ok())
            .filter(|&pid| pid > 1)
            .and_then(Pid::from_raw);
        let stdin = child.stdin.take()?;
        let stdout = child.stdout.take()?;
        let stderr = child.stderr.take()?;
        let tail = Arc::default();
        let (lines, unwritten) = mpsc::unbounded_channel();
        let weak = lines.downgrade();
        let mut process = Self {
            name,
            stdin_writer: tokio::spawn(write_stdin(stdin, unwritten, name)),
            stderr_reader: tokio::spawn(read_stderr(stderr, Arc::clone(&tail), name)),
            child,
            stdin: Some(lines),
            stderr: tail,
            registration: None,
            group,
            leftovers: None,
            exit: None,
            termination_deadline: None,
        };
        process.registration = register_group(ledger, pid, name).await;
        Some((process, stdout, weak))
    }

    /// Queues `line` for stdin; the writer adds the newline.
    ///
    /// # Errors
    ///
    /// [`SessionError::Exited`] once stdin is closed.
    pub fn send(&self, line: String) -> Result<(), SessionError> {
        let stdin = self.stdin.as_ref().ok_or(SessionError::Exited)?;
        stdin.send(line).map_err(|_| SessionError::Exited)
    }

    /// What writes lines to its stdin for a wait that no longer holds the
    /// process. It doesn't keep stdin open.
    ///
    /// # Errors
    ///
    /// [`SessionError::Exited`] once stdin is closed.
    pub fn line_sender(&self) -> Result<mpsc::WeakUnboundedSender<String>, SessionError> {
        let stdin = self.stdin.as_ref().ok_or(SessionError::Exited)?;
        Ok(stdin.downgrade())
    }

    /// Whether the process has already exited. One that has is reaped,
    /// and what it left running in its group is told to end.
    pub fn has_exited(&mut self) -> bool {
        match self.child.try_wait() {
            Ok(None) => false,
            Ok(Some(_)) => {
                self.reaped();
                true
            }
            Err(_) => true,
        }
    }

    /// Closes stdin, which ends a Harness that reads it, and reaps the
    /// process, killing its group if it hasn't exited within a short grace.
    /// Returns the exit status and stderr tail, using the saved exit on repeat calls.
    ///
    /// # Errors
    ///
    /// [`SessionError::Wait`] when waiting for it fails.
    pub async fn stop(&mut self) -> Result<Exit, SessionError> {
        if let Some(exit) = &self.exit {
            return Ok(exit.clone());
        }
        self.stdin = None;
        let status = self.reap(STOP_GRACE).await?;
        Ok(self.exit(status).await)
    }

    /// Terminates the whole group, never the process alone: under a
    /// sandbox or a wrapper the process is not the Harness itself. If the
    /// process hasn't exited once the grace is over, the group is killed;
    /// if it has, what it left running is told to end, as after
    /// [`HarnessProcess::stop`]. Returns the exit status and stderr tail,
    /// using the saved exit on repeat calls. Cancelling this future keeps
    /// the first request's deadline for every subsequent shutdown call.
    ///
    /// # Errors
    ///
    /// [`SessionError::Wait`] when waiting for it fails.
    pub async fn terminate(&mut self) -> Result<Exit, SessionError> {
        if let Some(exit) = &self.exit {
            return Ok(exit.clone());
        }
        self.termination_deadline
            .get_or_insert_with(|| time::Instant::now() + TERMINATE_GRACE);
        if !self.signal_group(Signal::TERM) {
            tracing::debug!(program = self.name, "couldn't terminate the process group");
        }
        let status = self.reap(TERMINATE_GRACE).await?;
        Ok(self.exit(status).await)
    }

    /// Kills the process group, or the process alone if that fails.
    fn kill(&mut self) {
        let killed = self.signal_group(Signal::KILL);
        if !killed && let Err(error) = self.child.start_kill() {
            tracing::debug!(%error, program = self.name, "couldn't kill the process");
        }
    }

    /// Sends `signal` to the process group, and says whether it went.
    ///
    /// Only while the child isn't reaped: until then its pid, and with it
    /// the group's id, can't belong to anything else. That holds as long as
    /// nothing else in the daemon reaps children behind tokio's back.
    fn signal_group(&self, signal: Signal) -> bool {
        self.child.id().is_some()
            && self
                .group
                .is_some_and(|group| kill_process_group(group, signal).is_ok())
    }

    /// The child is reaped: whatever it left running in its group (a dev
    /// server, a watcher, an MCP server) is told to end, and killed if it
    /// hasn't within a grace; its ledger entry goes once the group is
    /// empty. POSIX doesn't reuse a pid while a process group with that id
    /// exists, so the id still names the Harness's own group while anything
    /// is left in it; an empty group answers `ESRCH`.
    fn reaped(&mut self) {
        let registration = self.registration.take();
        let Some(group) = self.group.take() else {
            return;
        };
        signal_leftovers(group, Signal::TERM, self.name);
        // An empty group costs a stop nothing.
        if !leftovers::exists(group) {
            return;
        }
        let ending = end_leftovers(group, registration, self.name);
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => self.leftovers = Some(runtime.spawn(ending)),
            Err(_) => signal_leftovers(group, Signal::KILL, self.name),
        }
    }

    /// Reaps the child within `grace`, capped by the first termination deadline,
    /// then kills its group if needed. Returns its status or a wait error.
    async fn reap(&mut self, grace: Duration) -> Result<ExitStatus, SessionError> {
        let deadline = self
            .termination_deadline
            .unwrap_or_else(|| time::Instant::now() + grace);
        let status = if let Ok(status) = time::timeout_at(deadline, self.child.wait()).await {
            status
        } else {
            self.kill();
            self.child.wait().await
        };
        self.reaped();
        if let Some(ending) = self.leftovers.take()
            && let Err(error) = ending.await
        {
            tracing::debug!(%error, program = self.name, "ending what the process left running failed");
        }
        status.map_err(SessionError::Wait)
    }

    /// Returns and caches the reaped process's `status` and stderr tail.
    /// The drain is bounded in case a descendant still holds the pipe.
    async fn exit(&mut self, status: ExitStatus) -> Exit {
        if time::timeout(STOP_GRACE, &mut self.stderr_reader)
            .await
            .is_err()
        {
            self.stderr_reader.abort();
        }
        let stderr = std::mem::take(&mut *lock(&self.stderr));
        let exit = Exit {
            code: status.code(),
            stderr,
        };
        self.exit = Some(exit.clone());
        exit
    }
}

impl Drop for HarnessProcess {
    fn drop(&mut self) {
        // Does nothing after `stop`, which reaped the child.
        self.kill();
        self.stdin_writer.abort();
        self.stderr_reader.abort();
    }
}

/// Sends `signal` to `group`, what a reaped process left running. One
/// already empty is no error.
fn signal_leftovers(group: Pid, signal: Signal, name: &'static str) {
    if let Err(error) = kill_process_group(group, signal)
        && error != rustix::io::Errno::SRCH
    {
        tracing::debug!(%error, program = name, ?signal, "couldn't end what the process left running");
    }
}

/// Waits a grace for `group`, which was told to end, to empty, kills what
/// is still in it then, and only once it is empty, or the kill's grace is
/// over too, lets `registration` take it off the ledger.
async fn end_leftovers(group: Pid, registration: Option<Registration>, name: &'static str) {
    if !empties_within(group, TERMINATE_GRACE).await {
        tracing::debug!(
            program = name,
            "what the process left running ignored SIGTERM; killing it"
        );
        signal_leftovers(group, Signal::KILL, name);
        empties_within(group, TERMINATE_GRACE).await;
    }
    drop(registration);
}

/// Tells `ledger` of the process group `group` leads, off the async threads: a
/// ledger writes a file and may ask the system about the process. `name` says
/// what leads it in the log. Returns the registration, which holds the group on
/// the ledger until dropped; `None` without a ledger or a group, or when
/// recording failed.
pub async fn register_group(
    ledger: Option<Arc<dyn GroupLedger>>,
    group: Option<u32>,
    name: &'static str,
) -> Option<Registration> {
    let (ledger, group) = ledger.zip(group)?;
    match tokio::task::spawn_blocking(move || ledger.started(group)).await {
        Ok(registration) => Some(registration),
        Err(error) => {
            tracing::warn!(%error, program = name, group, "couldn't record the process group");
            None
        }
    }
}

/// Writes each line it's sent to stdin. When every sender is gone it drops
/// stdin, which closes it. Only it touches stdin, so a line is never half
/// written.
async fn write_stdin(
    mut stdin: ChildStdin,
    mut lines: mpsc::UnboundedReceiver<String>,
    name: &'static str,
) {
    while let Some(mut line) = lines.recv().await {
        line.push('\n');
        let written = async {
            stdin.write_all(line.as_bytes()).await?;
            stdin.flush().await
        };
        if let Err(error) = written.await {
            if error.kind() != ErrorKind::BrokenPipe {
                tracing::warn!(%error, program = name, "couldn't write to the process");
            }
            return;
        }
    }
}

/// Keeps the end of stderr for error reports and logs every line.
async fn read_stderr(stderr: ChildStderr, tail: Arc<Mutex<String>>, name: &'static str) {
    let mut lines = Lines::new(stderr);
    while let Some(line) = lines.next_line().await {
        tracing::debug!(line = %line.trim_end(), program = name, "stderr");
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

/// Lines of a pipe, with invalid UTF-8 replaced instead of ending the
/// stream. Each line keeps its newline. A line longer than 64 MiB is
/// skipped with a warning, so a writer that never ends its line can't use
/// up the daemon's memory, and a buffer a long line grew is let go after
/// it.
#[derive(Debug)]
pub struct Lines<R> {
    reader: BufReader<R>,
    buffer: Vec<u8>,
    max_line: usize,
}

impl<R: AsyncRead + Unpin> Lines<R> {
    /// The lines of `pipe`.
    pub fn new(pipe: R) -> Self {
        Self {
            reader: BufReader::new(pipe),
            buffer: Vec::new(),
            max_line: MAX_LINE,
        }
    }

    /// The next line, or `None` at the end of the stream or on a read
    /// error.
    pub async fn next_line(&mut self) -> Option<String> {
        if self.buffer.capacity() > KEEP_BUFFER {
            self.buffer = Vec::new();
        }
        self.buffer.clear();
        loop {
            match self.read_line().await {
                Ok(Read::End) => return None,
                Ok(Read::Line) => {
                    return Some(String::from_utf8_lossy(&self.buffer).into_owned());
                }
                Ok(Read::TooLong) => {
                    tracing::warn!(limit = self.max_line, "skipping a line too long to keep");
                    self.buffer = Vec::new();
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't read from a pipe");
                    return None;
                }
            }
        }
    }

    /// Reads one line into the buffer, at most `max_line` bytes of it: past
    /// that the rest, up to its newline, is dropped as it arrives.
    async fn read_line(&mut self) -> std::io::Result<Read> {
        let mut too_long = false;
        loop {
            let available = self.reader.fill_buf().await?;
            if available.is_empty() {
                let ended = if too_long || self.buffer.is_empty() {
                    Read::End
                } else {
                    Read::Line
                };
                return Ok(ended);
            }
            let (taken, ends) = match available.iter().position(|&byte| byte == b'\n') {
                Some(newline) => (newline + 1, true),
                None => (available.len(), false),
            };
            if !too_long {
                if self.buffer.len() + taken > self.max_line {
                    too_long = true;
                    self.buffer = Vec::new();
                } else {
                    // `taken` never passes the end, so `get` always finds it.
                    self.buffer
                        .extend_from_slice(available.get(..taken).unwrap_or(available));
                }
            }
            self.reader.consume(taken);
            if ends {
                return Ok(if too_long { Read::TooLong } else { Read::Line });
            }
        }
    }
}

/// What one [`Lines::read_line`] came to.
enum Read {
    Line,
    TooLong,
    End,
}

/// Returns the guard of `mutex`, one a panicking thread left behind included.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Waits for `answer` to a request for at most `timeout`. Returns what was
/// sent.
///
/// # Errors
///
/// [`SessionError::Exited`] when whoever would send it is gone, as when the
/// process's output ends, and [`SessionError::Timeout`] after `timeout`. A
/// caller delivering a user's message passes the error through
/// [`SessionError::after_write`].
pub async fn await_reply<T>(
    answer: oneshot::Receiver<T>,
    timeout: Duration,
) -> Result<T, SessionError> {
    match time::timeout(timeout, answer).await {
        Ok(Ok(reply)) => Ok(reply),
        Ok(Err(_)) => Err(SessionError::Exited),
        Err(_) => Err(SessionError::Timeout(timeout)),
    }
}

/// A request a driver waits on, forgotten when the wait ends.
#[derive(Debug)]
pub struct Forget<K: Eq + Hash, V> {
    waiting: Arc<Mutex<Option<HashMap<K, V>>>>,
    id: K,
}

impl<K: Eq + Hash, V> Forget<K, V> {
    /// Returns a guard that takes the request `id` out of `waiting` when
    /// dropped. `waiting` is `None` once the process's output has ended.
    #[must_use]
    pub fn new(waiting: Arc<Mutex<Option<HashMap<K, V>>>>, id: K) -> Self {
        Self { waiting, id }
    }
}

impl<K: Eq + Hash, V> Drop for Forget<K, V> {
    /// Takes the request out of the map of those waited on.
    fn drop(&mut self) {
        if let Some(answers) = lock(&self.waiting).as_mut() {
            answers.remove(&self.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::process::Stdio;
    use std::time::Duration;

    use rustix::process::{Pid, test_kill_process};
    use tokio::io::{AsyncBufReadExt, BufReader};
    use tokio::process::Command;

    use super::{HarnessProcess, KEEP_BUFFER, Lines, await_reply};
    use crate::SessionError;

    /// Long enough that only a hang runs into it, however busy the machine.
    const PATIENCE: Duration = Duration::from_secs(60);

    fn lines_of(data: &[u8], capacity: usize, max_line: usize) -> Lines<&[u8]> {
        Lines {
            reader: BufReader::with_capacity(capacity, data),
            buffer: Vec::new(),
            max_line,
        }
    }

    #[tokio::test]
    async fn a_line_over_the_cap_is_skipped_and_the_next_one_reads() {
        let data = [vec![b'x'; 100], b"\nok\nlast".to_vec()].concat();
        let mut lines = lines_of(&data, 4, 10);
        assert_eq!(lines.next_line().await.as_deref(), Some("ok\n"));
        assert_eq!(lines.next_line().await.as_deref(), Some("last"));
        assert_eq!(lines.next_line().await, None);
    }

    #[tokio::test]
    async fn a_line_over_the_cap_at_the_end_ends_the_stream() {
        let data = vec![b'x'; 100];
        let mut lines = lines_of(&data, 4, 10);
        assert_eq!(lines.next_line().await, None);
    }

    #[tokio::test]
    async fn the_buffer_a_long_line_grew_is_let_go_after_it() {
        let data = [vec![b'x'; 2 * KEEP_BUFFER], b"\nok\n".to_vec()].concat();
        let mut lines = Lines::new(&data[..]);
        assert_eq!(
            lines.next_line().await.map(|line| line.len()),
            Some(2 * KEEP_BUFFER + 1)
        );
        assert_eq!(lines.next_line().await.as_deref(), Some("ok\n"));
        assert!(
            lines.buffer.capacity() < KEEP_BUFFER,
            "{}",
            lines.buffer.capacity()
        );
    }

    /// A `/bin/sh` running `script` with its stdio piped, in a process group
    /// of its own, as a Harness is started.
    fn shell(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .kill_on_drop(true);
        command
    }

    /// Whether the process `pid` ends within [`PATIENCE`].
    async fn ends(pid: Pid) -> bool {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        while tokio::time::Instant::now() < deadline {
            if test_kill_process(pid).is_err() {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    }

    /// Repeated commands may cancel termination, but cannot postpone the first deadline.
    #[tokio::test]
    async fn cancelled_termination_keeps_its_first_deadline() {
        let child = shell("trap '' TERM; echo ready; while :; do read line; done")
            .spawn()
            .unwrap();
        let (mut process, stdout, _) = HarnessProcess::attach(child, "sh", None).await.unwrap();
        let mut reader = BufReader::new(stdout);
        let mut ready = String::new();
        tokio::time::timeout(PATIENCE, reader.read_line(&mut ready))
            .await
            .unwrap()
            .unwrap();
        let started = tokio::time::Instant::now();
        let mut commands = tokio::time::interval(Duration::from_millis(300));
        commands.tick().await;
        let exit = tokio::time::timeout(PATIENCE, async {
            loop {
                tokio::select! {
                    exit = process.terminate() => break exit.unwrap(),
                    _ = commands.tick(), if started.elapsed() < Duration::from_secs(4) => {}
                }
            }
        })
        .await
        .unwrap();
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "termination was postponed: {:?}",
            started.elapsed()
        );
        assert_eq!(process.stop().await.unwrap(), exit);
        assert_eq!(process.terminate().await.unwrap(), exit);
    }

    #[tokio::test]
    async fn repeated_shutdown_returns_the_same_status_and_stderr() {
        let child = shell("echo retained >&2; echo ready; exit 7")
            .spawn()
            .unwrap();
        let (mut process, stdout, _) = HarnessProcess::attach(child, "sh", None).await.unwrap();
        let mut reader = BufReader::new(stdout);
        let mut output = String::new();
        reader.read_line(&mut output).await.unwrap();
        reader.read_line(&mut output).await.unwrap();

        let exit = process.terminate().await.unwrap();
        assert_eq!(exit.code, Some(7));
        assert!(exit.stderr.contains("retained"));
        assert_eq!(process.stop().await.unwrap(), exit);
        assert_eq!(process.terminate().await.unwrap(), exit);
    }

    #[tokio::test]
    async fn a_clean_stop_ends_what_the_process_left_running_in_its_group() {
        let child = shell("sleep 600 >/dev/null 2>&1 & echo $!")
            .spawn()
            .unwrap();
        let (mut process, stdout, _) = HarnessProcess::attach(child, "sh", None).await.unwrap();
        let mut first = String::new();
        BufReader::new(stdout).read_line(&mut first).await.unwrap();
        let left = Pid::from_raw(first.trim().parse().unwrap()).unwrap();
        assert!(test_kill_process(left).is_ok());

        process.stop().await.unwrap();

        assert!(ends(left).await, "the background sleep still runs");
    }

    /// An ignored signal stays ignored across `exec`, so `sleep` ignores it
    /// too.
    #[tokio::test]
    async fn a_stop_kills_what_the_process_left_running_that_ignores_sigterm() {
        let child = shell("(trap '' TERM; exec sleep 600) >/dev/null 2>&1 & echo $!")
            .spawn()
            .unwrap();
        let (mut process, stdout, _) = HarnessProcess::attach(child, "sh", None).await.unwrap();
        let mut first = String::new();
        BufReader::new(stdout).read_line(&mut first).await.unwrap();
        let left = Pid::from_raw(first.trim().parse().unwrap()).unwrap();

        process.stop().await.unwrap();

        assert!(
            ends(left).await,
            "the sleep that ignores SIGTERM still runs"
        );
    }

    /// Holds every registration until the sender drops; says it was asked.
    #[derive(Debug)]
    struct BusyLedger {
        waiting: std::sync::Mutex<std::sync::mpsc::Receiver<()>>,
        asked: std::sync::atomic::AtomicBool,
    }

    impl crate::ledger::GroupLedger for BusyLedger {
        fn started(&self, _group: u32) -> crate::ledger::Registration {
            self.asked.store(true, std::sync::atomic::Ordering::Release);
            let _released = self.waiting.lock().map(|waiting| waiting.recv());
            crate::ledger::Registration::new(())
        }
    }

    #[tokio::test]
    async fn an_attach_cancelled_while_the_ledger_is_busy_ends_the_group() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("left");
        let child = shell("sleep 600 >/dev/null 2>&1 & echo $! > \"$0\"; wait")
            .arg(&file)
            .spawn()
            .unwrap();
        let (release, waiting) = std::sync::mpsc::channel();
        let ledger = std::sync::Arc::new(BusyLedger {
            waiting: std::sync::Mutex::new(waiting),
            asked: std::sync::atomic::AtomicBool::default(),
        });
        let attaching = tokio::spawn(HarnessProcess::attach(
            child,
            "sh",
            Some(std::sync::Arc::clone(&ledger) as _),
        ));
        let mut left = None;
        let deadline = tokio::time::Instant::now() + PATIENCE;
        while tokio::time::Instant::now() < deadline {
            let written = std::fs::read_to_string(&file).unwrap_or_default();
            left = written.trim().parse().ok().and_then(Pid::from_raw);
            if left.is_some() && ledger.asked.load(std::sync::atomic::Ordering::Acquire) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let left = left.unwrap();

        attaching.abort();
        let _ = attaching.await;

        let ended = ends(left).await;
        drop(release);
        assert!(ended, "the background sleep still runs");
    }

    /// Only a written message's lost reply is uncertain; any other request's
    /// is the process having exited.
    #[tokio::test]
    async fn a_lost_reply_is_an_exit_until_it_answers_a_written_message() {
        let (sender, answer) = tokio::sync::oneshot::channel::<()>();
        drop(sender);
        let lost = await_reply(answer, Duration::from_secs(1))
            .await
            .unwrap_err();
        assert!(matches!(lost, SessionError::Exited), "{lost:?}");
        assert!(matches!(lost.after_write(), SessionError::Unanswered));
    }
}
