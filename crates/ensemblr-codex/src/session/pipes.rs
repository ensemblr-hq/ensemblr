//! The task that reads a `codex app-server` process's stdout: it hands
//! answers to whoever waits on them without waiting on anyone itself.
//! The session polls translated events and stream deadlines here too.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ensemblr_harness::{Event, Lines, Outbox, Output};
use serde_json::{Value, json};
use tokio::process::ChildStdout;
use tokio::sync::{mpsc, oneshot};
use tokio::time;

use crate::config::{REVIEWER_REFUSAL, USER_REVIEWER};
use crate::wire::{self, Incoming, RpcError};

use super::{CodexSession, activity};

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
    /// Returns the next event, retiring Codex if turn confirmation expires.
    /// Returns `None` once the event stream ends.
    /// At the deadline only the already queued frames can save an unconfirmed turn.
    pub(super) async fn poll_event(&mut self) -> Option<Event> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Some(event);
            }
            if self.retired {
                return None;
            }
            if self.expiring {
                let outputs = self.expire_turn_start().await;
                self.publish_outputs(outputs);
                continue;
            }
            let start_deadline = self.translator.turn_start_deadline();
            let expired_start = || start_deadline.filter(|at| *at <= time::Instant::now());
            if let Some(deadline) = expired_start() {
                self.settle_turn_start(deadline, None).await;
                continue;
            }
            let deadline = self.translator.final_error_deadline();
            let outputs = if deadline.is_some_and(|deadline| deadline <= time::Instant::now()) {
                self.finish_received_before_grace().await
            } else {
                tokio::select! {
                    () = activity::wait_until(start_deadline) => continue,
                    event = activity::gate_event(&mut self.gate) => {
                        if let Some(deadline) = expired_start() {
                            self.settle_turn_start(deadline, None).await;
                            if !self.retired {
                                self.ready.push_back(event);
                            }
                            continue;
                        }
                        return Some(event);
                    }
                    received = self.incoming.recv() => {
                        if let Some(deadline) = expired_start() {
                            self.settle_turn_start(deadline, received).await;
                            continue;
                        }
                        if let Some(incoming) = received {
                            self.received(incoming).await
                        } else {
                            let outputs = self.translator.ended();
                            if outputs.is_empty() {
                                return None;
                            }
                            outputs
                        }
                    }
                    () = activity::wait_until(deadline) => continue,
                    () = activity::wait_until(self.activity.deadline()) => {
                        self.refresh_due();
                        continue;
                    }
                }
            };
            self.publish_outputs(outputs);
        }
    }

    /// Translates `first` if polling already removed a frame, then checks only
    /// the queued frames for confirmation of the turn with `deadline`.
    /// Retires the process if that turn still awaits confirmation.
    async fn settle_turn_start(&mut self, deadline: time::Instant, first: Option<Incoming>) {
        let queued = self.incoming.len();
        let mut first = first;
        for _ in 0..queued + usize::from(first.is_some()) {
            let Some(frame) = first.take().or_else(|| self.incoming.try_recv().ok()) else {
                break;
            };
            let outputs = self.received(frame).await;
            self.publish_outputs(outputs);
            if self.retired || self.translator.turn_start_deadline() != Some(deadline) {
                return;
            }
        }
        let outputs = self.expire_turn_start().await;
        self.publish_outputs(outputs);
    }

    /// Translates an `incoming` frame and returns its outputs. A reviewer
    /// that cannot send approvals to the caller retires the process and
    /// publishes the failure directly.
    async fn received(&mut self, incoming: Incoming) -> Vec<Output> {
        if let Incoming::Notification { method, params } = &incoming
            && method == "thread/settings/updated"
            && self.translator.is_main(params)
            && params
                .pointer("/threadSettings/approvalsReviewer")
                .and_then(Value::as_str)
                != Some(USER_REVIEWER)
        {
            self.retired = true;
            close(&self.waiting);
            self.incoming.close();
            self.stdout_reader.abort();
            let outputs = self.translator.reviewer_revoked(REVIEWER_REFUSAL);
            self.publish_outputs(outputs);
            if let Err(error) = self.process.terminate().await {
                tracing::warn!(%error, "couldn't stop Codex after the reviewer changed");
            }
            return Vec::new();
        }
        if self.observe_activity(&incoming) {
            Vec::new()
        } else {
            self.translator.incoming(incoming)
        }
    }

    /// Delivers the translated `outputs` and logs an error if Codex cannot receive a reply.
    fn publish_outputs(&mut self, outputs: Vec<Output>) {
        if let Err(error) = self.deliver(outputs) {
            tracing::debug!(%error, "couldn't answer codex");
        }
    }

    /// Closes the old stream and stops its process group before returning the
    /// failed start's events. Marks the expiry before closing the stream so
    /// a cancelled poll resumes teardown without reading late frames.
    async fn expire_turn_start(&mut self) -> Vec<Output> {
        self.expiring = true;
        close(&self.waiting);
        self.incoming.close();
        self.stdout_reader.abort();
        if let Err(error) = self.process.terminate().await {
            tracing::warn!(%error, "couldn't stop Codex after a turn start timed out");
        }
        self.retired = true;
        self.translator.turn_start_timed_out()
    }

    /// Processes the frames queued when grace expires, then returns any fallback outcome.
    /// Without a completion, closes the stream to late frames and new requests.
    async fn finish_received_before_grace(&mut self) -> Vec<Output> {
        for _ in 0..self.incoming.len() {
            let Ok(incoming) = self.incoming.try_recv() else {
                break;
            };
            let outputs = self.received(incoming).await;
            self.publish_outputs(outputs);
            if self.retired || self.translator.final_error_deadline().is_none() {
                return Vec::new();
            }
        }
        self.retired = true;
        close(&self.waiting);
        self.incoming.close();
        self.stdout_reader.abort();
        self.translator.ended()
    }
}
