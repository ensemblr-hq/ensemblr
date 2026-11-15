//! Running a request on a client and taking its answer in.

use super::*;

impl AppState {
    /// Runs `work` on the client on the I/O runtime; its summary, when it
    /// has one, goes into the store at once, and its notices or a refusal
    /// are said in `window`. Nothing runs while disconnected.
    pub(super) fn request<F>(
        &self,
        work: impl FnOnce(Client) -> F,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool>
    where
        F: Future<Output = Result<Answer, ClientError>> + Send + 'static,
    {
        self.request_in(self.environments.own_key(), work, window, cx)
    }

    /// [`Self::request`] on the client of the Environment that holds
    /// `workspace`: only its daemon knows it, so the own one would answer
    /// that the Workspace is no longer there.
    pub(super) fn request_on<F>(
        &self,
        workspace: WorkspaceId,
        work: impl FnOnce(Client) -> F,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool>
    where
        F: Future<Output = Result<Answer, ClientError>> + Send + 'static,
    {
        self.request_in(self.key(workspace).env, work, window, cx)
    }

    /// [`Self::request`] on Environment `env`'s client.
    pub(super) fn request_in<F>(
        &self,
        env: ensemblr_core::EnvironmentId,
        work: impl FnOnce(Client) -> F,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool>
    where
        F: Future<Output = Result<Answer, ClientError>> + Send + 'static,
    {
        if self.client_for(env).is_none() || self.io.is_none() {
            return Task::ready(false);
        }
        let answer = self.answer_in(env, work, window, cx);
        cx.spawn(async move |_, cx| match answer.await {
            Ok(_) => true,
            Err(error) => {
                if let Some(window) = window {
                    cx.update(|cx| refused(window, &error, cx));
                }
                false
            }
        })
    }

    /// [`Self::request_in`] without the refusal's toast: the Workspace the
    /// answer changed, or why the daemon refused, for a view that says it
    /// in place. Notices are still said in `window`. The summary goes into
    /// `env`'s Store.
    pub(super) fn answer_in<F>(
        &self,
        env: ensemblr_core::EnvironmentId,
        work: impl FnOnce(Client) -> F,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<Option<WorkspaceId>, ClientError>>
    where
        F: Future<Output = Result<Answer, ClientError>> + Send + 'static,
    {
        let (Some(client), Some(io)) = (self.client_for(env), &self.io) else {
            return Task::ready(Err(ClientError::Disconnected));
        };
        let running = io.run(work(client.clone()));
        cx.spawn(async move |this, cx| {
            let outcome = running.await.unwrap_or(Err(ClientError::Disconnected));
            match outcome {
                Ok((summary, notices)) => {
                    let id = summary.as_ref().map(|summary| summary.id);
                    let _gone = this.update(cx, |app, cx| {
                        if let (Some(summary), Some(slot)) =
                            (summary, app.environments.slot_of(env))
                        {
                            app.changed = Some(app.fold_slot(
                                slot,
                                Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)),
                            ));
                            cx.notify();
                        }
                        if let Some(window) = window {
                            told(window, &notices, cx);
                        }
                    });
                    Ok(id)
                }
                Err(error) => {
                    tracing::warn!(%error, "the daemon refused");
                    Err(error)
                }
            }
        })
    }
}
