//! One `takeConciergeMessages` poll (ADR 0307): it applies the
//! acknowledgements, then answers with the unread notifications that name a
//! Task, and else waits in the mailbox. Offers keep no state: a row is offered
//! at every poll until it is acknowledged, opened or withheld. Every answer
//! says which Tasks Ensemblr asks the user about (ADR 0304).

use std::sync::Arc;
use std::time::Duration;

use ensemblr_bridge::ops::{Ack, ConciergeMessage, TAKE_MAX, TakeConciergeMessages, Taken};
use ensemblr_protocol::ConciergeNotification;

use super::deliver::sender;
use crate::control::{feed, notifications};
use crate::shared::Shared;
use crate::state::lock;
use crate::store::StoreError;

/// Answers the poll `args` from `shared`'s mailbox and unread notifications.
///
/// Returns what Concierge takes, or a store error, after which it
/// acknowledges again.
pub(super) async fn poll(
    shared: &Arc<Shared>,
    args: &TakeConciergeMessages,
) -> Result<Taken, StoreError> {
    for ack in &args.acks {
        acknowledge(shared, ack)?;
    }
    let offers = offers(shared)?;
    let mailbox = &shared.control.bridge.mailbox;
    let mut taken = if offers.is_empty() {
        mailbox
            .take(Duration::from_millis(u64::from(args.wait_ms())))
            .await
    } else {
        mailbox.heard();
        Taken {
            messages: offers,
            confirming_tasks: Vec::new(),
        }
    };
    taken.confirming_tasks = feed::confirming_tasks(shared);
    Ok(taken)
}

/// Gives `ack` to the mailbox of `shared`. One it no longer holds is about a
/// saved notification: delivered, the row clears; refused, it stays unread and
/// is never offered again. Returns a store error.
fn acknowledge(shared: &Arc<Shared>, ack: &Ack) -> Result<(), StoreError> {
    let serial = lock(&shared.control.notifications);
    if shared.control.bridge.mailbox.acknowledge(ack) {
        return Ok(());
    }
    if ack.delivered {
        notifications::clear_held(shared, &serial, &ack.id)
    } else {
        notifications::withhold_held(shared, &serial, &ack.id)
    }
}

/// The oldest [`TAKE_MAX`] unread notifications of `shared` that can be offered
/// to their Task, as messages only that Task may take; a store error.
fn offers(shared: &Shared) -> Result<Vec<ConciergeMessage>, StoreError> {
    Ok(notifications::offered(shared)?
        .into_iter()
        .filter_map(|notice| offer(shared, notice))
        .take(TAKE_MAX)
        .collect())
}

/// `notice` as a message for its Task, with the names `shared` records now.
/// Returns `None` when it names no Task or its Workspace is gone.
fn offer(shared: &Shared, notice: ConciergeNotification) -> Option<ConciergeMessage> {
    let sender = sender(shared, notice.workspace, notice.session)?;
    Some(ConciergeMessage {
        task: Some(notice.task?),
        id: notice.id,
        task_only: true,
        automatic: false,
        reason: notice.reason,
        message: notice.message,
        sender,
    })
}

#[cfg(test)]
mod tests;
