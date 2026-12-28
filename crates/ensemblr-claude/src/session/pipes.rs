//! The tasks that own a `claude` process's pipes.
//!
//! Only the writer touches stdin, so a line is never half written and the
//! stdout reader never waits on stdin to keep reading.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ensemblr_harness::{Event, Lines, PermissionDecision, PermissionRequestId, lock};
use serde_json::Value;
use tokio::process::ChildStdout;
use tokio::sync::{mpsc, oneshot};

use crate::control::{ControlRequest, ControlResponse};
use crate::incoming::{self, Incoming};
use crate::outgoing::{self, AskedPermission, Gated};

/// The control request a hook answers through.
const HOOK_CALLBACK: &str = "hook_callback";

/// What the model is told of a call the gate couldn't judge: Claude Code's
/// hook came in a shape the session can't read, or the session was gone.
const UNREADABLE: &str = "The call couldn't be checked, so it was blocked.";

/// What the session waits on, shared with the stdout reader.
#[derive(Debug, Default)]
pub(super) struct Pending {
    /// The session's own control requests, by id, until answered.
    pub(super) controls: HashMap<String, oneshot::Sender<Result<Value, String>>>,
    /// Permission requests until the user answers or Claude Code withdraws
    /// them.
    pub(super) permissions: HashMap<PermissionRequestId, AskedPermission>,
    /// The gate's `hook_callback`s until they are answered, and what each
    /// asked about.
    pub(super) gates: HashMap<PermissionRequestId, Gated>,
    /// The hooks gate the shell, so a `Bash` call the gate passes must ask.
    pub(super) gated_shell: bool,
    /// Whether stdout has ended, after which nothing gets answered.
    pub(super) closed: bool,
}

/// Reads `stdout` and sends the stream to `events`, with diagnostics before
/// the corresponding result. `pending` tracks control replies and tool
/// approvals, `stdin` answers unsupported requests and `runs` filters stale
/// background task frames.
pub(super) async fn read_stdout(
    stdout: ChildStdout,
    events: mpsc::UnboundedSender<Event>,
    pending: Arc<Mutex<Pending>>,
    stdin: mpsc::WeakUnboundedSender<String>,
    runs: Arc<Mutex<incoming::Runs>>,
) {
    let mut lines = Lines::new(stdout);
    let mut diagnostics = incoming::diagnostics::Diagnostics::default();
    while let Some(line) = lines.next_line().await {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parsed = incoming::parse_current(line, &mut lock(&runs));
        let event = match parsed {
            Ok(Some(Incoming::Event(event))) => {
                track_permissions(&pending, &event);
                *event
            }
            Ok(Some(Incoming::ControlResponse(response))) => {
                deliver(&pending, response);
                continue;
            }
            Ok(Some(Incoming::ControlRequest(request))) => turn_down(&stdin, request),
            Ok(None) => continue,
            Err(error) => {
                tracing::warn!(%error, "skipping a line from claude");
                continue;
            }
        };
        if diagnostics
            .before(&event)
            .any(|event| events.send(event).is_err())
        {
            break;
        }
        if let Err(undelivered) = events.send(event) {
            refuse_undelivered(&stdin, &undelivered.0);
            break;
        }
    }
    close(&pending);
}

/// Marks stdout as ended: nothing waiting gets answered any more.
pub(super) fn close(pending: &Mutex<Pending>) {
    let mut pending = lock(pending);
    pending.closed = true;
    // Dropping the senders wakes every waiting control request.
    pending.controls.clear();
    pending.permissions.clear();
    pending.gates.clear();
}

/// Keeps the inputs of open permission requests, so an answer can repeat
/// them, and forgets the ones Claude Code withdraws.
///
/// Questions are answered like a permission request. An answer carries its
/// own input; an allow without one runs the tool as Claude asked.
fn track_permissions(pending: &Mutex<Pending>, event: &Event) {
    match event {
        Event::PermissionRequest(request) => {
            let asked = AskedPermission {
                input: request.input.clone(),
                tool_use_id: request.tool_use_id.clone(),
            };
            lock(pending).permissions.insert(request.id.clone(), asked);
        }
        Event::Question(request) => {
            let asked = AskedPermission {
                input: Value::Object(request.input.clone()),
                tool_use_id: request.tool_use_id.clone(),
            };
            lock(pending).permissions.insert(request.id.clone(), asked);
        }
        Event::ToolGate(request) => {
            let mut pending = lock(pending);
            let gated = Gated::of(request, pending.gated_shell);
            pending.gates.insert(request.id.clone(), gated);
        }
        Event::PermissionCancelled(id) => {
            let mut pending = lock(pending);
            pending.permissions.remove(id);
            pending.gates.remove(id);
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
/// Claude Code doesn't wait on it, and hands it on raw as an event. A
/// `hook_callback` the session can't read is refused instead: a Claude Code
/// older than the hook's `onFailure` lets a call through when its hook
/// errors, and the gate fails closed.
fn turn_down(stdin: &mpsc::WeakUnboundedSender<String>, request: ControlRequest) -> Event {
    tracing::warn!(subtype = %request.subtype, "claude sent a control request Concierge doesn't support");
    let answer = if request.subtype == HOOK_CALLBACK {
        let deny = PermissionDecision::deny(UNREADABLE);
        outgoing::gate_answer(&request.request_id, deny, Gated::Call { asks: false })
    } else {
        let message = format!("Concierge doesn't support {}", request.subtype);
        outgoing::error_answer(&request.request_id, &message)
    };
    if !queue(stdin, answer) {
        tracing::debug!("stdin is closed; can't turn the control request down");
    }
    Event::Unknown(request.raw)
}

/// Refuses a gate nobody is left to answer: its event couldn't be handed
/// on, so the session that would have answered it is gone.
fn refuse_undelivered(stdin: &mpsc::WeakUnboundedSender<String>, event: &Event) {
    if let Event::ToolGate(request) = event {
        let deny = PermissionDecision::deny(UNREADABLE);
        let answer = outgoing::gate_answer(request.id.as_str(), deny, Gated::of(request, false));
        queue(stdin, answer);
    }
}

/// Queues `line` for stdin. Whether it could be.
fn queue(stdin: &mpsc::WeakUnboundedSender<String>, line: String) -> bool {
    stdin
        .upgrade()
        .is_some_and(|stdin| stdin.send(line).is_ok())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use ensemblr_harness::{Event, PermissionRequest, PermissionRequestId};
    use serde_json::{Map, Value, json};
    use tokio::sync::mpsc;

    use super::{Pending, lock, refuse_undelivered, track_permissions, turn_down};
    use crate::control::ControlRequest;

    /// The hook's call `h-1`.
    fn gate() -> Event {
        Event::ToolGate(PermissionRequest {
            id: PermissionRequestId::new("h-1".to_owned()),
            tool_name: "Read".to_owned(),
            input: json!({}),
            tool_use_id: None,
            display_name: None,
            description: None,
            decision_reason: None,
            blocked_path: None,
            agent_id: None,
            extra: Map::new(),
        })
    }

    /// The body of the answer written as `line`.
    fn refusal(line: &str) -> Value {
        let answer: Value = serde_json::from_str(line).unwrap();
        answer["response"]["response"].clone()
    }

    #[test]
    fn a_cancelled_gate_is_forgotten() {
        let pending = Mutex::new(Pending::default());
        let cancelled = Event::PermissionCancelled(PermissionRequestId::new("h-1".to_owned()));

        track_permissions(&pending, &gate());
        track_permissions(&pending, &cancelled);

        assert!(lock(&pending).gates.is_empty());
    }

    #[test]
    fn a_gate_nobody_is_left_to_answer_is_refused() {
        let (stdin, mut written) = mpsc::unbounded_channel();
        refuse_undelivered(&stdin.downgrade(), &gate());
        refuse_undelivered(&stdin.downgrade(), &Event::Unknown(json!({})));

        let answer = refusal(&written.try_recv().unwrap());
        assert_eq!(answer["hookSpecificOutput"]["permissionDecision"], "deny");
        assert!(written.try_recv().is_err(), "only the gate is answered");
    }

    #[test]
    fn a_hook_callback_the_session_cant_read_is_refused_not_failed() {
        let (stdin, mut written) = mpsc::unbounded_channel();
        let request = |subtype: &str| ControlRequest {
            request_id: "r-1".to_owned(),
            subtype: subtype.to_owned(),
            raw: json!({"type": "control_request"}),
        };

        turn_down(&stdin.downgrade(), request("hook_callback"));
        turn_down(&stdin.downgrade(), request("elicitation"));

        let hook = refusal(&written.try_recv().unwrap());
        assert_eq!(hook["hookSpecificOutput"]["permissionDecision"], "deny");
        let other: Value = serde_json::from_str(&written.try_recv().unwrap()).unwrap();
        assert_eq!(other["response"]["subtype"], "error");
    }
}
