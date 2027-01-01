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
//!    when none comes by the shared relay’s script deadline, or once the session takes `a`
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

pub(crate) mod probe;
use crate::codex::OLDEST_SUPPORTED;
use ensemblr_harness::{
    CliVersion, Event, HookRelay, PermissionDecision, PermissionRequest, PermissionRequestId,
    TOOL_GATE_TIMEOUT, WAITED_SECS,
};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{fmt::Write as _, io, path::Path};
/// The first Codex release whose hooks take `onFailure`, which blocks a call
/// whose hook can't start, times out or exits with an error. An older one runs
/// the call.
pub(crate) const FAILURE_POLICY_SINCE: CliVersion = CliVersion::new(0, 173, 0);
/// The matcher for shell commands and every model-facing MCP tool.
const MATCHER: &str = "^(Bash|mcp__.*)$";
/// Codex's hook name for a shell command.
const BASH: &str = "Bash";
/// A policy name with no trusted, Connector or control-tool identity.
const UNKNOWN_MCP: &str = "Codex MCP tool";
/// The key Codex keeps the hook's trust under: the first handler of the
/// first `PreToolUse` group of the session's own config layer.
pub(crate) const HOOK_KEY: &str = "/<session-flags>/config.toml:pre_tool_use:0:0";

/// Codex's trust configuration and interpretation of the shared hook relay.
#[derive(Debug)]
pub(crate) struct Relay {
    relay: HookRelay,
    blocks_on_failure: bool,
}
impl Relay {
    /// Opens a private relay under `parent`, retaining Codex's failure policy.
    pub(crate) fn open(parent: Option<&Path>, blocks_on_failure: bool) -> io::Result<Self> {
        Ok(Self {
            relay: HookRelay::open(parent, "gate")?,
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

    /// Returns Codex's unchanged shell command.
    pub(crate) fn command(&self) -> String {
        self.relay.command()
    }
    /// Builds the shell command using `deadline` for its answer wait.
    pub(crate) fn command_with(&self, deadline: std::time::Duration) -> String {
        self.relay.command_with(deadline)
    }
    /// Returns the next policy event, allowing possible control tools directly.
    pub(crate) async fn next_event(&mut self) -> Event {
        loop {
            let call = self.relay.next_call().await;
            if possible_control_server(&call.input) {
                self.relay.answer(&call.id, &PermissionDecision::allow());
                continue;
            }
            let mut asked = request(call.id, call.input);
            let waited = call.waited.as_secs();
            if waited > 0 {
                asked.extra.insert(WAITED_SECS.to_owned(), waited.into());
            }
            return Event::ToolGate(asked);
        }
    }
    /// Answers the pending hook `id` with `decision`, returning whether it existed.
    pub(crate) fn answer(
        &mut self,
        id: &PermissionRequestId,
        decision: &PermissionDecision,
    ) -> bool {
        self.relay.answer(id, decision)
    }
}
/// The key in [`PermissionRequest::extra`] for the turn a hook's call belongs
/// to. The translator, which knows whose turn that is, takes it out again.
pub(crate) const TURN: &str = "turn_id";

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
        extra: text(TURN)
            .map(|turn| (TURN.to_owned(), turn.into()))
            .into_iter()
            .collect(),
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

#[cfg(test)]
mod tests;
