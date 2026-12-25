//! Sending Claude's Questions on [`TaskModel`] their answer, or the user's
//! refusal.

use concierge_client::{ClientError, FailureKind, QuestionAnswer, QuestionResolution, Update};
use gpui::{Context, Task};

use super::TaskModel;

impl TaskModel {
    /// Takes `answer` to the Questions of `request` to the daemon, and resolves
    /// to whether it arrived. Questions someone else answered, or Claude took
    /// back, leave the Task quietly and count as arrived; with no daemon there
    /// it did not arrive.
    pub(crate) fn answer_questions(
        &mut self,
        request: String,
        answer: QuestionAnswer,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        let Some(client) = self.app.read(cx).client().cloned() else {
            return Task::ready(false);
        };
        let task = self.id;
        let sent = request.clone();
        let finished = self
            .app
            .read(cx)
            .io()
            .run(async move { client.answer_question(task, sent, answer).await });
        cx.spawn(async move |this, cx| match finished.await {
            // `None`: the runtime is shutting down with the app.
            None | Some(Ok(())) => true,
            Some(Err(ClientError::Daemon(failure)))
                if failure.kind == FailureKind::UnknownQuestion =>
            {
                let _gone = this.update(cx, |this, cx| {
                    this.timeline.apply(Update::QuestionResolved {
                        request,
                        resolution: QuestionResolution::Withdrawn,
                    });
                    cx.notify();
                });
                true
            }
            Some(Err(error)) => {
                tracing::warn!(%error, "Claude's Questions couldn't be answered");
                false
            }
        })
    }
}

#[cfg(test)]
mod tests;
