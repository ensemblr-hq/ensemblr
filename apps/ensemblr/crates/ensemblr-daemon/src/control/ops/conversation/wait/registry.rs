//! The callers registered as waiting for a turn (ADR 0306): a prompt's sender
//! with `wait: true`, and a Concierge Task in `wait_for_agents`. A turn that
//! ends while one is registered is answered there, so it isn't also sent to
//! the Task as a message.

use std::sync::Arc;

use ensemblr_control::fit::{self, MAX_AGENT_PAYLOAD_CHARS};
use ensemblr_control::{Origin, OriginKind};
use ensemblr_core::SessionId;
use ensemblr_core::message::PromptId;
use ensemblr_protocol::SessionState;
use serde_json::{Map, Value, json};
use tokio::time::Instant;

use super::super::scope::tool;
use super::super::{Inner, PromptDelivery, PromptWaitState, Signal, exact_turn};
use super::{Outcome, Reading, cap, settle};
use crate::shared::Shared;
use crate::state::lock;

/// Registers a Concierge Task's `origin` as waiting for the turn each of
/// `targets` runs, in `shared`, so that turn's end isn't also sent to it as a
/// message. Nobody else is sent one, so no other caller registers.
///
/// # Returns
/// The registrations, which go when dropped.
pub(super) fn watch<'a>(
    shared: &'a Shared,
    origin: &Origin,
    targets: &[SessionId],
) -> Vec<PromptWait<'a>> {
    if !matches!(origin.kind, OriginKind::Concierge { .. }) {
        return Vec::new();
    }
    targets
        .iter()
        .map(|target| registered(shared, *target, origin, PromptDelivery::Open))
        .collect()
}

/// The turn of `target` that `waiting` waited for and `inner` saw end: its
/// number and its exclusive end cursor.
pub(super) fn waited_turn(
    inner: &Inner,
    waiting: &[PromptWait<'_>],
    target: SessionId,
) -> Option<(u32, u64)> {
    waiting
        .iter()
        .filter(|waiter| waiter.target == target)
        .find_map(
            |waiter| match inner.prompts.get(&(target, waiter.prompt))?.delivery {
                PromptDelivery::Bound {
                    turn,
                    before: Some(before),
                    ..
                } => Some((turn, before)),
                _ => None,
            },
        )
}

/// Ends a wait of `shared`'s on `targets`: under one lock, says what it reads
/// of each and drops `waiting`'s registrations, so a turn that ends after this
/// is told to the Task as any other.
///
/// # Returns
/// Each target with what the wait reads of it, in order.
pub(super) fn answered(
    shared: &Shared,
    targets: &[SessionId],
    waiting: &[PromptWait<'_>],
) -> Vec<(SessionId, Reading)> {
    let mut inner = lock(&shared.control.conversations.inner);
    let read = targets
        .iter()
        .map(|&target| {
            let reading = match waited_turn(&inner, waiting, target) {
                Some((turn, before)) => Reading::Turn { turn, before },
                None if !inner.open(target) || inner.blocked(target) => Reading::Latest,
                None => Reading::Pending,
            };
            (target, reading)
        })
        .collect();
    for waiter in waiting {
        inner.prompts.remove(&(waiter.target, waiter.prompt));
    }
    drop(inner);
    read
}

/// A caller's registration, removed on every exit without touching the accepted prompt or claim.
pub(in crate::control::ops::conversation) struct PromptWait<'a> {
    shared: &'a Shared,
    target: SessionId,
    prompt: PromptId,
    since: Instant,
}

impl PromptWait<'_> {
    /// Returns the stable prompt identity to send to the actor.
    pub(in crate::control::ops::conversation) const fn prompt_id(&self) -> PromptId {
        self.prompt
    }
}

impl Drop for PromptWait<'_> {
    /// Removes only this caller's registration on completion or cancellation.
    fn drop(&mut self) {
        lock(&self.shared.control.conversations.inner)
            .prompts
            .remove(&(self.target, self.prompt));
    }
}

/// Registers `origin`'s waiting Task before sending a fresh prompt to `target` in `shared`.
/// Returns a cancellation-safe guard carrying the stable prompt id; dropping it preserves delivery.
pub(in crate::control::ops::conversation) fn register<'a>(
    shared: &'a Shared,
    target: SessionId,
    origin: &Origin,
) -> PromptWait<'a> {
    registered(shared, target, origin, PromptDelivery::Pending)
}

/// Registers `origin`'s wait on `target` in `shared` as `delivery`.
/// Returns its guard.
fn registered<'a>(
    shared: &'a Shared,
    target: SessionId,
    origin: &Origin,
    delivery: PromptDelivery,
) -> PromptWait<'a> {
    let prompt = PromptId::from_uuid(uuid::Uuid::now_v7());
    let task = match &origin.kind {
        OriginKind::Concierge { task, .. } => Some(task.clone()),
        _ => None,
    };
    lock(&shared.control.conversations.inner)
        .prompts
        .insert((target, prompt), PromptWaitState { task, delivery });
    PromptWait {
        shared,
        target,
        prompt,
        since: Instant::now(),
    }
}

/// Whether a registered prompt has ended, disappeared, or signalled after its acceptance.
fn prompt_done(inner: &Inner, key: (SessionId, PromptId)) -> bool {
    match inner.prompts.get(&key).map(|waiter| waiter.delivery) {
        Some(
            PromptDelivery::Bound {
                before: Some(_), ..
            }
            | PromptDelivery::Removed
            | PromptDelivery::Failed,
        ) => true,
        Some(PromptDelivery::Bound {
            counter, signals, ..
        }) => inner.signals.get(&key.0).is_some_and(|signal| {
            signal.blocks() && signal.counter == counter && signal.ordinal > signals
        }),
        _ => false,
    }
}

/// Waits for `waiting`'s accepted prompt in `shared` under `origin`'s single queue-and-turn cap.
/// Returns its exact report, explicit removal or failure, timeout, or user interruption.
pub(in crate::control::ops::conversation) async fn prompt_report(
    shared: &Arc<Shared>,
    origin: &Origin,
    waiting: &PromptWait<'_>,
) -> Map<String, Value> {
    let key = (waiting.target, waiting.prompt);
    let limit = cap(shared, None).saturating_sub(waiting.since.elapsed());
    let outcome = settle(
        shared,
        origin.session(),
        |inner| prompt_done(inner, key),
        limit,
    )
    .await;
    let (delivery, signal) = prompt_snapshot(shared, key, outcome);
    let awaits = shared.live.hub.session(waiting.target).is_some_and(|feed| {
        matches!(
            feed.summary().state,
            SessionState::AwaitingApproval | SessionState::AwaitingAnswer
        )
    });
    let (result, note) = prompt_result(origin, waiting.target, delivery, outcome, awaits);
    let mut answer = Map::new();
    answer.insert("result".into(), json!(result));
    if let Some(note) = note {
        answer.insert("note".into(), note);
    }
    if result == "completed"
        && let Some(PromptDelivery::Bound { turn, before, .. }) = delivery
    {
        put_report(shared, waiting.target, turn, before, &mut answer).await;
    }
    if let Some(signal) = signal {
        answer.insert(
            "signal".into(),
            json!({"reason": signal.reason, "message": signal.message}),
        );
    }
    answer
}

/// Takes `key`'s registration out of `shared`, consuming only its own signal after a settled
/// `outcome`. The delivery and the registration go under one lock, so a turn that ends after
/// this is told to the Task as any other.
/// Returns the captured delivery and any newly reported signal.
fn prompt_snapshot(
    shared: &Shared,
    key: (SessionId, PromptId),
    outcome: Outcome,
) -> (Option<PromptDelivery>, Option<Signal>) {
    let mut inner = lock(&shared.control.conversations.inner);
    let delivery = inner.prompts.remove(&key).map(|waiter| waiter.delivery);
    let signal = match delivery {
        Some(PromptDelivery::Bound {
            counter, signals, ..
        }) if outcome == Outcome::Settled
            && inner
                .signals
                .get(&key.0)
                .is_some_and(|signal| signal.counter == counter && signal.ordinal > signals) =>
        {
            inner.signals.remove(&key.0)
        }
        _ => None,
    };
    (delivery, signal)
}

/// Words `target`'s captured `delivery` and wait `outcome` for `origin`; `awaits` says the
/// target waits for the user now.
/// Returns the existing result word and an optional explanatory JSON note.
fn prompt_result(
    origin: &Origin,
    target: SessionId,
    delivery: Option<PromptDelivery>,
    outcome: Outcome,
    awaits: bool,
) -> (&'static str, Option<Value>) {
    match delivery {
        Some(PromptDelivery::Removed) => (
            "interrupted",
            Some(json!(
                "Your message was removed from the queue before it was sent."
            )),
        ),
        Some(PromptDelivery::Failed) => (
            "interrupted",
            Some(json!(
                "Your queued message could not be delivered to the Harness."
            )),
        ),
        Some(PromptDelivery::Bound { before, .. })
            if before.is_some() || outcome == Outcome::Settled =>
        {
            ("completed", None)
        }
        _ => {
            let (result, why) = if outcome == Outcome::Interrupted {
                ("interrupted", "The user wrote to you: answer them first.")
            } else if awaits {
                ("timeout", "It waits for the user, who answers in Ensemblr.")
            } else {
                ("timeout", "It is still working.")
            };
            (
                result,
                Some(json!(format!(
                    "{why} Collect its report later with {} and `targets` [\"{target}\"].",
                    tool(origin, "wait_for_agents")
                ))),
            )
        }
    }
}

/// Reads `target`'s exact `turn` before `before` into `answer`, preserving read errors and truncation.
async fn put_report(
    shared: &Arc<Shared>,
    target: SessionId,
    turn: u32,
    before: Option<u64>,
    answer: &mut Map<String, Value>,
) {
    match exact_turn(shared, target, Some(turn), before).await {
        Ok(message) => {
            let fitted = fit::head(&message, MAX_AGENT_PAYLOAD_CHARS);
            answer.insert("report".into(), json!(fitted.text));
            if fitted.omitted > 0 {
                answer.insert("reportTruncated".into(), json!(true));
            }
        }
        Err(unread) => {
            answer.insert("reportError".into(), json!(unread.error));
        }
    }
}
