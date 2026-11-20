//! The queue's strip (the plan's §1.5): Remove, drag to reorder, Send
//! now and Edit for each queued message, and Resume for a held queue. A
//! message that leaves the queue unsent takes its echo with it.

use ensemblr_core::SessionId;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::{Message, PromptId};
use gpui::Context;

use super::send::landed;
use super::{ComposerEvent, ComposerState};
use crate::model::chat::TabKey;
use crate::model::chat::echo::EchoState;
use crate::strings::chat::composer as words;
use crate::strings::failures;

/// A queued message's row as the strip drew it: its place then, and the
/// prompt id it was queued under.
pub(crate) type QueuedRow = (usize, Option<PromptId>);

/// Where the message drawn as `row` is in the queue now, which may have
/// moved on since: found by its prompt id, or, for a row stored before
/// every queued message had one, at its place while that row has none
/// either. `None` when it left.
fn now_at(ids: &[Option<PromptId>], (index, id): QueuedRow) -> Option<usize> {
    match id {
        Some(_) => ids.iter().position(|queued| *queued == id),
        None => matches!(ids.get(index), Some(None)).then_some(index),
    }
}

impl ComposerState {
    /// Takes the queued message drawn as `row` out of the queue.
    pub(crate) fn remove_queued(&mut self, row: QueuedRow, cx: &mut Context<'_, Self>) {
        let Some(index) = self.place(row, cx) else {
            return;
        };
        let mut queue = self.queue(cx);
        queue.remove(index);
        self.unqueue(index, cx);
        self.edit_queue(queue, cx);
    }

    /// Moves queued message `from` to place `to`: the one dragged onto a
    /// row takes its place, the ones between shift one over.
    pub(crate) fn move_queued(&mut self, from: usize, to: usize, cx: &mut Context<'_, Self>) {
        let mut queue = self.queue(cx);
        if from == to || from >= queue.len() || to >= queue.len() {
            return;
        }
        let message = queue.remove(from);
        queue.insert(to, message);
        self.edit_queue(queue, cx);
    }

    /// Moves the queued message a drag picked up, drawn as `from`, onto
    /// the row drawn as `to`: both found again in the queue as it is now,
    /// since the turn may have taken one meanwhile. Nothing when either
    /// left.
    pub(crate) fn move_dragged_queued(
        &mut self,
        from: QueuedRow,
        to: QueuedRow,
        cx: &mut Context<'_, Self>,
    ) {
        let ids = self.ids(cx);
        if let (Some(from), Some(to)) = (now_at(&ids, from), now_at(&ids, to)) {
            self.move_queued(from, to, cx);
        }
    }

    /// Sends the queued message drawn as `row` now, out of the queue and
    /// into the turn that runs, or a new one, in one daemon step keyed by
    /// its prompt id, so it can't also start as the next turn. Its echo
    /// stays out of the timeline until the daemon records it, and goes when
    /// the message had already left the queue; a refused one stays queued.
    pub(crate) fn send_queued_now(&mut self, row: QueuedRow, cx: &mut Context<'_, Self>) {
        let TabKey::Session(session) = self.tab else {
            return;
        };
        if self.sending {
            return;
        }
        let Some(index) = self.place(row, cx) else {
            return;
        };
        let Some(prompt_id) = self.queued_prompt_id(index, cx) else {
            self.send_unkeyed_now(session, index, cx);
            return;
        };
        let echo = self.app.read(cx).chat().echo_sent_as(self.tab, prompt_id);
        let Some(sending) = self.client_run(cx, move |client| async move {
            client.send_queued(session, prompt_id).await
        }) else {
            self.say(words::NOT_CONNECTED, cx);
            return;
        };
        let first = self.first_state(cx);
        self.restate(echo, first, cx);
        self.sending = true;
        let app = self.app.clone();
        cx.spawn(async move |this, cx| {
            let sent = sending.await;
            // Settled through the app, so it holds after a switch to
            // another tab dropped this composer.
            cx.update(|cx| {
                app.update(cx, |app, cx| {
                    let chat = app.chat_mut();
                    match (&sent, echo) {
                        (Ok(Some(disposition)), Some(echo)) => {
                            chat.set_echo(echo, landed(*disposition));
                        }
                        // It had started already: the timeline holds it now.
                        (Ok(None), _) => chat.unqueue(prompt_id),
                        (Err(_), Some(echo)) => {
                            chat.set_echo(echo, EchoState::Queued);
                        }
                        (_, None) => {}
                    }
                    cx.notify();
                });
            });
            let _closed = this.update(cx, |this, cx| {
                this.sending = false;
                if let Err(error) = &sent {
                    this.say(failures::of(error), cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// [`Self::send_queued_now`] for a row stored before every queued
    /// message had a prompt id: out of the queue first, then steered in.
    fn send_unkeyed_now(&mut self, session: SessionId, index: usize, cx: &mut Context<'_, Self>) {
        let mut rest = self.queue(cx);
        let base = self.base(cx);
        let (message, _) = rest.remove(index);
        let (rest, ids): (Vec<_>, Vec<_>) = rest.into_iter().unzip();
        let Some(unqueued) = self.client_run(cx, move |client| async move {
            client.edit_queue_from(session, rest, ids, base).await
        }) else {
            self.say(words::NOT_CONNECTED, cx);
            return;
        };
        self.sending = true;
        cx.spawn(async move |this, cx| {
            let unqueued = unqueued.await;
            let _closed = this.update(cx, |this, cx| {
                this.sending = false;
                match unqueued {
                    Ok(()) => this.send_to(session, message, (SendHow::Steer, None), cx),
                    Err(error) => this.say(failures::of(&error), cx),
                }
            });
        })
        .detach();
    }

    /// Takes the queued message drawn as `row` back into the draft, to
    /// edit. Waits while an attachment is stored, as Send does: the field
    /// is rebuilt from what is stored, which would drop it.
    pub(crate) fn edit_queued(&mut self, row: QueuedRow, cx: &mut Context<'_, Self>) {
        if self.any_storing() {
            self.say(words::STILL_STORING, cx);
            return;
        }
        let Some(index) = self.place(row, cx) else {
            return;
        };
        let mut queue = self.queue(cx);
        let (message, _) = queue.remove(index);
        self.unqueue(index, cx);
        self.edit_queue(queue, cx);
        cx.emit(ComposerEvent::GiveBack(message));
    }

    /// Where the message drawn as `row` is in the queue now.
    fn place(&self, row: QueuedRow, cx: &gpui::App) -> Option<usize> {
        now_at(&self.ids(cx), row)
    }

    /// The prompt ids of the Session's queue as it is now, in order.
    fn ids(&self, cx: &gpui::App) -> Vec<Option<PromptId>> {
        self.timeline
            .as_ref()
            .and_then(|timeline| timeline.read(cx).detail())
            .map(|detail| detail.queue.iter().map(|queued| queued.prompt_id).collect())
            .unwrap_or_default()
    }

    /// Lets a held queue go again.
    pub(crate) fn resume_queue(&mut self, cx: &mut Context<'_, Self>) {
        let TabKey::Session(session) = self.tab else {
            return;
        };
        self.work(cx, move |client| async move {
            client.resume_queue(session).await
        });
    }

    /// Queued message `index` left the queue unsent: its echo goes.
    fn unqueue(&self, index: usize, cx: &mut Context<'_, Self>) {
        if let Some(prompt_id) = self.queued_prompt_id(index, cx) {
            self.app.update(cx, |app, cx| {
                app.chat_mut().unqueue(prompt_id);
                cx.notify();
            });
        }
    }

    /// The prompt id queued message `index` was sent under, if it has one.
    fn queued_prompt_id(&self, index: usize, cx: &gpui::App) -> Option<PromptId> {
        self.timeline
            .as_ref()
            .and_then(|timeline| timeline.read(cx).detail())
            .and_then(|detail| detail.queue.get(index))
            .and_then(|queued| queued.prompt_id)
    }

    /// The Session's queue as it is now, each message with the prompt id it
    /// was queued under, which the daemon checks is still queued.
    fn queue(&self, cx: &gpui::App) -> Vec<(Message, Option<PromptId>)> {
        self.timeline
            .as_ref()
            .and_then(|timeline| timeline.read(cx).detail())
            .map(|detail| {
                detail
                    .queue
                    .iter()
                    .map(|queued| (queued.message.clone(), queued.prompt_id))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The prompt ids of the Session's queue as this app read it, the
    /// base of an edit: a message queued since, under another id, stays.
    fn base(&self, cx: &gpui::App) -> Vec<PromptId> {
        self.ids(cx).into_iter().flatten().collect()
    }

    /// Replaces the Session's queue, as this app read it, with `queue`.
    fn edit_queue(&mut self, queue: Vec<(Message, Option<PromptId>)>, cx: &mut Context<'_, Self>) {
        let TabKey::Session(session) = self.tab else {
            return;
        };
        let base = self.base(cx);
        let (queue, ids): (Vec<_>, Vec<_>) = queue.into_iter().unzip();
        self.work(cx, move |client| async move {
            client.edit_queue_from(session, queue, ids, base).await
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{PromptId, now_at};

    #[test]
    fn a_drawn_row_is_found_by_its_id_and_never_by_a_stale_index() {
        let (a, b) = (
            PromptId::from_uuid(uuid::Uuid::from_u128(1)),
            PromptId::from_uuid(uuid::Uuid::from_u128(2)),
        );
        // Drawn as [A, B]; A has left, so B's old place names nothing.
        assert_eq!(now_at(&[Some(b), Some(a)], (0, Some(a))), Some(1));
        assert_eq!(now_at(&[Some(b)], (0, Some(a))), None);
        assert_eq!(now_at(&[Some(b)], (1, Some(b))), Some(0));
        // A row without an id holds its place only while that one has none.
        assert_eq!(now_at(&[None, None], (1, None)), Some(1));
        assert_eq!(now_at(&[Some(b)], (0, None)), None);
        assert_eq!(now_at(&[None], (1, None)), None);
    }
}
