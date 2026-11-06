//! [`MediaSettingsModel`]: *Load images from the web*, as the daemon keeps
//! it, for Settings' Network section (ADR 0132). A change saves at once;
//! until the daemon answers, the switch shows what the user asked for.

use concierge_client::MediaSettings;
use gpui::{Context, Entity, Subscription, Task};

use crate::state::app::AppState;

/// The setting and what became of the last change.
pub(crate) struct MediaSettingsModel {
    app: Entity<AppState>,
    /// What the daemon said, once it did.
    stored: Option<MediaSettings>,
    /// What the user asked for, until the daemon answers.
    asked: Option<MediaSettings>,
    /// Why the daemon refused the last change, or couldn't be read.
    problem: Option<String>,
    /// The connection the setting was read on.
    generation: u64,
    task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl MediaSettingsModel {
    /// Reads the setting now, and again whenever the daemon comes back.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let observed = cx.observe(&app, |this, app, cx| this.app_changed(&app, cx));
        let mut this = Self {
            app,
            stored: None,
            asked: None,
            problem: None,
            generation: 0,
            task: None,
            _subscriptions: vec![observed],
        };
        this.load(cx);
        this
    }

    /// Reads the setting again on a new connection to the daemon.
    fn app_changed(&mut self, app: &Entity<AppState>, cx: &mut Context<'_, Self>) {
        if app.read(cx).generation() != self.generation {
            self.load(cx);
        }
        cx.notify();
    }

    /// The app the setting belongs to.
    pub(crate) fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// The setting the switch shows.
    pub(crate) fn shown(&self) -> Option<MediaSettings> {
        self.asked.or(self.stored)
    }

    /// Why the last read or change didn't work.
    pub(crate) fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Whether a change is on its way.
    pub(crate) fn saving(&self) -> bool {
        self.asked.is_some()
    }

    fn load(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        self.generation = app.generation();
        let Some(client) = app.client().cloned() else {
            return;
        };
        let read = app.io().run(async move { client.media_settings().await });
        self.task = Some(cx.spawn(async move |this, cx| {
            let Some(read) = read.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.answered(read, "couldn't read whether pictures load from the web");
                cx.notify();
            });
        }));
    }

    /// Turns *Load images from the web* on or off.
    pub(crate) fn set(&mut self, load_from_web: bool, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let Some(client) = app.client().cloned() else {
            return;
        };
        let settings = MediaSettings { load_from_web };
        self.asked = Some(settings);
        self.problem = None;
        let saved = app
            .io()
            .run(async move { client.set_media_settings(settings).await });
        self.task = Some(cx.spawn(async move |this, cx| {
            let Some(saved) = saved.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.asked = None;
                let changed = saved.is_ok();
                this.answered(saved, "couldn't change whether pictures load from the web");
                // Pictures answered under the old setting are asked again.
                if changed {
                    ensemblr_ui::markdown::forget_answers(cx);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn answered(
        &mut self,
        answer: Result<MediaSettings, concierge_client::ClientError>,
        context: &str,
    ) {
        match answer {
            Ok(settings) => {
                self.stored = Some(settings);
                self.problem = None;
            }
            Err(error) => {
                tracing::warn!(%error, "{context}");
                self.problem = Some(error.to_string());
            }
        }
    }
}
