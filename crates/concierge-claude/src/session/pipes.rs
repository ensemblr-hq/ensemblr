//! The tasks that own a `claude` process's pipes.
//!
//! Only the writer touches stdin, so a line is never half written and the
//! stdout reader never waits on stdin to keep reading.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use concierge_harness::{Event, Lines, PermissionRequestId};
use serde_json::Value;
use tokio::process::ChildStdout;
use tokio::sync::{mpsc, oneshot};

use crate::control::{ControlRequest, ControlResponse};
use crate::incoming::{self, Incoming};
use crate::outgoing::{self, AskedPermission};

/// What the session waits on, shared with the stdout reader.
#[derive(Debug, Default)]
pub(super) struct Pending {
    /// The session's own control requests, by id, until answered.
    pub(super) controls: HashMap<String, oneshot::Sender<Result<Value, String>>>,
    /// Permission requests until the user answers or Claude Code withdraws
    /// them.
    pub(super) permissions: HashMap<PermissionRequestId, AskedPermission>,
    /// Whether stdout has ended, after which nothing gets answered.
    pub(super) closed: bool,
}

/// Reads stdout to the end: answers to the session's control requests go
/// to whoever waits on them, unsupported control requests get turned down,
/// and everything else becomes an event.
pub(super) async fn read_stdout(
    stdout: ChildStdout,
    events: mpsc::UnboundedSender<Event>,
    pending: Arc<Mutex<Pending>>,
    stdin: mpsc::WeakUnboundedSender<String>,
) {
    let mut lines = Lines::new(stdout);
    while let Some(line) = lines.next_line().await {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let event = match incoming::parse_line(line) {
            Ok(Incoming::Event(event)) => {
                track_permissions(&pending, &event);
                *event
            }
            Ok(Incoming::ControlResponse(response)) => {
                deliver(&pending, response);
                continue;
            }
            Ok(Incoming::ControlRequest(request)) => turn_down(&stdin, request),
            Err(error) => {
                tracing::warn!(%error, "skipping a line from claude");
                continue;
            }
        };
        if events.send(event).is_err() {
            // The session is gone, and its process with it.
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
        // Answered like a permission request. An answer carries its own
        // input; an allow without one runs the tool as Claude asked.
        Event::Question(request) => {
            let asked = AskedPermission {
                input: Value::Object(request.input.clone()),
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
/// Claude Code doesn't wait on it, and hands it on raw as an event.
fn turn_down(stdin: &mpsc::WeakUnboundedSender<String>, request: ControlRequest) -> Event {
    tracing::warn!(subtype = %request.subtype, "claude sent a control request Concierge doesn't support");
    let message = format!("Concierge doesn't support {}", request.subtype);
    let answer = outgoing::error_answer(&request.request_id, &message);
    let queued = stdin
        .upgrade()
        .is_some_and(|stdin| stdin.send(answer).is_ok());
    if !queued {
        tracing::debug!("stdin is closed; can't turn the control request down");
    }
    Event::Unknown(request.raw)
}

/// Locks `mutex`, taking its data back from a holder that panicked.
pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
