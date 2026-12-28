//! Asking the daemon for a queued message to edit, and asking again after a
//! reconnect (`model::chat::take`). It lives in `AppState`, so an answer
//! outlives the composer that asked.

use ensemblr_client::ClientError;
use ensemblr_core::message::TakeId;
use gpui::Context;

use crate::model::chat::take::Take;
use crate::state::app::AppState;

impl AppState {
    /// Asks the daemon for `take`'s message, whose echo goes: the row or the
    /// composer has it from now on. Returns whether there is a daemon to ask.
    pub(crate) fn take_queued(&mut self, take: Take, cx: &mut Context<'_, Self>) -> bool {
        if self.client_of_workspace(take.workspace).is_none() {
            return false;
        }
        let id = take.id;
        let chat = self.chat_mut();
        chat.unqueue(take.prompt_id);
        chat.takes.push(take);
        self.ask_take(id, cx);
        cx.notify();
        true
    }

    /// Asks again for every message whose answer hasn't come, under the same
    /// ids: the connection their answers were to come over is gone.
    pub(crate) fn ask_takes_again(&mut self, cx: &mut Context<'_, Self>) {
        let waiting: Vec<TakeId> = self.chat().takes.iter().map(|take| take.id).collect();
        for id in waiting {
            self.ask_take(id, cx);
        }
    }

    /// Asks for take `id`'s message and settles it by the answer.
    fn ask_take(&mut self, id: TakeId, cx: &mut Context<'_, Self>) {
        let Some(asked) = self.chat_mut().asking(id) else {
            return;
        };
        let (Some(client), Some(io)) = (self.client_of_workspace(asked.workspace), self.io())
        else {
            return;
        };
        let client = client.clone();
        let (session, prompt_id) = (asked.session, asked.prompt_id);
        let answering = io.run(async move { client.take_queued(session, prompt_id, id).await });
        cx.spawn(async move |this, cx| {
            let answer = answering.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                app.chat_mut().answered(&asked, &answer);
                cx.notify();
            });
        })
        .detach();
    }
}
