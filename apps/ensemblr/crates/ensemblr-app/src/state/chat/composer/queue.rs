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

/// Where a dragged queued message is now, found by its prompt id: `None`
/// when it left the queue, or it has no id (a row stored before every
/// queued message had one), since an index may name another by now.
fn resolve_dragged(ids: &[Option<PromptId>], id: Option<PromptId>) -> Option<usize> {
    let id = id?;
    ids.iter().position(|queued| *queued == Some(id))
}

impl ComposerState {
    /// Takes queued message `index` out of the queue.
    pub(crate) fn remove_queued(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        let mut queue = self.queue(cx);
        if index < queue.len() {
            queue.remove(index);
            self.unqueue(index, cx);
            self.edit_queue(queue, cx);
        }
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

    /// Moves the queued message a drag picked up: found again in the queue
    /// as it is now by `id`, since the turn may have taken one meanwhile.
    /// Nothing when it left.
    pub(crate) fn move_dragged_queued(
        &mut self,
        id: Option<PromptId>,
        to: usize,
        cx: &mut Context<'_, Self>,
    ) {
        let ids: Vec<_> = self.queue(cx).into_iter().map(|(_, id)| id).collect();
        if let Some(from) = resolve_dragged(&ids, id) {
            self.move_queued(from, to, cx);
        }
    }

    /// Sends queued message `index` now, out of the queue and into the
    /// turn that runs, or a new one, in one daemon step keyed by its prompt
    /// id, so it can't also start as the next turn. Its echo stays out of
    /// the timeline until the daemon records it, and goes when the message
    /// had already left the queue; a refused one stays queued.
    pub(crate) fn send_queued_now(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        let TabKey::Session(session) = self.tab else {
            return;
        };
        if self.sending || index >= self.queue(cx).len() {
            return;
        }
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
        cx.spawn(async move |this, cx| {
            let sent = sending.await;
            let _closed = this.update(cx, |this, cx| {
                this.sending = false;
                match sent {
                    Ok(Some(disposition)) => this.restate(echo, landed(disposition), cx),
                    // It had started already: the timeline holds it now.
                    Ok(None) => this.app.update(cx, |app, cx| {
                        app.chat_mut().unqueue(prompt_id);
                        cx.notify();
                    }),
                    Err(error) => {
                        this.restate(echo, EchoState::Queued, cx);
                        this.say(failures::of(&error), cx);
                    }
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

    /// Takes queued message `index` back into the draft, to edit.
    pub(crate) fn edit_queued(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        let mut queue = self.queue(cx);
        if index < queue.len() {
            let (message, _) = queue.remove(index);
            self.unqueue(index, cx);
            self.edit_queue(queue, cx);
            cx.emit(ComposerEvent::GiveBack(message));
        }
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
        self.queue(cx)
            .into_iter()
            .filter_map(|(_, id)| id)
            .collect()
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
    use super::{PromptId, resolve_dragged};

    #[test]
    fn a_dragged_message_is_found_by_its_id_and_never_by_a_stale_index() {
        let (a, b) = (
            PromptId::from_uuid(uuid::Uuid::from_u128(1)),
            PromptId::from_uuid(uuid::Uuid::from_u128(2)),
        );
        assert_eq!(resolve_dragged(&[Some(b), Some(a)], Some(a)), Some(1));
        assert_eq!(resolve_dragged(&[Some(b)], Some(a)), None);
        assert_eq!(resolve_dragged(&[None, None], None), None);
    }
}
