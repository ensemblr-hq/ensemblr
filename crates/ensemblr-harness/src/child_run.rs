//! A program the user asked to run and waits for: an Install, a Sign-in.
//!
//! Usage:
//!
//! ```ignore
//! let options = RunOptions::new(Duration::from_mins(15))
//!     .on_line(Arc::new(|line| println!("{line}")));
//! let run = ChildRun::start(&mut command, options)?;   // pipes set, killed on drop
//! run.lines();                  // what it printed last, while it runs
//! run.is_finished();            // `end` would answer at once
//! let ended = run.end().await;  // ChildEnd { kind, lines }, or
//! run.stop().await;             // kill it, and return once it is dead
//! ```
//!
//! Dropping a [`ChildRun`] stops it, so a daemon that forgets one leaves
//! nothing behind. The run keeps the last lines the program printed on
//! either pipe, without colour codes, so a failure can say what went wrong;
//! [`RunOptions::on_line`] hears each line as it arrives, for a caller that
//! has to read a code or an address out of them while the program waits.

use std::collections::VecDeque;
use std::io;
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rustix::process::{Pid, Signal, kill_process_group};
use tokio::io::{AsyncBufReadExt as _, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use tokio::task::JoinHandle;
use tokio::time;

/// How long what it printed last gets to arrive once it has exited. A
/// browser it started can hold the pipes open for much longer.
const OUTPUT_GRACE: Duration = Duration::from_millis(200);

/// How many of its last lines a run keeps unless told otherwise.
pub const DEFAULT_KEPT_LINES: usize = 20;

/// The longest line a run keeps, in characters. A longer one is cut.
const MAX_LINE: usize = 2000;

/// Hears each line a program prints, on a task of the run's own: keep it
/// quick, and never block in it.
pub type LineSink = Arc<dyn Fn(&str) + Send + Sync>;

/// How a [`ChildRun`] runs its program.
#[derive(Clone)]
pub struct RunOptions {
    limit: Duration,
    kept_lines: usize,
    hold_input_open: bool,
    own_group: bool,
    on_line: Option<LineSink>,
}

impl std::fmt::Debug for RunOptions {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RunOptions")
            .field("limit", &self.limit)
            .field("kept_lines", &self.kept_lines)
            .field("hold_input_open", &self.hold_input_open)
            .field("own_group", &self.own_group)
            .field("on_line", &self.on_line.as_ref().map(|_| "…"))
            .finish()
    }
}

impl RunOptions {
    /// Waits up to `limit` for the program to exit, keeping its last
    /// [`DEFAULT_KEPT_LINES`] lines. Its standard input is closed.
    #[must_use]
    pub const fn new(limit: Duration) -> Self {
        Self {
            limit,
            kept_lines: DEFAULT_KEPT_LINES,
            hold_input_open: false,
            own_group: false,
            on_line: None,
        }
    }

    /// Keeps its last `lines` lines instead.
    #[must_use]
    pub const fn keeping(mut self, lines: usize) -> Self {
        self.kept_lines = lines;
        self
    }

    /// Leaves its standard input open and empty, for a program that would
    /// end on a closed one while it waits for the browser (Claude Code).
    #[must_use]
    pub const fn holding_input_open(mut self) -> Self {
        self.hold_input_open = true;
        self
    }

    /// Starts it in a process group of its own, and stops the whole group:
    /// for an installer that runs a pipeline or starts helpers. Off for a
    /// sign-in, whose group can hold the user's browser.
    #[must_use]
    pub const fn in_own_group(mut self) -> Self {
        self.own_group = true;
        self
    }

    /// Calls `sink` with each line the program prints.
    #[must_use]
    pub fn on_line(mut self, sink: LineSink) -> Self {
        self.on_line = Some(sink);
        self
    }
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndKind {
    /// The program exited, well or not: see [`ExitStatus::success`].
    Exited(ExitStatus),
    /// It was still running when the limit passed, and was stopped.
    TimedOut(Duration),
    /// Waiting for it failed. Why.
    WaitFailed(String),
    /// The task waiting for it was lost. Why.
    Lost(String),
    /// It was stopped, and this is asked for after.
    Stopped,
}

/// A run's end, and the last lines the program printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildEnd {
    /// How it ended.
    pub kind: EndKind,
    /// The last lines it printed, oldest first, without colour codes.
    pub lines: Vec<String>,
}

impl ChildEnd {
    /// Whether the program exited with status 0.
    #[must_use]
    pub fn succeeded(&self) -> bool {
        matches!(&self.kind, EndKind::Exited(status) if status.success())
    }

    /// What went wrong, in a line, for `what`, such as "the installer", or
    /// `None` when it succeeded. The lines it printed are in
    /// [`ChildEnd::lines`].
    #[must_use]
    pub fn problem(&self, what: &str) -> Option<String> {
        match &self.kind {
            EndKind::Exited(status) if status.success() => None,
            EndKind::Exited(status) => Some(status.code().map_or_else(
                || format!("{what} was stopped."),
                |code| format!("{what} failed (exit code {code})."),
            )),
            EndKind::TimedOut(limit) => Some(format!(
                "{what} didn't finish within {} minutes, so it was stopped.",
                limit.as_secs() / 60
            )),
            EndKind::WaitFailed(error) => Some(format!("Couldn't wait for {what}: {error}")),
            EndKind::Lost(error) => Some(format!("Lost track of {what}: {error}")),
            EndKind::Stopped => Some(format!("{what} was stopped.")),
        }
    }
}

/// The tail of what the program printed, and who hears it as it comes.
struct Printed {
    tail: Mutex<VecDeque<String>>,
    kept: usize,
    sink: Option<LineSink>,
}

impl Printed {
    fn push(&self, line: &str) {
        let line = clean(line);
        if let Some(sink) = &self.sink {
            sink(&line);
        }
        let mut tail = self.tail.lock().unwrap_or_else(PoisonError::into_inner);
        if self.kept > 0 && tail.len() >= self.kept {
            tail.pop_front();
        }
        if self.kept > 0 {
            tail.push_back(line);
        }
    }

    fn snapshot(&self) -> Vec<String> {
        self.tail
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .cloned()
            .collect()
    }
}

/// A program, running. Dropping it stops it.
#[derive(Debug)]
pub struct ChildRun {
    waiting: Option<JoinHandle<EndKind>>,
    printed: Arc<Printed>,
}

impl std::fmt::Debug for Printed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Printed").finish_non_exhaustive()
    }
}

impl ChildRun {
    /// Starts `command` with every pipe, killed when the run is dropped, and
    /// waits on it as `options` say. Call it inside the runtime.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] when the program can't be started.
    pub fn start(command: &mut Command, options: RunOptions) -> io::Result<Self> {
        command
            .stdin(if options.hold_input_open {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if options.own_group {
            command.process_group(0);
        }
        Ok(Self::watch(command.spawn()?, options))
    }

    /// Waits on `child`, started with every pipe and killed on drop, and
    /// with a group of its own when `options` ask for one.
    pub(crate) fn watch(child: Child, options: RunOptions) -> Self {
        let printed = Arc::new(Printed {
            tail: Mutex::new(VecDeque::new()),
            kept: options.kept_lines,
            sink: options.on_line,
        });
        let group = options
            .own_group
            .then(|| {
                child
                    .id()
                    .and_then(|id| Pid::from_raw(i32::try_from(id).ok()?))
            })
            .flatten()
            .map(GroupGuard::new);
        let waiting = tokio::spawn(wait(child, options.limit, Arc::clone(&printed), group));
        Self {
            waiting: Some(waiting),
            printed,
        }
    }

    /// The last lines it printed so far, oldest first: what "Show details"
    /// shows while it runs.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        self.printed.snapshot()
    }

    /// Whether it has ended, so [`ChildRun::end`] answers at once.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.waiting.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Stops it, and returns once the program has been killed.
    pub async fn stop(mut self) {
        if let Some(waiting) = self.waiting.take() {
            waiting.abort();
            // Cancelled is the expected way for it to end.
            let _stopped = waiting.await;
        }
    }

    /// How it ended, once it has.
    pub async fn end(mut self) -> ChildEnd {
        let Some(waiting) = self.waiting.take() else {
            return ChildEnd {
                kind: EndKind::Stopped,
                lines: Vec::new(),
            };
        };
        let kind = waiting
            .await
            .unwrap_or_else(|error| EndKind::Lost(error.to_string()));
        ChildEnd {
            kind,
            lines: self.printed.snapshot(),
        }
    }
}

impl Drop for ChildRun {
    fn drop(&mut self) {
        if let Some(waiting) = self.waiting.take() {
            // The child is killed on drop, with the task that holds it.
            waiting.abort();
        }
    }
}

/// Kills the program's whole process group when dropped, while the program
/// has not been reaped: until then the group's id can't belong to anything
/// else.
struct GroupGuard {
    group: Pid,
    armed: bool,
}

impl GroupGuard {
    const fn new(group: Pid) -> Self {
        Self { group, armed: true }
    }

    /// The program was reaped: the group is no longer ours to kill.
    fn disarm(mut self) {
        self.armed = false;
    }
}

impl Drop for GroupGuard {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        if let Err(error) = kill_process_group(self.group, Signal::KILL)
            && error != rustix::io::Errno::SRCH
        {
            tracing::debug!(%error, "couldn't stop the program's process group");
        }
    }
}

/// Waits up to `limit` for `child` to exit, collecting what it prints.
async fn wait(
    mut child: Child,
    limit: Duration,
    printed: Arc<Printed>,
    group: Option<GroupGuard>,
) -> EndKind {
    // Held open and never written, when it has one: closing it could end a
    // prompt for a code, and with it the sign-in.
    let _input = child.stdin.take();
    let readers = [
        child
            .stdout
            .take()
            .map(|out| Reader(tokio::spawn(read_lines(out, Arc::clone(&printed))))),
        child
            .stderr
            .take()
            .map(|err| Reader(tokio::spawn(read_lines(err, Arc::clone(&printed))))),
    ];
    let status = time::timeout(limit, child.wait()).await;
    if matches!(status, Ok(Ok(_)))
        && let Some(group) = group
    {
        // Reaped: the id could be anyone's now.
        group.disarm();
    }
    for mut reader in readers.into_iter().flatten() {
        if time::timeout(OUTPUT_GRACE, &mut reader.0).await.is_err() {
            tracing::debug!("a run's output stayed open after it exited");
        }
    }
    match status {
        Ok(Ok(status)) => EndKind::Exited(status),
        Ok(Err(error)) => EndKind::WaitFailed(error.to_string()),
        Err(_) => EndKind::TimedOut(limit),
    }
}

/// A task reading one of the pipes, stopped when it is dropped: a browser
/// the program started can hold the pipe open long after it is over, or
/// stopped.
struct Reader(JoinHandle<()>);

impl Drop for Reader {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The most of one line `read_lines` holds; the rest of a longer one is read
/// and dropped, so a `\r`-only progress bar can't grow a buffer without limit.
const LINE_BUFFER: usize = 64 << 10;

/// Reads `pipe` line by line into what was printed. It reads bytes and
/// converts them lossily: a byte that isn't UTF-8 must not stop the reading,
/// or the program's next write meets a closed pipe and dies of `SIGPIPE`.
async fn read_lines(pipe: impl AsyncRead + Unpin, printed: Arc<Printed>) {
    let mut reader = BufReader::new(pipe);
    let mut line: Vec<u8> = Vec::new();
    while let Ok(chunk) = reader.fill_buf().await {
        if chunk.is_empty() {
            break;
        }
        let newline = chunk.iter().position(|byte| *byte == b'\n');
        let end = newline.unwrap_or(chunk.len());
        let take = end.min(LINE_BUFFER.saturating_sub(line.len()));
        line.extend_from_slice(chunk.get(..take).unwrap_or_default());
        reader.consume(newline.map_or(end, |at| at + 1));
        if newline.is_some() {
            printed.push(&String::from_utf8_lossy(&line));
            line.clear();
        }
    }
    if !line.is_empty() {
        printed.push(&String::from_utf8_lossy(&line));
    }
}

/// `line` without colour and cursor codes, cut to [`MAX_LINE`] characters.
fn clean(line: &str) -> String {
    let mut out = String::with_capacity(line.len().min(MAX_LINE));
    let mut kept = 0;
    let mut chars = line.chars().peekable();
    while let Some(character) = chars.next() {
        if character == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            // A control sequence ends at its first byte in `@`..=`~`.
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
        } else if character != '\r' && kept < MAX_LINE {
            out.push(character);
            kept += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests;
