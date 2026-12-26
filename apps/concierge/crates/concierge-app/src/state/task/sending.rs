//! Sending the user's messages from [`TaskModel`]: each shows pending at
//! the end of the history the moment it goes, until the daemon's copy takes
//! its place. One the daemon refuses stays there to send again or take back
//! into the Composer, or goes back into the draft at once, as the caller
//! asks (ADR 0052).

use std::path::PathBuf;
use std::time::Instant;

use concierge_client::{ClientError, FailureKind, SendOutcome};
use gpui::Context;

use super::{Refused, Sent, TaskModel};
use crate::model::attachments::MAX_ATTACHMENTS;
use crate::model::composer::can_send;
use crate::model::draft::DraftFor;
use crate::state::app::NOT_CONNECTED;
use crate::state::now_ms;
use crate::words::tr_with;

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
        self.send_with(text, attachments, refused, false, cx)
    }

    /// [`TaskModel::send`], going although the Task has Folders this Machine
    /// hasn't mapped when `without_unmapped`: Claude doesn't reach them
    /// (ADR 0076).
    pub(crate) fn send_with(
        &mut self,
        text: String,
        attachments: Vec<PathBuf>,
        refused: Refused,
        without_unmapped: bool,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let went = self.post(text, attachments, (refused, without_unmapped), cx);
        if went && refused == Refused::StaysInHistory {
            cx.emit(Sent);
        }
        went
    }

    /// Sends `text`, which no box held (a notice's Continue): it shows at
    /// the end of the history as [`TaskModel::send`]'s does, and no box
    /// clears, so a draft typed meanwhile stays (ADR 0043, 0052).
    pub(crate) fn send_unboxed(&mut self, text: String, cx: &mut Context<'_, Self>) -> bool {
        self.post(text, Vec::new(), (Refused::StaysInHistory, false), cx)
    }

    /// Shows the message pending and asks the daemon for it, unless it
    /// can't go now. Returns whether it went.
    fn post(
        &mut self,
        text: String,
        attachments: Vec<PathBuf>,
        how: (Refused, bool),
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if self.app.read(cx).update_restart_pending(cx)
            || !can_send(&text, attachments.len(), self.sending)
            || self.is_changing_setup()
            || !self.can_write()
            || self.refuse_held_back(self.outside_session(cx), cx)
        {
            return false;
        }
        self.stop_typing(cx);
        let id = self.timeline.post(&text, attachments.clone(), now_ms());
        self.deliver(id, text, attachments, how, cx);
        true
    }

    /// Sends the message the daemon refused, `id`, again. Returns whether it
    /// went out: not while another message is on its way, nor while another
    /// Task is using the computer.
    pub(crate) fn resend(&mut self, id: u64, cx: &mut Context<'_, Self>) -> bool {
        self.resend_with(id, false, cx)
    }

    /// Sends the message the daemon refused for the Folders this Machine
    /// hasn't mapped, `id`, again, without them.
    pub(crate) fn resend_without_unmapped(&mut self, id: u64, cx: &mut Context<'_, Self>) -> bool {
        self.resend_with(id, true, cx)
    }

    /// Sends the oldest message refused for unmapped Folders again, without
    /// them. Returns whether there was one to send.
    pub(crate) fn resend_refused_without_unmapped(&mut self, cx: &mut Context<'_, Self>) -> bool {
        let refused = self
            .timeline
            .pending()
            .iter()
            .find(|pending| pending.unmapped)
            .map(|pending| pending.id);
        refused.is_some_and(|id| self.resend_without_unmapped(id, cx))
    }

    /// Resends the refused echo `id`, optionally without unmapped folders.
    fn resend_with(&mut self, id: u64, without_unmapped: bool, cx: &mut Context<'_, Self>) -> bool {
        if self.app.read(cx).update_restart_pending(cx)
            || self.sending
            || self.is_changing_setup()
            || !self.can_write()
            || self.refuse_held_back(self.outside_session(cx), cx)
        {
            return false;
        }
        let Some(pending) = self.timeline.resend(id) else {
            return false;
        };
        let (text, attachments) = (pending.text.clone(), pending.attachments.clone());
        self.deliver(
            id,
            text,
            attachments,
            (Refused::StaysInHistory, without_unmapped),
            cx,
        );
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
        (refused, without_unmapped): (Refused, bool),
        cx: &mut Context<'_, Self>,
    ) {
        self.sending = true;
        self.turn_started = Some(Instant::now());
        self.error = None;
        let (task, app) = (self.id, self.app.clone());
        let returned = (text.clone(), attachments.clone());
        let Some(client) = self.app.read(cx).client().cloned() else {
            let outcome = Err(Rejection::plain(NOT_CONNECTED.get()));
            self.delivered(id, outcome, refused, returned, cx);
            return;
        };
        let finished = self.app.read(cx).io().run(async move {
            client
                .send_message_past_unmapped(task, text, attachments, without_unmapped)
                .await
        });
        cx.spawn(async move |this, cx| {
            let outcome = match finished.await {
                Some(Ok(sent)) => Ok(sent),
                Some(Err(error)) => Err(Rejection::of(&error)),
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
    /// out as `sent`. A message the daemon holds for another Machine's turn
    /// leaves the pending ones at once: from then on the daemon's list of
    /// held messages is what shows (ADR 0077).
    ///
    /// `id` names the pending message, `outcome` is the daemon's answer,
    /// `refused` says where a refused message goes, and `sent` is its text
    /// and files, which go back into the draft in case its box closed.
    fn delivered(
        &mut self,
        id: u64,
        outcome: Result<SendOutcome, Rejection>,
        refused: Refused,
        sent: (String, Vec<PathBuf>),
        cx: &mut Context<'_, Self>,
    ) {
        self.sending = false;
        match outcome {
            Ok(outcome) => {
                self.unmapped_refusal = None;
                self.hold_if_held(id, outcome);
                if matches!(refused, Refused::BackToDraft) {
                    cx.emit(Sent);
                }
            }
            Err(rejection) => {
                self.turn_started = None;
                if rejection.unmapped {
                    self.unmapped_refusal = Some(rejection.reason.clone());
                }
                match refused {
                    Refused::StaysInHistory if rejection.unmapped => {
                        self.timeline.refuse_unmapped(id, rejection.reason);
                    }
                    Refused::StaysInHistory => self.timeline.refuse(id, rejection.reason),
                    Refused::BackToDraft => {
                        self.error = Some(rejection.reason);
                        self.timeline.withdraw(id);
                        let (text, files) = sent;
                        let task = self.id;
                        self.app
                            .update(cx, |app, _| app.give_back_draft(task, text, files));
                    }
                }
            }
        }
        cx.notify();
    }
}

impl TaskModel {
    /// Takes the pending message `id` out of the history when the daemon
    /// `outcome` says it holds it.
    fn hold_if_held(&mut self, id: u64, outcome: SendOutcome) {
        if outcome == SendOutcome::Held {
            self.turn_started = None;
            self.timeline.withdraw(id);
        }
    }
}

/// Why the daemon refused a message.
struct Rejection {
    /// What it said, in words a person can act on.
    reason: String,
    /// Whether it refused because the Task has Folders this Machine hasn't
    /// mapped.
    unmapped: bool,
}

impl Rejection {
    fn plain(reason: &str) -> Self {
        Self {
            reason: reason.to_owned(),
            unmapped: false,
        }
    }

    fn of(error: &ClientError) -> Self {
        Self {
            reason: error.to_string(),
            unmapped: matches!(
                error,
                ClientError::Daemon(failure) if failure.kind == FailureKind::UnmappedFolders
            ),
        }
    }
}

/// Why Edit left a refused message in the history: the Composer, holding
/// `held` Attachments, couldn't take all of its own as well.
fn too_many_attachments(held: usize) -> String {
    tr_with(
        "composer-too-many-attachments",
        &[("held", held.into()), ("most", MAX_ATTACHMENTS.into())],
    )
}
