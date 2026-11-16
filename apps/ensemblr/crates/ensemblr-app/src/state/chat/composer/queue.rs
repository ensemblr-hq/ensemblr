//! The queue's strip (the plan's §1.5): Remove, drag to reorder, Send
//! now and Edit for each queued message, and Resume for a held queue. A
//! message that leaves the queue unsent takes its echo with it.

use ensemblr_core::followup::SendHow;
use ensemblr_core::message::{Message, PromptId};
use gpui::Context;

use super::{ComposerEvent, ComposerState};
use crate::model::chat::TabKey;
use crate::model::chat::echo::EchoState;
use crate::strings::chat::composer as words;
use crate::strings::failures;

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

    /// Sends queued message `index` now: it leaves the queue first, so a
    /// turn that ends meanwhile can't start it too, then steers into the
    /// turn that runs, or starts one. Its echo stays out of the timeline
    /// until the daemon records it; a queue that can't be edited keeps it.
    pub(crate) fn send_queued_now(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        let TabKey::Session(session) = self.tab else {
            return;
        };
        let mut rest = self.queue(cx);
        if self.sending || index >= rest.len() {
            return;
        }
        let (message, _) = rest.remove(index);
        let tab = self.tab;
        let echo = self
            .queued_prompt_id(index, cx)
            .and_then(|id| self.app.read(cx).chat().echo_sent_as(tab, id));
        let (rest, ids): (Vec<_>, Vec<_>) = rest.into_iter().unzip();
        let Some(unqueued) = self.client_run(cx, move |client| async move {
            client.edit_queue(session, rest, ids).await
        }) else {
            self.say(words::NOT_CONNECTED, cx);
            return;
        };
        let first = self.first_state(cx);
        self.restate(echo, first, cx);
        self.sending = true;
        cx.spawn(async move |this, cx| {
            let unqueued = unqueued.await;
            let _closed = this.update(cx, |this, cx| {
                this.sending = false;
                match unqueued {
                    Ok(()) => this.send_to(session, message, (SendHow::Steer, echo), cx),
                    Err(error) => {
                        this.restate(echo, EchoState::Queued, cx);
                        this.say(failures::of(&error), cx);
                    }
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

    /// Replaces the Session's queue with `queue`.
    fn edit_queue(&mut self, queue: Vec<(Message, Option<PromptId>)>, cx: &mut Context<'_, Self>) {
        let TabKey::Session(session) = self.tab else {
            return;
        };
        let (queue, ids): (Vec<_>, Vec<_>) = queue.into_iter().unzip();
        self.work(cx, move |client| async move {
            client.edit_queue(session, queue, ids).await
        });
    }
}
