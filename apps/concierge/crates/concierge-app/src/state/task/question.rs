//! Claude's Questions on [`TaskModel`]: the prompt for the oldest ones
//! waiting, the user's answers as they make them, and sending or declining
//! them.

use concierge_client::{ClientError, FailureKind, QuestionAnswer, QuestionResolution, Update};
use gpui::Context;

use super::TaskModel;
use crate::model::question::{Answers as _, Confirmed, QuestionForm, form};

impl TaskModel {
    /// The prompt for the oldest Questions waiting, if any.
    pub(crate) const fn question_form(&self) -> Option<&QuestionForm> {
        self.form.as_ref()
    }

    /// Changes the answers in the prompt with `change`. Not while they are
    /// on their way: the prompt shows what went.
    pub(crate) fn edit_answers(
        &mut self,
        change: impl FnOnce(&mut QuestionForm),
        cx: &mut Context<'_, Self>,
    ) {
        if self.is_sending_answers() {
            return;
        }
        if let Some(form) = &mut self.form {
            change(form);
            cx.notify();
        }
    }

    /// Enter in the prompt: goes on to the next Question or the review, or
    /// sends the answers when there is nowhere further to go.
    pub(crate) fn confirm_answers(&mut self, cx: &mut Context<'_, Self>) {
        if self.is_sending_answers() {
            return;
        }
        let Some(confirmed) = self.form.as_mut().map(QuestionForm::confirm) else {
            return;
        };
        if confirmed == Confirmed::Send {
            self.send_answers(cx);
        }
        cx.notify();
    }

    /// Sends the prompt's answers. Questions left unanswered go as such.
    pub(crate) fn send_answers(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(form) = &self.form {
            let request = form.request().to_owned();
            let answer = form.answer();
            self.answer_questions(request, answer, cx);
        }
    }

    /// Declines the prompt's Questions: Claude is told the user declined to
    /// answer them, and goes on.
    pub(crate) fn decline_questions(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(form) = &self.form {
            let request = form.request().to_owned();
            self.answer_questions(request, QuestionAnswer::Declined, cx);
        }
    }

    /// Whether the last answer to the prompt didn't reach Claude.
    pub(crate) const fn answer_failed(&self) -> bool {
        self.answer_failed
    }

    /// Whether the answer to the prompt is on its way.
    pub(crate) fn is_sending_answers(&self) -> bool {
        self.form
            .as_ref()
            .is_some_and(|form| self.is_answering(form.request()))
    }

    /// Keeps the prompt on the oldest Questions waiting: a new prompt when
    /// they changed, none when nothing waits. The answers made so far stay
    /// while the same Questions wait.
    pub(super) fn follow_questions(&mut self) {
        let oldest = self.timeline.questions().first();
        if oldest.map(|prompt| prompt.request.as_str())
            == self.form.as_ref().map(QuestionForm::request)
        {
            return;
        }
        self.form = oldest.cloned().map(form);
        self.answer_failed = false;
    }

    fn answer_questions(
        &mut self,
        request: String,
        answer: QuestionAnswer,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.answering.insert(request.clone()) {
            return;
        }
        self.answer_failed = false;
        let Some(client) = self.app.read(cx).client().cloned() else {
            self.answered(&request, Err(None), cx);
            return;
        };
        let task = self.id;
        let sent = request.clone();
        let finished = self
            .app
            .read(cx)
            .io()
            .run(async move { client.answer_question(task, sent, answer).await });
        cx.spawn(async move |this, cx| {
            let finished = finished.await;
            let _gone = this.update(cx, |this, cx| {
                // `None`: the runtime is shutting down with the app.
                let outcome = finished.unwrap_or(Ok(())).map_err(Some);
                this.answered(&request, outcome, cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Takes in how answering `request` went. An accepted answer stays
    /// pending until the daemon resolves the Questions, so they can't be
    /// answered twice. Questions someone else answered, or Claude took
    /// back, leave quietly. Any other failure keeps the answers for another
    /// try; `None` is a daemon that wasn't there.
    fn answered(
        &mut self,
        request: &str,
        outcome: Result<(), Option<ClientError>>,
        cx: &mut Context<'_, Self>,
    ) {
        match outcome {
            Ok(()) => {}
            Err(Some(ClientError::Daemon(failure)))
                if failure.kind == FailureKind::UnknownQuestion =>
            {
                self.answering.remove(request);
                self.timeline.apply(Update::QuestionResolved {
                    request: request.to_owned(),
                    resolution: QuestionResolution::Withdrawn,
                });
                self.follow_questions();
            }
            Err(error) => {
                if let Some(error) = error {
                    tracing::warn!(%error, "Claude's Questions couldn't be answered");
                }
                self.answering.remove(request);
                self.answer_failed = true;
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
