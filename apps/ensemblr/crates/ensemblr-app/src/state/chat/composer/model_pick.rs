//! The model and thinking picker: the model and level a tab runs on, a
//! draft tab's pick or its Session's own, ⌥T's next level, and the
//! models the picker offers.

use ensemblr_client::{ClientError, SessionSummary, WorkspacesEvent};
use ensemblr_core::ThinkingLevel;
use ensemblr_core::catalogue::ModelEntry;
use gpui::Context;

use super::ComposerState;
use crate::model::chat::TabKey;
use crate::model::chat::composer::next_level;
use crate::state::app::Feed;
use crate::strings::chat::composer as words;
use crate::strings::failures;

impl ComposerState {
    /// The model and level the tab runs on: a draft tab's pick, a
    /// Session's own.
    pub(crate) fn model(&self, cx: &gpui::App) -> (Option<String>, Option<ThinkingLevel>) {
        match self.tab {
            TabKey::Draft(_) => {
                let draft = self.draft(cx);
                (draft.model, draft.thinking)
            }
            TabKey::Session(session) => self
                .app
                .read(cx)
                .store()
                .sessions
                .get(&session)
                .map(|summary| (summary.model.clone(), summary.thinking))
                .unwrap_or_default(),
        }
    }

    /// Picks `entry` at `level` (`None`: its default).
    pub(crate) fn pick_model(
        &mut self,
        entry: &ModelEntry,
        level: Option<ThinkingLevel>,
        cx: &mut Context<'_, Self>,
    ) {
        let (model, level) = (entry.id.clone(), level.or(entry.default_level));
        match self.tab {
            TabKey::Draft(_) => {
                let tab = self.tab;
                self.app.update(cx, |app, _| {
                    let draft = app.chat_mut().drafts.entry(tab).or_default();
                    draft.model = Some(model);
                    draft.thinking = level;
                });
                cx.notify();
            }
            TabKey::Session(session) => self.summary_work(cx, move |client| async move {
                let summary = client.set_session_model(session, Some(model)).await?;
                match level {
                    Some(level) if summary.thinking != Some(level) => {
                        client.set_session_thinking(session, Some(level)).await
                    }
                    _ => Ok(summary),
                }
            }),
        }
    }

    /// ⌥T: the next thinking level of the tab's model.
    pub(crate) fn cycle_thinking(&mut self, cx: &mut Context<'_, Self>) {
        let (model, level) = self.model(cx);
        let entry = self.catalogue.as_ref().and_then(|catalogue| {
            catalogue
                .groups
                .iter()
                .flat_map(|group| &group.models)
                .find(|entry| {
                    model
                        .as_ref()
                        .map_or(entry.is_default, |model| entry.id == *model)
                })
                .cloned()
        });
        let Some(entry) = entry else {
            return;
        };
        let next = next_level(&entry.levels, level.or(entry.default_level));
        if next.is_some() {
            self.pick_model(&entry, next, cx);
        }
    }

    /// Asks for the models the picker offers.
    pub(super) fn load_catalogue(&self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (app.client().cloned(), app.io().cloned()) else {
            return;
        };
        let listing = io.run(async move { client.list_models().await });
        cx.spawn(async move |this, cx| {
            if let Some(Ok(catalogue)) = listing.await {
                let _closed = this.update(cx, |this, cx| {
                    this.catalogue = Some(catalogue);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Runs `work`, whose answer is the Session's summary, into the
    /// summaries.
    fn summary_work<W, F>(&mut self, cx: &mut Context<'_, Self>, work: W)
    where
        W: FnOnce(ensemblr_client::Client) -> F + 'static,
        F: Future<Output = Result<SessionSummary, ClientError>> + Send + 'static,
    {
        let Some(working) = self.client_run(cx, work) else {
            self.say(words::NOT_CONNECTED, cx);
            return;
        };
        let app = self.app.clone();
        cx.spawn(async move |this, cx| match working.await {
            Ok(summary) => cx.update(|cx| {
                app.update(cx, |app, cx| {
                    app.receive(
                        Feed::Event(WorkspacesEvent::SessionsChanged(vec![summary])),
                        cx,
                    );
                });
            }),
            Err(error) => {
                let _closed = this.update(cx, |this, cx| this.say(failures::of(&error), cx));
            }
        })
        .detach();
    }
}
