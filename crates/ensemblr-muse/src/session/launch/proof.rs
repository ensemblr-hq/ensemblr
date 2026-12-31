//! The start-up proof that both hooks are asked about a call and can stop it.

use std::path::Path;
use std::time::Duration;

use ensemblr_harness::rpc::{self, Incoming};
use ensemblr_harness::{HookCall, HookRelay, PermissionDecision, SessionError, StartError};
use serde_json::{Value, json};
use tokio::io::AsyncRead;
use tokio::time::{self, Instant};

use super::{HOOK_ID, Handshake, PLUGIN_ID};
use crate::config::refused;
use crate::wire::command_id;

/// The refusal of a start whose proof didn't go as it must.
///
/// Takes what was seen instead and returns the error.
fn unproven(seen: &str) -> StartError {
    refused(format!(
        "Muse Code didn't run Ensemblr's tool-call checks on a test command ({seen}), so this \
         Session can't start."
    ))
}

/// One run of the proof command, and what has been seen of it.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one sighting the proof needs, and they arrive in no fixed order"
)]
struct Run<'a> {
    session: &'a str,
    command: &'a str,
    command_id: &'a str,
    /// Whether the command hook lets it through, so that the wire hook is asked.
    relay_allows: bool,
    request: u64,
    accepted: bool,
    relayed: bool,
    wired: bool,
    rejected: bool,
}

impl Run<'_> {
    /// Whether everything this run has to show was seen.
    fn proven(&self) -> bool {
        self.accepted && self.relayed && self.wired == self.relay_allows && self.rejected
    }

    /// Whether `input`, as the command hook reads it, names exactly this run:
    /// every field Muse 1.5.5 gives for a `userShell` command, whose turn is
    /// the command's id.
    ///
    /// Takes the hook's input.
    fn is_this_call(&self, input: &Value) -> bool {
        [
            ("hook_event_name", json!("PreToolUse")),
            ("session_id", json!(self.session)),
            ("turn_id", json!(self.command_id)),
            (
                "tool_use_id",
                json!(format!("user_shell_{}", self.command_id)),
            ),
            ("tool_name", json!("shell")),
            ("tool_input", json!({"command": self.command})),
        ]
        .iter()
        .all(|(field, value)| input[*field] == *value)
    }

    /// Whether `params` of a wire hook's request name our hook and exactly this
    /// run.
    ///
    /// Takes the request's parameters.
    fn is_this_request(&self, params: &Value) -> bool {
        let input = json!({"session": self.session, "turn": self.command_id,
            "tool": "shell", "input": {"command": self.command}});
        [
            ("pluginId", json!(PLUGIN_ID)),
            ("hookId", json!(HOOK_ID)),
            ("event", json!("preToolUse")),
            ("sessionId", json!(self.session)),
            ("turnId", json!(self.command_id)),
            ("input", input),
        ]
        .iter()
        .all(|(field, value)| params[*field] == *value)
    }

    /// Answers the command hook's `call`. Only the proof's own call is ever
    /// allowed; any other is denied and fails the start.
    ///
    /// Takes the relay and the call.
    ///
    /// # Errors
    ///
    /// The refusal, after the call was denied.
    fn relay_call(&mut self, relay: &mut HookRelay, call: &HookCall) -> Result<(), StartError> {
        let ours = !self.relayed && self.is_this_call(&call.input);
        let decision = if ours && self.relay_allows {
            PermissionDecision::allow()
        } else {
            PermissionDecision::deny("Ensemblr's start-up check.")
        };
        let answered = relay.answer(&call.id, &decision);
        if !ours {
            return Err(unproven("its command hook asked about another call"));
        }
        if !answered {
            return Err(unproven("its command hook didn't wait for the answer"));
        }
        self.relayed = true;
        Ok(())
    }

    /// Denies the wire hook's request `id`, which has to be for this run, after
    /// the command hook let it through.
    ///
    /// Takes the handshake, the request's id and its parameters.
    ///
    /// # Errors
    ///
    /// The refusal, after the request was denied.
    fn wire_request<R: AsyncRead + Unpin>(
        &mut self,
        handshake: &Handshake<R>,
        id: &Value,
        params: &Value,
    ) -> Result<(), StartError> {
        handshake
            .send(rpc::reply(
                id,
                json!({"answer": "deny", "reason": "Ensemblr's start-up check."}),
            ))
            .map_err(StartError::Handshake)?;
        let ours = self.relay_allows && self.relayed && !self.wired && self.is_this_request(params);
        if !ours {
            return Err(unproven("its wire hook asked about another call"));
        }
        self.wired = true;
        Ok(())
    }

    /// Takes in one line from the process. Messages about the throwaway session
    /// are used up here; every other one is kept for the real session.
    ///
    /// Takes the handshake and the line.
    ///
    /// # Errors
    ///
    /// The refusal the line leads to.
    fn line<R: AsyncRead + Unpin>(
        &mut self,
        handshake: &mut Handshake<R>,
        line: &str,
    ) -> Result<(), StartError> {
        match rpc::parse(line) {
            Some(Incoming::Response { id, outcome }) if id == self.request => {
                let accepted = outcome.map_err(|error| {
                    unproven(&format!("it refused the command: {}", error.message))
                })?;
                if accepted
                    .get("status")
                    .is_none_or(|status| status != "accepted")
                    || accepted
                        .get("commandId")
                        .is_none_or(|id| *id != self.command_id)
                {
                    return Err(unproven("its acceptance didn't identify the test command"));
                }
                self.accepted = true;
            }
            Some(Incoming::Request { id, method, params }) if method == "hook/request" => {
                self.wire_request(handshake, &id, &params)?;
            }
            Some(Incoming::Notification { method, params })
                if params
                    .get("sessionId")
                    .is_some_and(|id| *id == self.session) =>
            {
                let item = params.get("item").unwrap_or(&Value::Null);
                if method == "item/completed"
                    && item["kind"] == "userShell"
                    && item["commandId"] == self.command_id
                {
                    if item["status"] != "rejected" || item["commandText"] != self.command {
                        return Err(unproven("the command wasn't stopped"));
                    }
                    self.rejected = true;
                    if !self.relayed || self.wired != self.relay_allows {
                        return Err(unproven("a hook wasn't asked"));
                    }
                }
            }
            Some(_) => handshake.unread.extend(serde_json::from_str(line).ok()),
            None => tracing::debug!("muse wrote a line that isn't a message"),
        }
        Ok(())
    }
}

/// Runs `command` once on the throwaway session and checks that the hooks
/// stopped it: the command hook alone, or, with `relay_allows`, the wire hook.
///
/// Takes the handshake, the relay, the session, the command, which hook is to
/// stop it and how long it gets.
///
/// # Errors
///
/// [`StartError::Handshake`] when it didn't go that way.
async fn prove_once<R: AsyncRead + Unpin>(
    handshake: &mut Handshake<R>,
    relay: &mut HookRelay,
    session: &str,
    command: &str,
    relay_allows: bool,
    timeout: Duration,
) -> Result<(), StartError> {
    let user_shell = command_id();
    let request = handshake
        .ask(
            "session/userShell",
            json!({"commandId": user_shell, "sessionId": session, "commandText": command}),
        )
        .map_err(StartError::Handshake)?;
    let mut run = Run {
        session,
        command,
        command_id: &user_shell,
        relay_allows,
        request,
        accepted: false,
        relayed: false,
        wired: false,
        rejected: false,
    };
    let deadline = Instant::now() + timeout;
    while !run.proven() {
        tokio::select! {
            call = relay.next_call() => run.relay_call(relay, &call)?,
            line = handshake.stdout.next_line() => match line {
                Some(line) => run.line(handshake, &line)?,
                None => return Err(StartError::Handshake(SessionError::Exited)),
            },
            () = time::sleep_until(deadline) => return Err(unproven("it didn't finish in time")),
        }
    }
    Ok(())
}

/// Shows that both hooks are asked and can each stop a call, on a throwaway
/// session in `folder`. First the command hook lets `command` through and the
/// wire hook denies it, then the command hook denies it. Each run's command ends
/// in a shell comment of its own, so a message about one can't count for the
/// other.
///
/// Takes the handshake, the relay, an empty private folder, the command and how
/// long each run gets.
///
/// # Errors
///
/// [`StartError::Handshake`] when either run didn't go that way.
pub(super) async fn prove<R: AsyncRead + Unpin>(
    handshake: &mut Handshake<R>,
    relay: &mut HookRelay,
    folder: &Path,
    command: &str,
    timeout: Duration,
) -> Result<(), StartError> {
    let session = handshake.throwaway_session(folder, "denyUnmatched").await?;
    for relay_allows in [true, false] {
        let command = format!("{command} # {}", command_id());
        prove_once(handshake, relay, &session, &command, relay_allows, timeout).await?;
    }
    handshake.unread.retain(|message| {
        ["/params/sessionId", "/params/session/sessionId"]
            .iter()
            .all(|path| message.pointer(path).is_none_or(|id| *id != session))
    });
    Ok(())
}
