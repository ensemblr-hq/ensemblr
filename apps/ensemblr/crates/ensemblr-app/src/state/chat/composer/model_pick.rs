//! The model and thinking picker: the model and level a tab runs on, a
//! draft tab's pick or its Session's own, ⌥T's next level, and the
//! models the picker offers.

use ensemblr_client::{ClientError, Failure, SessionSetting, SessionSummary};
use ensemblr_core::ThinkingLevel;
use ensemblr_core::catalogue::ModelEntry;
use ensemblr_core::config::spec::SettingId;
use gpui::{Context, SharedString};

use super::{ComposerState, Refusal};
use crate::model::chat::TabKey;
use crate::model::chat::composer::{find_model, next_level};
use crate::state::prefs::Prefs;
use crate::strings::chat::composer as words;
use crate::strings::failures;

impl ComposerState {
    /// The model and level the tab runs on: a draft tab's pick, else
    /// config.json's defaults, which its Session opens on; a Session's own.
    pub(crate) fn model(&self, cx: &gpui::App) -> (Option<String>, Option<ThinkingLevel>) {
        match self.tab {
            TabKey::Draft(_) => {
                let draft = self.draft(cx);
                let (model, level) = configured(cx);
                // Only one the catalogue lists: the daemon passes over a
                // default it can't run.
                let model = draft.model.or_else(|| {
                    let catalogue = self.catalogue.as_ref()?;
                    model.filter(|model| find_model(catalogue, Some(model)).is_some())
                });
                let thinking = draft
                    .thinking
                    .or_else(|| self.closest(model.as_deref(), level?));
                (model, thinking)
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

    /// `level`, or the closest level `model`'s entry offers, as the daemon
    /// opens a Session at.
    fn closest(&self, model: Option<&str>, level: ThinkingLevel) -> Option<ThinkingLevel> {
        let levels = self
            .catalogue
            .as_ref()
            .and_then(|catalogue| find_model(catalogue, model))
            .map(|entry| entry.levels.as_slice())
            .filter(|levels| !levels.is_empty());
        levels.map_or(Some(level), |levels| level.closest_supported(levels))
    }

    /// Picks `entry` at `level` (`None`: the closest it takes to
    /// config.json's default level, else its own default): a draft tab's in
    /// its draft, a Session's through the daemon. `cx` is the composer's.
    pub(crate) fn pick_model(
        &mut self,
        entry: &ModelEntry,
        level: Option<ThinkingLevel>,
        cx: &mut Context<'_, Self>,
    ) {
        let level = level
            .or_else(|| configured(cx).1?.closest_supported(&entry.levels))
            .or(entry.default_level);
        let model = entry.id.clone();
        match self.tab {
            TabKey::Draft(_) => {
                let tab = self.tab;
                self.app.update(cx, |app, _| {
                    let draft = app.chat_mut().edit_draft(tab);
                    draft.model = Some(model);
                    draft.thinking = level;
                });
                cx.notify();
            }
            TabKey::Session(session) => {
                let asked = Some(entry.id.clone());
                self.summary_work(cx, asked, move |client| async move {
                    let summary = client.set_session_model(session, Some(model)).await?;
                    match level {
                        Some(level) if summary.thinking != Some(level) => {
                            client.set_session_thinking(session, Some(level)).await
                        }
                        _ => Ok(summary),
                    }
                });
            }
        }
    }

    /// ⌥T: picks the next thinking level of the tab's model, telling `cx`.
    pub(crate) fn cycle_thinking(&mut self, cx: &mut Context<'_, Self>) {
        let (model, level) = self.model(cx);
        let entry = self
            .catalogue
            .as_ref()
            .and_then(|catalogue| find_model(catalogue, model.as_deref()))
            .cloned();
        let Some(entry) = entry else {
            return;
        };
        let next = next_level(&entry.levels, level.or(entry.default_level));
        if next.is_some() {
            self.pick_model(&entry, next, cx);
        }
    }

    /// Asks for the models again through `cx` when a daemon said they may have
    /// changed since the last time. The ones listed stay until the answer.
    pub(super) fn follow_models(&mut self, cx: &mut Context<'_, Self>) {
        if self.app.read(cx).models_revision() != self.models_revision {
            self.load_catalogue(cx);
        }
    }

    /// Asks for the models the picker offers, in place of an answer still on
    /// its way, keeping the answer and redrawing through `cx` when it comes.
    pub(super) fn load_catalogue(&mut self, cx: &mut Context<'_, Self>) {
        self.models_revision = self.app.read(cx).models_revision();
        let Some(listing) = self.client_run(cx, |client| async move { client.list_models().await })
        else {
            return;
        };
        self.listing = Some(cx.spawn(async move |this, cx| {
            if let Ok(catalogue) = listing.await {
                let _closed = this.update(cx, |this, cx| {
                    this.catalogue = Some(catalogue);
                    cx.notify();
                });
            }
        }));
    }

    /// Says why `error` stopped a change in the strip. A refused change
    /// names the setting, with the Harness's words as the strip's tooltip
    /// and, for the model, Pick another model; `asked` is the model that
    /// was asked for. Anything else is the sentence of `failures::of`.
    fn say_failure(
        &mut self,
        error: &ClientError,
        asked: Option<&str>,
        cx: &mut Context<'_, Self>,
    ) {
        let ClientError::Daemon(Failure::ChangeRefused {
            harness,
            setting,
            detail,
        }) = error
        else {
            self.say(failures::of(error), cx);
            return;
        };
        let picks_model = *setting == SessionSetting::Model;
        let value = asked.filter(|_| picks_model);
        let sentence = failures::change_refused(*harness, *setting, value);
        let detail = detail
            .as_ref()
            .map(|detail| SharedString::from(detail.text.clone()));
        self.say(sentence, cx);
        self.refusal = Some(Refusal {
            detail,
            picks_model,
        });
    }

    /// Runs `work`, whose answer is the Session's summary, into the
    /// summaries.
    fn summary_work<W, F>(&mut self, cx: &mut Context<'_, Self>, asked: Option<String>, work: W)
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
                    app.session_changed(summary, cx);
                });
            }),
            Err(error) => {
                let _closed = this.update(cx, |this, cx| {
                    this.say_failure(&error, asked.as_deref(), cx);
                });
            }
        })
        .detach();
    }
}

/// config.json's Default model and Default thinking level, as shown.
fn configured(cx: &gpui::App) -> (Option<String>, Option<ThinkingLevel>) {
    let Some(prefs) = Prefs::get(cx) else {
        return (None, None);
    };
    let config = prefs.config.read(cx);
    let word = |id| {
        config
            .value(id)
            .and_then(|value| value.as_str().map(str::to_owned))
    };
    let level = word(SettingId::DefaultThinkingLevel)
        .as_deref()
        .and_then(ThinkingLevel::from_word);
    (word(SettingId::DefaultModel), level)
}
