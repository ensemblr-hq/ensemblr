//! Codex's `PreToolUse` hook for shell and ordinary model MCP calls
//! ([`ensemblr_harness::SpawnSettings::gate_tool_calls`], ADRs 0169 and 0224). Codex's rules
//! and approval flow still apply after the hook lets a call continue.
//!
//! Codex asks over the app-server only about commands its rules leave
//! open: one the user's `~/.codex/rules` allow runs unasked. Its hooks run
//! before those rules, but only as programs, so the thread gets one small
//! `sh` script and the session a private directory to talk to it through:
//!
//! 1. The script makes `c.XXXXXX/` in the directory, with a FIFO `a` in
//!    it, writes the hook's input to `c.XXXXXX/r`, draws a random token,
//!    and writes that directory's path and the token, one line, to the
//!    directory's FIFO `q`, which the session reads.
//! 2. The session hands the call on as [`Event::ToolGate`] and writes its
//!    answer to `a`: `allow <token>`, or `deny <token> <reason>`. A possible
//!    control server call continues without emitting an event so Codex can
//!    present the raw names for approval.
//! 3. The script exits 0 on `allow <token>`. Anything else blocks the call:
//!    exit 2 with the reason on stderr for a deny, for any other answer, and
//!    when none comes by [`SCRIPT_DEADLINE`], or once the session takes `a`
//!    away, which it does when it can't answer. A deny is never printed on
//!    stdout, where a shell profile's own output would stop Codex reading it.
//!
//! The commands Codex runs can reach the directory, as they run unsandboxed
//! (Ensemblr, ADR 0109) or in the same sandbox as the script (Concierge,
//! ADR 0299): the token keeps a blind `allow` written to every `a`
//! from passing a call, and the deadline keeps a call whose line someone
//! else read off `q` from waiting out Codex's timeout, which lets it run.
//! A process of the agent's that reads `q` and answers `a` itself, or
//! kills the script, still gets past it: the hook asks for approval, it is
//! not an operating system limit. The `dir` module says how the session
//! treats what such a process plants in the directory.
//!
//! Codex runs a hook only once it is trusted, by a hash of its definition
//! (`hooks.state`); the thread's own config carries that hash, and the
//! start checks with `hooks/list` that Codex agrees, so a hook Codex skips
//! fails the start instead of letting every command through. Codex lets a
//! call run when its hook times out, fails or can't start, so the hook's
//! timeout is [`TOOL_GATE_TIMEOUT`], which the caller answers well within,
//! and a session that has to fail closed asks Codex to block on a failure
//! ([`FAILURE_POLICY_SINCE`]) and runs the hook once before its first
//! message (the `probe` module).

mod dir;
mod held;
pub(crate) mod probe;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use ensemblr_harness::{
    CliVersion, Event, Lines, PermissionDecision, PermissionRequest, PermissionRequestId,
    TOOL_GATE_TIMEOUT, WAITED_SECS,
};
use nix::errno::Errno;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::net::unix::pipe;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::{self, Instant};

use self::dir::{CALL_PREFIX, CallDir, RelayDir};
#[cfg(test)]
use self::held::MAX_OPEN_CALLS;
use self::held::{Place, Places};
use crate::codex::OLDEST_SUPPORTED;

/// The first Codex release whose hooks take `onFailure`, which blocks a call
/// whose hook can't start, times out or exits with an error. An older one runs
/// the call.
pub(crate) const FAILURE_POLICY_SINCE: CliVersion = CliVersion::new(0, 173, 0);
/// The answer that lets a call go on to Codex's own rules.
const ALLOW: &str = "allow";
/// The matcher for shell commands and every model-facing MCP tool.
const MATCHER: &str = "^(Bash|mcp__.*)$";
/// Codex's hook name for a shell command.
const BASH: &str = "Bash";
/// A policy name with no trusted, Connector or control-tool identity.
const UNKNOWN_MCP: &str = "Codex MCP tool";
/// The most calls read and not handed on yet. Past it the script waits.
const CALL_BACKLOG: usize = 32;
/// How long to wait before opening a call again when this process is out of
/// files.
const OUT_OF_FILES_WAIT: Duration = Duration::from_millis(100);
/// What the model is told about a call there was no room to keep.
const CROWDED: &str = "Too many tool calls are waiting for an answer, so this one was refused.";
/// What a deny with no reason of its own says, as Codex takes a block with an
/// empty reason for a hook that failed, and runs the call.
const REFUSED: &str = "This call was refused.";
/// How long an answer waits for the script to open its FIFO.
const ANSWER_WAIT: Duration = Duration::from_secs(30);
/// The key Codex keeps the hook's trust under: the first handler of the
/// first `PreToolUse` group of the session's own config layer.
pub(crate) const HOOK_KEY: &str = "/<session-flags>/config.toml:pre_tool_use:0:0";

/// How long the script waits for its answer before it blocks the call:
/// past the caller's [`TOOL_GATE_HOLD`](ensemblr_harness::TOOL_GATE_HOLD),
/// short of Codex's own timeout.
const SCRIPT_DEADLINE: Duration = TOOL_GATE_TIMEOUT.saturating_sub(Duration::from_mins(30));
/// The token's length: 16 random bytes in hex.
const TOKEN_LEN: usize = 32;

/// The script, `$1` being the session's directory and `$2` its deadline in
/// seconds. No `'`, `\\` or `\'` in it, so it passes through any login
/// shell, fish's too, in single quotes. `printf`, as `dash`'s `echo` would
/// expand the JSON's escapes. The timer kills the `cat` reading `a` by its
/// pid at the deadline, so it ends even with `a` gone while it waits to
/// open it. Its trap stops its `sleep` once answered. The script's
/// `fail` function writes the blocking reason Codex expects on stderr.
const SCRIPT: &str = r#"fail() { echo "This call could not be checked, so it did not run." >&2; exit 2; }; d="$1"; c=$(mktemp -d "$d/c.XXXXXX") || fail; t=$(od -An -N16 -tx1 /dev/urandom | tr -dc 0-9a-f); [ ${#t} -eq 32 ] || fail; mkfifo "$c/a" && cat > "$c/r" && printf "%s %s\n" "$c" "$t" > "$d/q" || fail; a=$(cat "$c/a" & p=$!; (n=0; while [ $n -lt "$2" ] && [ -p "$c/a" ]; do sleep 1; n=$((n+1)); done; sleep 1; kill $p) > /dev/null 2>&1 & k=$!; wait $p; kill $k 2> /dev/null); case "$a" in "allow $t") exit 0 ;; "deny $t "*) printf "%s\n" "${a#"deny $t "}" >&2; exit 2 ;; esac; fail"#;

/// One session's end of the hook.
#[derive(Debug)]
pub(crate) struct Relay {
    directory: Arc<RelayDir>,
    calls: mpsc::Receiver<Call>,
    reader: JoinHandle<()>,
    /// Each call handed on and not answered yet, by its request's id.
    open: HashMap<PermissionRequestId, Call>,
    next_id: u64,
    /// Whether Codex is asked to block a call whose hook fails.
    blocks_on_failure: bool,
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

impl Relay {
    /// Makes the session's directory, in `parent` or else in the temporary
    /// directory, and starts reading it. With `blocks_on_failure`, the thread
    /// asks Codex to block a call whose hook fails, which only a Codex from
    /// [`FAILURE_POLICY_SINCE`] on takes.
    ///
    /// # Errors
    ///
    /// When the directory or its queue can't be made.
    pub(crate) fn open(parent: Option<&Path>, blocks_on_failure: bool) -> io::Result<Self> {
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
            blocks_on_failure,
        })
    }

    /// The thread's `hooks` table: the hook, enabled and trusted.
    pub(crate) fn thread_config(&self) -> Value {
        let mut handler = json!({
            "async": false,
            "command": self.command(),
            "timeout": TOOL_GATE_TIMEOUT.as_secs(),
            "type": "command",
        });
        if self.blocks_on_failure
            && let Some(fields) = handler.as_object_mut()
        {
            fields.insert("onFailure".to_owned(), json!("block"));
        }
        let trusted = trust_hash(&handler);
        json!({
            "PreToolUse": [{"matcher": MATCHER, "hooks": [handler]}],
            "state": {HOOK_KEY: {"enabled": true, "trusted_hash": trusted}},
        })
    }

    /// The hook's command line, for the shell Codex runs it with.
    fn command(&self) -> String {
        self.command_with(SCRIPT_DEADLINE)
    }

    /// Builds the hook command with the supplied answer deadline.
    fn command_with(&self, deadline: Duration) -> String {
        format!(
            "/bin/sh -c '{SCRIPT}' ensemblr-gate '{}' {}",
            self.directory.path().display(),
            deadline.as_secs()
        )
    }

    /// Returns the next call as a gate event. This wait is cancel safe.
    pub(crate) async fn next_event(&mut self) -> Event {
        let Some(mut call) = self.calls.recv().await else {
            return std::future::pending().await;
        };
        self.next_id += 1;
        let id = PermissionRequestId::new(format!("gate-{}", self.next_id));
        let mut asked = request(id.clone(), call.input.take());
        let waited = call.posted.elapsed().map_or(0, |waited| waited.as_secs());
        if waited > 0 {
            asked.extra.insert(WAITED_SECS.to_owned(), waited.into());
        }
        let event = Event::ToolGate(asked);
        self.open.insert(id, call);
        event
    }

    /// Sends `decision` when `id` names a pending hook call and reports
    /// whether it took the answer.
    pub(crate) fn answer(
        &mut self,
        id: &PermissionRequestId,
        decision: &PermissionDecision,
    ) -> bool {
        let Some(call) = self.open.remove(id) else {
            return false;
        };
        let line = answer_line(decision, &call.token);
        tokio::spawn(reply(call, line));
        true
    }
}

impl Drop for Relay {
    /// Stops reading the queue and removes the session's directory.
    fn drop(&mut self) {
        self.reader.abort();
        self.directory.clear();
    }
}

/// Turns hook `input` into the permission request identified by `id`.
/// An MCP hook name is display text only. Its policy name stays unvouched.
fn request(id: PermissionRequestId, mut input: Value) -> PermissionRequest {
    let tool_input = input.get_mut("tool_input").map_or(Value::Null, Value::take);
    let text = |key: &str| input.get(key).and_then(Value::as_str).map(str::to_owned);
    let reported_name = input.get("tool_name").and_then(Value::as_str);
    let tool_name = if reported_name == Some(BASH) {
        BASH
    } else {
        UNKNOWN_MCP
    };
    PermissionRequest {
        id,
        tool_name: tool_name.to_owned(),
        input: tool_input,
        tool_use_id: text("tool_use_id"),
        display_name: reported_name
            .filter(|name| name.starts_with("mcp__"))
            .map(str::to_owned),
        description: None,
        decision_reason: None,
        blocked_path: None,
        agent_id: None,
        extra: Map::new(),
    }
}

/// Whether the hook name in `input` could be one of the control server's
/// tools, whose names all start with `ensemblr_` and have no `__`.
/// Codex emits `mcp__ensemblr__<tool>` on 0.163 through 0.172. When model
/// namespaces collide it can add an underscore and twelve hex digits to the
/// server's part. Either spelling leaves the decision to the approval path.
/// Any other name goes to the gate, such as one from a server called
/// `ensemblr__other`, whose hook name has the same start.
fn possible_control_server(input: &Value) -> bool {
    let Some(suffix) = input
        .get("tool_name")
        .and_then(Value::as_str)
        .and_then(|name| name.strip_prefix("mcp__ensemblr"))
    else {
        return false;
    };
    let tool = suffix.strip_prefix("__").or_else(|| {
        let (hash, tool) = suffix.strip_prefix('_')?.split_once("__")?;
        (hash.len() == 12 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(tool)
    });
    tool.is_some_and(|tool| tool.starts_with("ensemblr_") && !tool.contains("__"))
}

/// The error for a start whose hook Codex doesn't report as enabled and
/// trusted, which names the oldest version that reports it and no product, as
/// both apps show it.
pub(crate) fn untrusted() -> String {
    format!(
        "Codex didn't report an enabled, trusted tool approval hook. Codex {OLDEST_SUPPORTED} \
         or later is required."
    )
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

/// `value` with every object's keys in order. `serde_json`'s map keeps the
/// order they were added in once any crate of the build turns on
/// `preserve_order`, as Concierge's sandbox does.
fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            keys.into_iter()
                .map(|key| (key.clone(), sorted(&map[key])))
                .collect::<Map<_, _>>()
                .into()
        }
        Value::Array(items) => items.iter().map(sorted).collect(),
        other => other.clone(),
    }
}

/// Codex's trust hash of the hook: SHA-256 of its definition as JSON with
/// sorted keys (`codex-rs/hooks`' `hook_hash`, Codex 0.167).
fn trust_hash(handler: &Value) -> String {
    let identity = json!({"event_name": "pre_tool_use", "hooks": [handler], "matcher": MATCHER});
    let digest = Sha256::digest(sorted(&identity).to_string().as_bytes());
    digest
        .iter()
        .fold(String::from("sha256:"), |mut hash, byte| {
            let _ = write!(hash, "{byte:02x}");
            hash
        })
}

/// Whether the `hooks/list` answer shows the expected matcher enabled and trusted.
pub(crate) fn is_trusted(answer: &Value) -> bool {
    answer
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.get("hooks").and_then(Value::as_array))
        .flatten()
        .any(|hook| {
            hook.get("key").and_then(Value::as_str) == Some(HOOK_KEY)
                && hook.get("matcher").and_then(Value::as_str) == Some(MATCHER)
                && hook.get("enabled").and_then(Value::as_bool) == Some(true)
                && hook.get("trustStatus").and_then(Value::as_str) == Some("trusted")
        })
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
            Some((call, None)) if possible_control_server(&call.input) => {
                let pass = answer_line(&PermissionDecision::allow(), &call.token);
                tokio::spawn(reply(call, pass));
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
                tracing::warn!(%error, "couldn't answer Codex's gate hook; it refuses the call");
                break None;
            }
        }
    };
    if let Some(mut sender) = sender {
        let line = format!("{line}\n");
        let written = time::timeout_at(deadline, sender.write_all(line.as_bytes())).await;
        if !matches!(written, Ok(Ok(()))) {
            tracing::warn!("couldn't answer Codex's gate hook; it refuses the call");
        }
    }
    call.directory.remove();
}

#[cfg(test)]
mod planted;
#[cfg(test)]
mod tests;
