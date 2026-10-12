//! Sending the user's messages from [`TaskModel`]: each shows pending at
//! the end of the history the moment it goes, until the daemon's copy takes
//! its place. One the daemon refuses stays there to send again or take back
//! into the Composer, or goes back into the draft at once, as the caller
//! asks (ADR 0052).

use std::path::PathBuf;
use std::time::Instant;

use gpui::Context;

use super::{Refused, Sent, TaskModel};
use crate::model::attachments::MAX_ATTACHMENTS;
use crate::model::composer::can_send;
use crate::model::draft::DraftFor;
use crate::state::app::NOT_CONNECTED;
use crate::state::now_ms;

impl TaskModel {
    /// Sends the user's next message, with `attachments`, which the daemon
    /// copies into the Task's Scratch. The text may be empty when there are
    /// Attachments. Returns whether the message went out: not while another
    /// is on its way, nor with nothing in it, nor while another Task is using
    /// the computer. It shows at the end of the history at once, pending
    /// until the daemon's copy takes its place; `refused` says what becomes
    /// of it if the daemon refuses it.
    pub(crate) fn send(
        &mut self,
        text: String,
        attachments: Vec<PathBuf>,
        refused: Refused,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if !can_send(&text, attachments.len(), self.sending)
            || self.refuse_held_back(self.outside_session(cx), cx)
        {
            return false;
        }
        let id = self.timeline.post(&text, attachments.clone(), now_ms());
        if refused == Refused::StaysInHistory {
            cx.emit(Sent);
        }
        self.deliver(id, text, attachments, refused, cx);
        true
    }

    /// Sends the message the daemon refused, `id`, again. Returns whether it
    /// went out: not while another message is on its way, nor while another
    /// Task is using the computer.
    pub(crate) fn resend(&mut self, id: u64, cx: &mut Context<'_, Self>) -> bool {
        if self.sending || self.refuse_held_back(self.outside_session(cx), cx) {
            return false;
        }
        let Some(pending) = self.timeline.resend(id) else {
            return false;
        };
        let (text, attachments) = (pending.text.clone(), pending.attachments.clone());
        self.deliver(id, text, attachments, Refused::StaysInHistory, cx);
        cx.notify();
        true
    }

    /// Takes the message the daemon refused, `id`, out of the history and
    /// back into the Composer, through the Task's draft. Not when the
    /// Composer couldn't hold its Attachments as well as its own: it stays,
    /// and the Task says why.
    pub(crate) fn take_back(&mut self, id: u64, cx: &mut Context<'_, Self>) {
        let Some(refused) = self
            .timeline
            .pending_message(id)
            .filter(|pending| !pending.is_on_its_way())
        else {
            return;
        };
        let task = self.id;
        let held: Vec<PathBuf> = self
            .app
            .read(cx)
            .composer_draft(DraftFor::Task(task))
            .map(|draft| draft.files().to_vec())
            .unwrap_or_default();
        let joined = held.len()
            + refused
                .attachments
                .iter()
                .filter(|path| !held.contains(path))
                .count();
        if joined > MAX_ATTACHMENTS {
            self.error = Some(too_many_attachments(held.len()));
            cx.notify();
            return;
        }
        if let Some(refused) = self.timeline.withdraw(id) {
            self.app.update(cx, |app, cx| {
                app.add_back_to_draft(task, &refused.text, refused.attachments, cx);
            });
        }
        cx.notify();
    }

    /// Asks the daemon to take the pending message `id`, which says `text`
    /// and carries `attachments`. Its copy arriving in the history ends it;
    /// a refusal leaves it as `refused` says. When the Task view closed on
    /// the way, a refused message goes back into the Task's draft.
    fn deliver(
        &mut self,
        id: u64,
        text: String,
        attachments: Vec<PathBuf>,
        refused: Refused,
        cx: &mut Context<'_, Self>,
    ) {
        self.sending = true;
        self.turn_started = Some(Instant::now());
        self.error = None;
        let (task, app) = (self.id, self.app.clone());
        let returned = (text.clone(), attachments.clone());
        let Some(client) = self.app.read(cx).client().cloned() else {
            self.delivered(id, Err(NOT_CONNECTED.to_owned()), refused, returned, cx);
            return;
        };
        let finished = self
            .app
            .read(cx)
            .io()
            .run(async move { client.send_message(task, text, attachments).await });
        cx.spawn(async move |this, cx| {
            let outcome = match finished.await {
                Some(Ok(())) => Ok(()),
                Some(Err(error)) => Err(error.to_string()),
                // The runtime is shutting down with the app.
                None => return,
            };
            let refusal = outcome.is_err();
            let gone = this
                .update(cx, |this, cx| {
                    this.delivered(id, outcome, refused, returned.clone(), cx);
                })
                .is_err();
            if gone && refusal {
                let (text, files) = returned;
                app.update(cx, |app, cx| app.add_back_to_draft(task, &text, files, cx));
            }
        })
        .detach();
        cx.notify();
    }

    /// Takes in the daemon's answer to the pending message `id`, which went
    /// out as `sent`.
    fn delivered(
        &mut self,
        id: u64,
        outcome: Result<(), String>,
        refused: Refused,
        sent: (String, Vec<PathBuf>),
        cx: &mut Context<'_, Self>,
    ) {
        self.sending = false;
        match (outcome, refused) {
            (Ok(()), Refused::StaysInHistory) => {}
            (Ok(()), Refused::BackToDraft) => cx.emit(Sent),
            (Err(reason), Refused::StaysInHistory) => {
                self.turn_started = None;
                self.timeline.refuse(id, reason);
            }
            (Err(reason), Refused::BackToDraft) => {
                self.turn_started = None;
                self.error = Some(reason);
                self.timeline.withdraw(id);
                // Back into the draft, in case its box closed.
                let (text, files) = sent;
                let task = self.id;
                self.app
                    .update(cx, |app, _| app.give_back_draft(task, text, files));
            }
        }
        cx.notify();
    }
}

/// Why Edit left a refused message in the history: the Composer, holding
/// `held` Attachments, couldn't take all of its own as well.
fn too_many_attachments(held: usize) -> String {
    format!(
        "The message box holds {held} Attachments, and a message takes at most \
         {MAX_ATTACHMENTS}. Take some off, then choose Edit again."
    )
}
