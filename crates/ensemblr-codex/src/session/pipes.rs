//! The task that reads a `codex app-server` process's stdout: it hands
//! answers to whoever waits on them without waiting on anyone itself.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ensemblr_harness::{Lines, Outbox, Output};
use serde_json::{Value, json};
use tokio::process::ChildStdout;
use tokio::sync::{mpsc, oneshot};

use crate::wire::{self, Incoming, RpcError};

use super::CodexSession;

/// The session's own requests that wait for their answers, by id, shared
/// with the stdout reader; `None` once stdout has ended and nothing gets
/// answered any more.
pub(super) type Waiting = Option<HashMap<u64, Waiter>>;

/// The request's reply channel and, for a goal lookup, its thread.
#[derive(Debug)]
pub(super) struct Waiter {
    pub answer: oneshot::Sender<Result<Value, RpcError>>,
    pub goal_thread: Option<String>,
}

/// Mirrors a successful goal lookup into stdout order with server notifications.
fn goal_reply(thread: &str, result: &Value) -> Option<Incoming> {
    let (method, params) = match result.get("goal") {
        Some(goal) if !goal.is_null() => (
            "thread/goal/updated",
            json!({"threadId": thread, "goal": goal}),
        ),
        _ if result.is_object() => ("thread/goal/cleared", json!({"threadId": thread})),
        _ => return None,
    };
    Some(Incoming::Notification {
        method: method.to_owned(),
        params,
    })
}

/// Reads stdout to the end: an answer to a request the session waits on
/// goes to it, everything else to the session's translator.
pub(super) async fn read_stdout(
    stdout: ChildStdout,
    incoming: mpsc::UnboundedSender<Incoming>,
    waiting: Arc<Mutex<Waiting>>,
) {
    let mut lines = Lines::new(stdout);
    while let Some(line) = lines.next_line().await {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some(message) = wire::parse(line) else {
            tracing::warn!("skipping a line from codex that isn't JSON-RPC");
            continue;
        };
        let message = match message {
            Incoming::Response { id, outcome } => {
                let waiter = id
                    .as_u64()
                    .and_then(|id| lock(&waiting).as_mut()?.remove(&id));
                match waiter {
                    Some(waiter) => {
                        if let (Some(thread), Ok(result)) = (&waiter.goal_thread, &outcome)
                            && let Some(event) = goal_reply(thread, result)
                            && incoming.send(event).is_err()
                        {
                            break;
                        }
                        drop(waiter.answer.send(outcome));
                        continue;
                    }
                    None => Incoming::Response { id, outcome },
                }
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
/// request.
pub(super) fn close(waiting: &Mutex<Waiting>) {
    lock(waiting).take();
}

pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl CodexSession {
    /// Returns the translated outputs from an inbound frame after handling terminal activity.
    pub(super) fn received(&mut self, incoming: Incoming) -> Vec<Output> {
        if self.observe_activity(&incoming) {
            Vec::new()
        } else {
            self.translator.incoming(incoming)
        }
    }

    /// Delivers the translated outputs and logs an error if Codex cannot receive a reply.
    pub(super) fn publish_outputs(&mut self, outputs: Vec<Output>) {
        if let Err(error) = self.deliver(outputs) {
            tracing::debug!(%error, "couldn't answer codex");
        }
    }

    /// Handles the frames already queued when grace expires, then returns any fallback outcome.
    /// The snapshot bounds the work even while more notifications arrive.
    pub(super) fn finish_received_before_grace(&mut self) -> Vec<Output> {
        for _ in 0..self.incoming.len() {
            let Ok(incoming) = self.incoming.try_recv() else {
                break;
            };
            let outputs = self.received(incoming);
            self.publish_outputs(outputs);
            if self.translator.final_error_deadline().is_none() {
                return Vec::new();
            }
        }
        if self.incoming.is_closed() && self.incoming.is_empty() {
            self.translator.ended()
        } else {
            self.translator.finish_final_error()
        }
    }
}
