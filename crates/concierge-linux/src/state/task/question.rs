//! Claude's Questions on [`TaskModel`]: the prompt for the oldest ones
//! waiting, the user's answers as they make them, and sending or declining
//! them.

use concierge_client::QuestionAnswer;
use gpui::Context;

use super::TaskModel;
use crate::model::question::{Confirmed, QuestionForm};

impl TaskModel {
    /// The prompt for the oldest Questions waiting, if any.
    pub(crate) const fn question_form(&self) -> Option<&QuestionForm> {
        self.form.as_ref()
    }

    /// Changes the answers in the prompt with `change`.
    pub(crate) fn edit_answers(
        &mut self,
        change: impl FnOnce(&mut QuestionForm),
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(form) = &mut self.form {
            change(form);
            cx.notify();
        }
    }

    /// Enter in the prompt: goes on to the next Question or the review, or
    /// sends the answers when there is nowhere further to go.
    pub(crate) fn confirm_answers(&mut self, cx: &mut Context<'_, Self>) {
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
        self.form = oldest.cloned().map(QuestionForm::new);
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
        let task = self.id;
        let answered = request.clone();
        self.request_failing_with(
            cx,
            "Couldn't answer Claude's questions",
            move |client| async move { client.answer_question(task, request, answer).await },
            // An accepted answer stays pending until the daemon resolves the
            // Questions, so they can't be answered twice.
            move |this, accepted, _| {
                if !accepted {
                    this.answering.remove(&answered);
                }
            },
        );
    }
}

#[cfg(test)]
mod tests;
