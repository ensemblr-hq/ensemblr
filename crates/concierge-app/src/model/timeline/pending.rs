//! The user's messages the history doesn't have yet, and the ones the daemon
//! holds for another Machine's turn: posting, refusing, resending and
//! withdrawing them (ADR 0052, 0077).

use std::mem;
use std::path::PathBuf;

use concierge_client::HeldMessage;

use super::{PendingMessage, Timeline};

impl Timeline {
    /// The user's messages the history doesn't have yet, oldest first.
    pub(crate) fn pending(&self) -> &[PendingMessage] {
        &self.pending
    }

    /// The pending message `id`, while it is pending.
    pub(crate) fn pending_message(&self, id: u64) -> Option<&PendingMessage> {
        self.pending.iter().find(|pending| pending.id == id)
    }

    /// Whether one of the user's messages is on its way to the daemon. One
    /// the daemon holds for another Machine's turn isn't: it answered, and
    /// the message left the pending ones (`Timeline::withdraw`).
    pub(crate) fn is_posting(&self) -> bool {
        self.pending.iter().any(PendingMessage::is_on_its_way)
    }

    /// The messages the daemon holds until another Machine's turn ends,
    /// oldest first, as it last said. A message that leaves this list
    /// without a copy in the history was dropped (ADR 0077).
    pub(crate) fn held(&self) -> &[HeldMessage] {
        &self.held
    }

    /// The Machine that runs a turn in the Task, while it isn't this one.
    pub(crate) fn elsewhere(&self) -> Option<&str> {
        self.elsewhere.as_ref().map(|(machine, _)| machine.as_str())
    }

    /// The email address of the Account whose message the other Machine is
    /// working on, when it is not this Machine's Account.
    pub(crate) fn elsewhere_by(&self) -> Option<&str> {
        self.elsewhere.as_ref()?.1.as_deref()
    }

    /// Whether Claude has a message of the user's to get to: one on its way,
    /// or one in the history it hasn't finished answering. From Send until
    /// the daemon says the Task works, this is what says so. Never while
    /// another Machine runs a turn: that turn has its own row, its message
    /// is answered there, and one sent here waits for it to end.
    pub(crate) fn awaits_claude(&self) -> bool {
        self.elsewhere.is_none() && (self.is_posting() || self.asked > self.answered)
    }

    /// Shows the user's message `text`, with `attachments`, at the end of
    /// the history, on its way since `at`. Returns its id.
    pub(crate) fn post(&mut self, text: &str, attachments: Vec<PathBuf>, at: u64) -> u64 {
        let id = self.next_pending;
        self.next_pending += 1;
        self.pending.push(PendingMessage {
            id,
            text: text.trim().to_owned(),
            attachments,
            posted: at,
            failed: None,
            unmapped: false,
        });
        self.order_pending();
        id
    }

    /// The daemon refused the pending message `id` for `reason`. It stays,
    /// saying why.
    pub(crate) fn refuse(&mut self, id: u64, reason: String) {
        if let Some(pending) = self.pending.iter_mut().find(|pending| pending.id == id) {
            pending.failed = Some(reason);
        }
        self.order_pending();
    }

    /// The daemon refused the pending message `id` because the Task has
    /// Folders this Machine hasn't mapped. It stays, saying why, and can go
    /// without them.
    pub(crate) fn refuse_unmapped(&mut self, id: u64, reason: String) {
        self.refuse(id, reason);
        if let Some(pending) = self.pending.iter_mut().find(|pending| pending.id == id) {
            pending.unmapped = true;
        }
    }

    /// Puts the refused message `id` on its way again and returns it; `None`
    /// when no refused message has that id. Its copy may be one written for
    /// an earlier try, whose answer the connection lost.
    pub(crate) fn resend(&mut self, id: u64) -> Option<&PendingMessage> {
        let pending = self
            .pending
            .iter_mut()
            .find(|pending| pending.id == id && !pending.is_on_its_way())?;
        pending.failed = None;
        pending.unmapped = false;
        self.order_pending();
        self.pending_message(id)
    }

    /// Puts the message on its way ahead of the refused ones, since its copy
    /// lands before them, and these in the order they were first sent.
    /// Every change to the pending messages but a withdrawal ends here, so
    /// this moves the revision on for them.
    fn order_pending(&mut self) {
        self.pending
            .sort_by_key(|pending| (!pending.is_on_its_way(), pending.id));
        self.revision += 1;
    }

    /// Takes the pending message `id` out of the history and returns it.
    pub(crate) fn withdraw(&mut self, id: u64) -> Option<PendingMessage> {
        let index = self.pending.iter().position(|pending| pending.id == id)?;
        self.revision += 1;
        Some(self.pending.remove(index))
    }

    /// Takes every message the daemon refused out of the history, oldest
    /// first.
    pub(crate) fn withdraw_refused(&mut self) -> Vec<PendingMessage> {
        let (refused, kept) = mem::take(&mut self.pending)
            .into_iter()
            .partition(|pending| !pending.is_on_its_way());
        self.pending = kept;
        self.revision += 1;
        refused
    }
}
