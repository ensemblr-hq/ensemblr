//! A private FIFO relay that holds tool hooks until their caller answers.

mod dir;
mod held;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::{Lines, PermissionDecision, PermissionRequestId, TOOL_GATE_TIMEOUT};
use nix::errno::Errno;
use serde_json::Value;
use tokio::io::AsyncWriteExt;
use tokio::net::unix::pipe;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::{self, Instant};

use self::dir::{CALL_PREFIX, CallDir, RelayDir};
#[cfg(test)]
use self::held::MAX_OPEN_CALLS;
use self::held::{Place, Places};
/// The answer that lets a call go on to the Harness's own rules.
const ALLOW: &str = "allow";
/// The most calls read and not handed on yet. Past it the script waits.
const CALL_BACKLOG: usize = 32;
/// How long to wait before opening a call again when this process is out of
/// files.
const OUT_OF_FILES_WAIT: Duration = Duration::from_millis(100);
/// What the model is told about a call there was no room to keep.
const CROWDED: &str = "Too many tool calls are waiting for an answer, so this one was refused.";
/// What a deny with no reason of its own says, as a Harness takes a block with
/// an empty reason for a hook that failed, and runs the call.
const REFUSED: &str = "This call was refused.";
/// How long an answer waits for the script to open its FIFO.
const ANSWER_WAIT: Duration = Duration::from_secs(30);
/// How long the script waits for its answer before it blocks the call:
/// past the caller's [`TOOL_GATE_HOLD`](crate::TOOL_GATE_HOLD),
/// short of the timeout the Harness is given for the hook.
const SCRIPT_DEADLINE: Duration = TOOL_GATE_TIMEOUT.saturating_sub(Duration::from_mins(30));
/// The token's length: 16 random bytes in hex.
const TOKEN_LEN: usize = 32;

/// The script, `$1` being the session's directory and `$2` its deadline in
/// seconds. No `'`, `\\` or `\'` in it, so it passes through any login
/// shell, fish's too, in single quotes. `printf`, as `dash`'s `echo` would
/// expand the JSON's escapes. The timer kills the `cat` reading `a` by its
/// pid at the deadline, so it ends even with `a` gone while it waits to
/// open it. Its trap stops its `sleep` once answered. The script's
/// `fail` function writes the blocking reason on stderr, where a Harness reads
/// it.
const SCRIPT: &str = r#"fail() { echo "This call could not be checked, so it did not run." >&2; exit 2; }; d="$1"; c=$(mktemp -d "$d/c.XXXXXX") || fail; t=$(od -An -N16 -tx1 /dev/urandom | tr -dc 0-9a-f); [ ${#t} -eq 32 ] || fail; mkfifo "$c/a" && cat > "$c/r" && printf "%s %s\n" "$c" "$t" > "$d/q" || fail; a=$(cat "$c/a" & p=$!; (n=0; while [ $n -lt "$2" ] && [ -p "$c/a" ]; do sleep 1; n=$((n+1)); done; sleep 1; kill $p) > /dev/null 2>&1 & k=$!; wait $p; kill $k 2> /dev/null); case "$a" in "allow $t") exit 0 ;; "deny $t "*) printf "%s\n" "${a#"deny $t "}" >&2; exit 2 ;; esac; fail"#;

/// One session's end of the hook.
#[derive(Debug)]
pub struct HookRelay {
    directory: Arc<RelayDir>,
    calls: mpsc::Receiver<Call>,
    reader: JoinHandle<()>,
    /// Each call handed on and not answered yet, by its request's id.
    open: HashMap<PermissionRequestId, Call>,
    next_id: u64,
    /// Prefix for this relay's permission request ids.
    prefix: String,
}

/// One call the hook asks about.
#[derive(Debug)]
struct Call {
    directory: CallDir,
    /// The script's token, which its answer has to carry.
    token: String,
    input: Value,
    /// When the script posted it, since which its own deadline runs.
    posted: SystemTime,
    /// Held until the call is answered and gone.
    _place: Place,
}

impl HookRelay {
    /// Opens a private relay under `parent`, or the temporary directory when
    /// absent, and uses `prefix` for the ids returned by `next_call`.
    ///
    /// # Errors
    ///
    /// When the directory or its queue can't be made.
    pub fn open(parent: Option<&Path>, prefix: &str) -> io::Result<Self> {
        let directory = Arc::new(RelayDir::create(parent)?);
        let (receiver, keep_open) = directory.open_queue()?;
        let (sender, calls) = mpsc::channel(CALL_BACKLOG);
        let reader = tokio::spawn(read_queue(
            receiver,
            keep_open,
            Arc::clone(&directory),
            sender,
        ));
        Ok(Self {
            directory,
            calls,
            reader,
            open: HashMap::new(),
            next_id: 0,
            prefix: prefix.to_owned(),
        })
    }

    /// The hook's command line, for the shell the Harness runs it with.
    #[must_use]
    pub fn command(&self) -> String {
        self.command_with(SCRIPT_DEADLINE)
    }

    /// Builds the hook command with the supplied answer deadline.
    #[must_use]
    pub fn command_with(&self, deadline: Duration) -> String {
        format!(
            "/bin/sh -c '{SCRIPT}' ensemblr-gate '{}' {}",
            self.directory.path().display(),
            deadline.as_secs()
        )
    }

    /// Returns the next raw hook input, its prefixed id and time held. Cancel safe.
    pub async fn next_call(&mut self) -> HookCall {
        let Some(mut call) = self.calls.recv().await else {
            return std::future::pending().await;
        };
        self.next_id += 1;
        let id = PermissionRequestId::new(format!("{}-{}", self.prefix, self.next_id));
        let input = call.input.take();
        let waited = call.posted.elapsed().unwrap_or_default();
        self.open.insert(id.clone(), call);
        HookCall { id, input, waited }
    }

    /// Sends `decision` when `id` names a pending hook call and reports
    /// whether it took the answer.
    pub fn answer(&mut self, id: &PermissionRequestId, decision: &PermissionDecision) -> bool {
        let Some(call) = self.open.remove(id) else {
            return false;
        };
        let line = answer_line(decision, &call.token);
        tokio::spawn(reply(call, line));
        true
    }
}

impl Drop for HookRelay {
    /// Stops reading the queue and removes the session's directory.
    fn drop(&mut self) {
        self.reader.abort();
        self.directory.clear();
    }
}

/// A held hook call, its original input and time already spent waiting.
#[derive(Debug)]
pub struct HookCall {
    /// The caller-prefixed permission id.
    pub id: PermissionRequestId,
    /// The hook's original JSON payload.
    pub input: Value,
    /// Time since the shell posted the call.
    pub waited: Duration,
}

/// What the script with `token` reads for `decision`. The hook can't
/// change a command, so an allow's new input is dropped.
fn answer_line(decision: &PermissionDecision, token: &str) -> String {
    match decision {
        PermissionDecision::Allow { .. } => format!("{ALLOW} {token}"),
        PermissionDecision::Deny { message, .. } => {
            let reason = if message.trim().is_empty() {
                REFUSED
            } else {
                message
            };
            format!("deny {token} {reason}")
        }
    }
}

/// Reads the queue for as long as the session lasts. The `receiver`
/// reads bounded lines naming calls in `directory`, and `_keep_open`
/// keeps it live between calls. Ordinary calls go to `calls`. A call gets a
/// place of the session's [`Places`] before anything of it is opened, so the
/// queue waits while every place is taken. If the queue closes, remove the
/// directory so the script refuses new calls.
async fn read_queue(
    receiver: pipe::Receiver,
    _keep_open: pipe::Sender,
    directory: Arc<RelayDir>,
    calls: mpsc::Sender<Call>,
) {
    let places = Places::new();
    let mut lines = Lines::new(receiver);
    while let Some(line) = lines.next_line().await {
        let Some((name, token)) = call_line(directory.path(), &line) else {
            tracing::warn!("skipping a gate call from outside its directory");
            continue;
        };
        let Some(place) = places.take(&name).await else {
            continue;
        };
        let Some(call) = open_call(&directory, &name, ANSWER_WAIT).await else {
            continue;
        };
        match read_call(call, token, place).await {
            Some((call, Some(why))) => {
                let refusal = answer_line(&PermissionDecision::deny(why), &call.token);
                tokio::spawn(reply(call, refusal));
            }
            Some((call, None)) => {
                if calls.send(call).await.is_err() {
                    break;
                }
            }
            None => {}
        }
    }
    directory.clear();
}

/// Opens the call directory `name` of `directory`, waiting out a moment with
/// no file left to open, but no longer than `give_up`. Returns `None` when
/// there is no such call or it can't be opened, and takes its answer FIFO
/// away then, so the script refuses the call rather than waiting out its
/// deadline.
async fn open_call(directory: &Arc<RelayDir>, name: &str, give_up: Duration) -> Option<CallDir> {
    let deadline = Instant::now() + give_up;
    loop {
        match directory.call(name) {
            Ok(call) => return Some(call),
            Err(error) if out_of_files(&error) && Instant::now() < deadline => {
                time::sleep(OUT_OF_FILES_WAIT).await;
            }
            Err(error) => {
                tracing::warn!(%error, "refusing a gate call whose directory can't be opened");
                directory.abandon(name);
                return None;
            }
        }
    }
}

/// Whether `error` says that this process, or the system, has no file left.
fn out_of_files(error: &io::Error) -> bool {
    matches!(
        error.raw_os_error(),
        Some(code) if code == Errno::EMFILE as i32 || code == Errno::ENFILE as i32
    )
}

/// Reads the hook input of the call in `directory`, off the async threads,
/// keeping it in `place`. Returns the call, with why to refuse it when its
/// input can't be read or kept, or `None` when the read itself was lost.
async fn read_call(
    directory: CallDir,
    token: String,
    mut place: Place,
) -> Option<(Call, Option<&'static str>)> {
    let read = move || {
        let unread = |why| (Value::Null, SystemTime::now(), Some(why));
        let (input, posted, refusal) = match directory.request() {
            Ok((input, bytes, posted)) if place.keep(bytes) => (input, posted, None),
            Ok(_) => unread(CROWDED),
            Err(error) => {
                tracing::warn!(%error, "refusing a gate call that can't be read");
                unread("The hook's input couldn't be read.")
            }
        };
        let call = Call {
            directory,
            token,
            input,
            posted,
            _place: place,
        };
        (call, refusal)
    };
    tokio::task::spawn_blocking(read).await.ok()
}

/// The name of the call directory a queue line names, when it is one of
/// `directory`'s, and the call's token.
fn call_line(directory: &Path, line: &str) -> Option<(String, String)> {
    let (path, token) = line.trim_end().rsplit_once(' ')?;
    let token_ok = token.len() == TOKEN_LEN && token.bytes().all(|byte| byte.is_ascii_hexdigit());
    let path = PathBuf::from(path);
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| name.starts_with(CALL_PREFIX) && name.len() > CALL_PREFIX.len())?;
    (token_ok && path.parent() == Some(directory)).then(|| (name.to_owned(), token.to_owned()))
}

/// Writes `line` to the call's answer FIFO, which the script opens right after
/// posting the call, then removes the call and gives up its place. Gives up
/// after [`ANSWER_WAIT`], and the script then refuses the call itself.
async fn reply(call: Call, line: String) {
    let deadline = Instant::now() + ANSWER_WAIT;
    let sender = loop {
        match call.directory.answer() {
            Ok(sender) => break Some(sender),
            Err(error)
                if (error.raw_os_error() == Some(Errno::ENXIO as i32) || out_of_files(&error))
                    && Instant::now() < deadline =>
            {
                time::sleep(Duration::from_millis(10)).await;
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't answer the gate hook; it refuses the call");
                break None;
            }
        }
    };
    if let Some(mut sender) = sender {
        let line = format!("{line}\n");
        let written = time::timeout_at(deadline, sender.write_all(line.as_bytes())).await;
        if !matches!(written, Ok(Ok(()))) {
            tracing::warn!("couldn't answer the gate hook; it refuses the call");
        }
    }
    call.directory.remove();
}

#[cfg(test)]
mod planted;
#[cfg(test)]
mod tests;
