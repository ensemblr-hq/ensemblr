//! The task that reads a `pi --mode rpc` process's stdout: it hands answers
//! to whoever waits on them and dismisses dialogs Concierge can't show,
//! without waiting on anyone itself.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use concierge_harness::Lines;
use serde_json::Value;
use tokio::process::ChildStdout;
use tokio::sync::{mpsc, oneshot};

use crate::wire::{self, Incoming};

/// The session's own commands that wait for their answers, by id, shared
/// with the stdout reader; `None` once stdout has ended and nothing gets
/// answered any more.
pub(super) type Waiting = Option<HashMap<String, oneshot::Sender<Result<Value, String>>>>;

/// Reads stdout to the end: an answer to a command the session waits on
/// goes to it, another extension's dialog is dismissed on `stdin` at once,
/// a notice is dropped, and everything else goes to the session's
/// translator.
///
/// Dismissing here, not in the session, matters before the session
/// starts: an extension that asks something while Pi loads would
/// otherwise hold up the handshake, which waits for Pi's answers.
pub(super) async fn read_stdout(
    stdout: ChildStdout,
    incoming: mpsc::UnboundedSender<Incoming>,
    waiting: Arc<Mutex<Waiting>>,
    stdin: mpsc::WeakUnboundedSender<String>,
) {
    let mut lines = Lines::new(stdout);
    while let Some(line) = lines.next_line().await {
        let line = line.trim_end_matches(['\n', '\r']);
        if line.trim().is_empty() {
            continue;
        }
        let Some(message) = wire::parse(line) else {
            tracing::warn!("skipping a line from pi that isn't a record");
            continue;
        };
        let message = match message {
            Incoming::Response {
                id: Some(id),
                command,
                outcome,
            } => {
                let waiter = lock(&waiting)
                    .as_mut()
                    .and_then(|answers| answers.remove(&id));
                match waiter {
                    Some(waiter) => {
                        // The wait may have given up already.
                        drop(waiter.send(outcome));
                        continue;
                    }
                    None => Incoming::Response {
                        id: Some(id),
                        command,
                        outcome,
                    },
                }
            }
            Incoming::Dialog {
                id, method, title, ..
            } if !wire::is_concierges(&method, &title) => {
                tracing::debug!(method, title, "dismissing a Pi extension's dialog");
                if let Some(stdin) = stdin.upgrade() {
                    drop(stdin.send(wire::dismiss(&id).to_string()));
                }
                continue;
            }
            Incoming::Notice { method } => {
                tracing::trace!(method, "an extension's notice with no event");
                continue;
            }
            other => other,
        };
        if incoming.send(message).is_err() {
            // The session is gone, and its process with it.
            break;
        }
    }
    close(&waiting);
}

/// Marks stdout as ended. Dropping the senders wakes every waiting
/// command.
pub(super) fn close(waiting: &Mutex<Waiting>) {
    lock(waiting).take();
}

pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
