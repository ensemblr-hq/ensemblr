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
//!    answer to `a`: `allow <token>`, or `deny <token> <reason>`. A possible control server call continues without
//!    emitting an event so Codex can present the raw names for approval.
//! 3. The script exits 0 on `allow <token>`. Anything else blocks the call:
//!    exit 2 with the reason on stderr for a deny, for any other answer, and
//!    when none comes by [`SCRIPT_DEADLINE`]. A deny is never printed on
//!    stdout, where a shell profile's own output would stop Codex reading it.
//!
//! Codex runs unsandboxed (ADR 0109), so the commands it runs can reach
//! the directory: the token keeps a blind `allow` written to every `a`
//! from passing a call, and the deadline keeps a call whose line someone
//! else read off `q` from waiting out Codex's timeout, which lets it run.
//! A process of the agent's that reads `q` and answers `a` itself, or
//! kills the script, still gets past it: only an OS sandbox around Codex
//! would close that.
//!
//! Codex runs a hook only once it is trusted, by a hash of its definition
//! (`hooks.state`); the thread's own config carries that hash, and the
//! start checks with `hooks/list` that Codex agrees, so a hook Codex skips
//! fails the start instead of letting every command through. Codex lets a
//! call run when its hook times out, so the hook's timeout is
//! [`TOOL_GATE_TIMEOUT`], which the caller answers well within.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::Permissions;
use std::io::{self, ErrorKind};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_harness::{
    Event, Lines, PermissionDecision, PermissionRequest, PermissionRequestId, TOOL_GATE_TIMEOUT,
};
use nix::errno::Errno;
use nix::sys::stat::Mode;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::unix::pipe;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::{self, Instant};

use crate::codex::OLDEST_SUPPORTED;

/// The FIFO the script posts each call's directory to.
const QUEUE: &str = "q";
/// Each call's FIFO for the answer, in its own directory.
const ANSWER: &str = "a";
/// Each call's hook input, in its own directory.
const REQUEST: &str = "r";
/// What each call's directory is named after.
const CALL_PREFIX: &str = "c.";
/// The answer that lets a call go on to Codex's own rules.
const ALLOW: &str = "allow";
/// The matcher for shell commands and every model-facing MCP tool.
const MATCHER: &str = "^(Bash|mcp__.*)$";
/// Codex's hook name for a shell command.
const BASH: &str = "Bash";
/// A policy name with no trusted, Connector or control-tool identity.
const UNKNOWN_MCP: &str = "Codex MCP tool";
/// The largest hook input read; a bigger one is refused.
const MAX_REQUEST: u64 = 16 * 1024 * 1024;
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
const SCRIPT: &str = r#"fail() { echo "Ensemblr could not judge this call." >&2; exit 2; }; d="$1"; c=$(mktemp -d "$d/c.XXXXXX") || fail; t=$(od -An -N16 -tx1 /dev/urandom | tr -dc 0-9a-f); [ ${#t} -eq 32 ] || fail; mkfifo "$c/a" && cat > "$c/r" && printf "%s %s\n" "$c" "$t" > "$d/q" || fail; a=$(cat "$c/a" & p=$!; (sleep "$2" & s=$!; trap "kill $s; exit" TERM; wait $s; kill $p) > /dev/null 2>&1 & k=$!; wait $p; kill $k 2> /dev/null); case "$a" in "allow $t") exit 0 ;; "deny $t "*) printf "%s\n" "${a#"deny $t "}" >&2; exit 2 ;; esac; fail"#;

/// One session's end of the hook.
#[derive(Debug)]
pub(crate) struct Relay {
    directory: tempfile::TempDir,
    calls: mpsc::UnboundedReceiver<Call>,
    reader: JoinHandle<()>,
    /// Each call handed on and not answered yet, by its request's id.
    open: HashMap<PermissionRequestId, Call>,
    next_id: u64,
}

/// One call the hook asks about.
#[derive(Debug)]
struct Call {
    directory: PathBuf,
    /// The script's token, which its answer has to carry.
    token: String,
    input: Value,
}

impl Relay {
    /// Makes the session's directory and starts reading it.
    pub(crate) fn open() -> io::Result<Self> {
        let directory = tempfile::Builder::new()
            .prefix("ensemblr-codex-gate-")
            .permissions(Permissions::from_mode(0o700))
            .tempdir()?;
        let path = directory.path();
        let usable = path
            .to_str()
            .is_some_and(|path| !path.contains(['\'', '\\', '\n']));
        if !usable {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "the gate's directory can't be quoted for a shell",
            ));
        }
        let queue = path.join(QUEUE);
        nix::unistd::mkfifo(&queue, Mode::S_IRUSR | Mode::S_IWUSR)?;
        let receiver = pipe::OpenOptions::new().open_receiver(&queue)?;
        // Held open, so the queue never reads as ended between calls.
        let keep_open = pipe::OpenOptions::new().open_sender(&queue)?;
        let (sender, calls) = mpsc::unbounded_channel();
        let reader = tokio::spawn(read_queue(receiver, keep_open, path.to_owned(), sender));
        Ok(Self {
            directory,
            calls,
            reader,
            open: HashMap::new(),
            next_id: 0,
        })
    }

    /// The thread's `hooks` table: the hook, enabled and trusted.
    pub(crate) fn thread_config(&self) -> Value {
        let handler = json!({
            "async": false,
            "command": self.command(),
            "timeout": TOOL_GATE_TIMEOUT.as_secs(),
            "type": "command",
        });
        let trusted = trust_hash(&handler);
        json!({
            "PreToolUse": [{"matcher": MATCHER, "hooks": [handler]}],
            "state": {HOOK_KEY: {"enabled": true, "trusted_hash": trusted}},
        })
    }

    /// The hook's command line, for Codex's `$SHELL -lc`.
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
        let event = Event::ToolGate(request(id.clone(), call.input.take()));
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
        tokio::spawn(reply(call.directory, answer_line(decision, &call.token)));
        true
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.reader.abort();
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
/// trusted, which names the versions that never report it.
pub(crate) fn untrusted() -> String {
    format!(
        "Codex didn't report Ensemblr's gate hook as enabled and trusted, so its tool calls \
         can't be checked. Codex before {OLDEST_SUPPORTED} never reports it."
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

/// Codex's trust hash of the hook: SHA-256 of its definition as JSON with
/// sorted keys (`codex-rs/hooks`' `hook_hash`, Codex 0.167).
fn trust_hash(handler: &Value) -> String {
    // serde_json's map sorts its keys, so this is Codex's canonical form.
    let identity = json!({"event_name": "pre_tool_use", "hooks": [handler], "matcher": MATCHER});
    let digest = Sha256::digest(identity.to_string().as_bytes());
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
/// keeps it live between calls. Ordinary calls go to `calls`. If the
/// queue closes, remove the directory so the script refuses new calls.
async fn read_queue(
    receiver: pipe::Receiver,
    _keep_open: pipe::Sender,
    directory: PathBuf,
    calls: mpsc::UnboundedSender<Call>,
) {
    let mut lines = Lines::new(receiver);
    while let Some(line) = lines.next_line().await {
        let Some((call, token)) = call_line(&directory, &line) else {
            tracing::warn!("skipping a gate call from outside its directory");
            continue;
        };
        match read_request(&call).await {
            Ok(input) if possible_control_server(&input) => {
                let pass = answer_line(&PermissionDecision::allow(), &token);
                tokio::spawn(reply(call, pass));
            }
            Ok(input) => {
                let call = Call {
                    directory: call,
                    token,
                    input,
                };
                if calls.send(call).is_err() {
                    break;
                }
            }
            Err(error) => {
                tracing::warn!(%error, "refusing a gate call that can't be read");
                let refusal = PermissionDecision::deny("Ensemblr couldn't read this call.");
                tokio::spawn(reply(call, answer_line(&refusal, &token)));
            }
        }
    }
    if let Err(error) = tokio::fs::remove_dir_all(&directory).await {
        tracing::debug!(%error, "couldn't remove the gate's directory");
    }
}

/// The call directory a queue line names, when it is one of `directory`'s,
/// and the call's token.
fn call_line(directory: &Path, line: &str) -> Option<(PathBuf, String)> {
    let (path, token) = line.trim_end().rsplit_once(' ')?;
    let token_ok = token.len() == TOKEN_LEN && token.bytes().all(|byte| byte.is_ascii_hexdigit());
    let path = PathBuf::from(path);
    let named = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(CALL_PREFIX) && name.len() > CALL_PREFIX.len());
    (token_ok && named && path.parent() == Some(directory)).then(|| (path, token.to_owned()))
}

async fn read_request(call: &Path) -> io::Result<Value> {
    // Read through a limit, not sized first: the file can grow after a check.
    let mut bytes = Vec::new();
    tokio::fs::File::open(call.join(REQUEST))
        .await?
        .take(MAX_REQUEST + 1)
        .read_to_end(&mut bytes)
        .await?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_REQUEST {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "the hook's input is too big",
        ));
    }
    serde_json::from_slice(&bytes).map_err(io::Error::from)
}

/// Writes `line` to the call's answer FIFO, then removes the call.
async fn reply(call: PathBuf, line: String) {
    let fifo = call.join(ANSWER);
    let deadline = Instant::now() + ANSWER_WAIT;
    // The script opens the FIFO right after posting the call.
    let sender = loop {
        match pipe::OpenOptions::new().open_sender(&fifo) {
            Ok(sender) => break Some(sender),
            Err(error)
                if error.raw_os_error() == Some(Errno::ENXIO as i32)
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
    if let Some(mut sender) = sender
        && let Err(error) = sender.write_all(format!("{line}\n").as_bytes()).await
    {
        tracing::warn!(%error, "couldn't answer Codex's gate hook; it refuses the call");
    }
    if let Err(error) = tokio::fs::remove_dir_all(&call).await {
        tracing::debug!(%error, "couldn't remove a gate call's directory");
    }
}

#[cfg(test)]
mod tests;
