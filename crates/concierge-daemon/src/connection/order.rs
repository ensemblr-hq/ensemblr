//! The order one connection's requests reach a Task in, while a message's
//! Attachments are copied off the read loop (ADR 0026).
//!
//! A request for a Task waits until the one before it for that Task has
//! reached it. Stopping or archiving the Task doesn't wait: it stops every
//! message still on the way, so a copy never holds up the user's Stop.

use std::collections::HashMap;
use std::future::{Future, pending};

use concierge_core::TaskId;
use concierge_protocol::{Failure, FailureKind};
use tokio::sync::oneshot::error::TryRecvError;
use tokio::sync::{oneshot, watch};

/// For each Task, what this connection's requests still have on the way
/// to it.
#[derive(Default)]
pub(super) struct Line {
    turns: HashMap<TaskId, Turn>,
}

/// What one Task's requests still have on the way to it.
struct Turn {
    /// Closes once the latest of them reaches the Task.
    queued: oneshot::Receiver<()>,
    /// Stops the messages among them.
    stop: watch::Sender<bool>,
}

/// One request's place in line for its Task.
pub(super) struct Place {
    /// Closes once the request before it has reached the Task.
    earlier: Option<oneshot::Receiver<()>>,
    /// For a message: says when it is stopped before it reaches the Task.
    stopped: Option<watch::Receiver<bool>>,
    /// Dropped once this request has reached the Task, or never will.
    done: oneshot::Sender<()>,
}

impl Line {
    /// Stops every message for `task` still on the way to it. The requests
    /// that come later aren't stopped.
    pub(super) fn stop(&mut self, task: TaskId) {
        if let Some(turn) = self.turns.get_mut(&task) {
            turn.stop.send_replace(true);
            turn.stop = watch::channel(false).0;
        }
    }

    /// The next request for `task` takes its place in line. `None` when
    /// nothing for `task` is on the way and the request copies nothing, so
    /// it can be queued with the Task at once. `message` says whether it
    /// is a message, which a stop stops; `copies` whether it is one with
    /// Attachments to copy first.
    pub(super) fn join(&mut self, task: TaskId, message: bool, copies: bool) -> Option<Place> {
        let earlier = self
            .turns
            .remove(&task)
            .and_then(|mut turn| still_waiting(&mut turn.queued).then_some(turn));
        if earlier.is_none() && !copies {
            return None;
        }
        let (stop, earlier) = match earlier {
            Some(Turn { queued, stop }) => (stop, Some(queued)),
            None => (watch::channel(false).0, None),
        };
        let stopped = message.then(|| stop.subscribe());
        let (done, queued) = oneshot::channel();
        self.turns.insert(task, Turn { queued, stop });
        Some(Place {
            earlier,
            stopped,
            done,
        })
    }
}

impl Place {
    /// Waits for the request before this one to reach the Task, then runs
    /// `queue`, which queues this one with it. A message stopped before
    /// that never runs `queue`, or `queue` is dropped where it waits, so
    /// its copy is dropped too. Either way the requests after this one
    /// wait until it returns, so they keep their order.
    pub(super) async fn run<T>(
        self,
        queue: impl Future<Output = Result<T, Failure>>,
    ) -> Result<T, Failure> {
        let Self {
            earlier,
            stopped,
            done,
        } = self;
        if let Some(earlier) = earlier {
            // Closed, never sent: the earlier request reached the Task.
            let _queued = earlier.await;
        }
        let outcome = match stopped {
            None => queue.await,
            Some(mut stopped) => {
                tokio::select! {
                    biased;
                    () = stopping(&mut stopped) => Err(stopped_before_sent()),
                    outcome = queue => outcome,
                }
            }
        };
        drop(done);
        outcome
    }
}

/// Whether the request that owns `turn` is still on its way to its Task.
fn still_waiting(turn: &mut oneshot::Receiver<()>) -> bool {
    matches!(turn.try_recv(), Err(TryRecvError::Empty))
}

/// Resolves once `stopped` says the message is stopped, and never when
/// nothing can stop it any more.
async fn stopping(stopped: &mut watch::Receiver<bool>) {
    if stopped.wait_for(|stopped| *stopped).await.is_err() {
        pending::<()>().await;
    }
}

/// What a message stopped before it reached its Task fails with.
fn stopped_before_sent() -> Failure {
    Failure::new(
        FailureKind::InvalidRequest,
        "The message wasn't sent: the Task was stopped or archived while its attachments were \
         being copied.",
    )
}

#[cfg(test)]
mod tests {
    use std::future::pending;

    use concierge_core::TaskId;
    use tokio::sync::oneshot;
    use uuid::Uuid;

    use super::Line;

    #[tokio::test]
    async fn a_stopped_message_never_queues_and_lets_the_next_request_go() {
        let mut line = Line::default();
        let task = TaskId::from_uuid(Uuid::from_u128(7));
        let copying = line.join(task, true, true).unwrap();
        let after = line.join(task, false, false).unwrap();
        let (copy_started, started) = oneshot::channel();

        let message = tokio::spawn(copying.run(async move {
            let _started = copy_started.send(());
            pending::<Result<(), concierge_protocol::Failure>>().await
        }));
        started.await.unwrap();
        line.stop(task);

        let stopped = message.await.unwrap();
        assert!(stopped.unwrap_err().message.contains("wasn't sent"));
        after
            .run(async { Ok::<_, concierge_protocol::Failure>(()) })
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn a_stop_leaves_requests_that_arent_messages_and_later_messages_alone() {
        let mut line = Line::default();
        let task = TaskId::from_uuid(Uuid::from_u128(7));
        let copying = line.join(task, true, true).unwrap();
        let model = line.join(task, false, false).unwrap();
        line.stop(task);
        let later = line.join(task, true, false).unwrap();

        let stopped = copying
            .run(async { Ok::<_, concierge_protocol::Failure>(1) })
            .await;
        let kept = model
            .run(async { Ok::<_, concierge_protocol::Failure>(2) })
            .await;
        let sent = later
            .run(async { Ok::<_, concierge_protocol::Failure>(3) })
            .await;

        assert!(stopped.is_err());
        assert_eq!(kept.unwrap(), 2);
        assert_eq!(sent.unwrap(), 3);
    }

    #[test]
    fn a_request_with_nothing_ahead_and_nothing_to_copy_goes_straight_to_the_task() {
        let mut line = Line::default();

        assert!(
            line.join(TaskId::from_uuid(Uuid::from_u128(7)), true, false)
                .is_none()
        );
    }
}
