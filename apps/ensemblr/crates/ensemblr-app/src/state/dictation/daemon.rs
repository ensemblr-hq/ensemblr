//! What the app asks the daemon about its speech models: the requests, one
//! at a time, and the polling while a model downloads.

use std::time::Duration;

use ensemblr_client::{Client, ClientError, DictationStatus, SpeechModel, SpeechModelId};
use gpui::Context;
use tokio::sync::oneshot;

use super::DictationModel;

/// How often a running download's progress is asked again.
const POLL: Duration = Duration::from_millis(250);

impl DictationModel {
    /// Downloads `model`, from Settings.
    pub(crate) fn download_model(&mut self, model: SpeechModelId, cx: &mut Context<'_, Self>) {
        self.ask(
            move |client| async move { client.download_speech_model(model).await },
            |_, _, _| {},
            cx,
        );
    }

    /// Stops `model`'s download; what arrived is kept for the next one.
    pub(crate) fn cancel_model(&mut self, model: SpeechModelId, cx: &mut Context<'_, Self>) {
        self.ask(
            move |client| async move { client.cancel_speech_model_download(model).await },
            |_, _, _| {},
            cx,
        );
    }

    /// Deletes `model`, from Settings.
    pub(crate) fn remove(&mut self, model: SpeechModelId, cx: &mut Context<'_, Self>) {
        self.ask(
            move |client| async move { client.remove_speech_model(model).await },
            |_, _, _| {},
            cx,
        );
    }

    /// Asks the daemon where the models are, as Settings opens.
    pub(crate) fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        self.ask(
            |client| async move { client.dictation_status().await },
            |_, _, _| {},
            cx,
        );
    }

    /// Runs `request` on the daemon once the request before it is answered or
    /// failed, so the daemon sees them, and the app takes the answers, in the
    /// order they were asked. Keeps the status it answers, runs `then` with
    /// whether it succeeded and follows any download; with no daemon to ask,
    /// runs `then` at once.
    ///
    /// Each request holds a sender the next one waits on, and dropping it is
    /// what says the request is done.
    pub(super) fn ask<F>(
        &mut self,
        request: impl FnOnce(Client) -> F + 'static,
        then: impl FnOnce(&mut Self, bool, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) where
        F: Future<Output = Result<DictationStatus, ClientError>> + Send + 'static,
    {
        let (Some(client), Some(io)) = (self.app.read(cx).client().cloned(), self.io.clone())
        else {
            then(self, false, cx);
            return;
        };
        let before = self.last_request.take();
        let (turn, next) = oneshot::channel();
        self.last_request = Some(next);
        cx.spawn(async move |this, cx| {
            if let Some(before) = before {
                let _done = before.await;
            }
            let answered = io.run(request(client)).await;
            let _gone = this.update(cx, |this, cx| {
                let ok = matches!(answered, Some(Ok(_)));
                match answered {
                    Some(Ok(status)) => this.received(status, cx),
                    Some(Err(error)) => tracing::warn!(%error, "dictation's request failed"),
                    None => {}
                }
                then(this, ok, cx);
                this.watch(cx);
            });
            drop(turn);
        })
        .detach();
    }

    /// Asks the daemon again every [`POLL`] while a model downloads, so
    /// the composer and Settings follow it.
    pub(super) fn watch(&mut self, cx: &mut Context<'_, Self>) {
        let downloading = |status: &DictationStatus| {
            status
                .models
                .iter()
                .any(|model| matches!(model.state, SpeechModel::Downloading { .. }))
        };
        if !self.status.as_ref().is_some_and(downloading) {
            self.polling = None;
            return;
        }
        if self.polling.is_some() {
            return;
        }
        self.polling = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(POLL).await;
            let _gone = this.update(cx, |this, cx| {
                this.polling = None;
                this.refresh(cx);
            });
        }));
    }
}
