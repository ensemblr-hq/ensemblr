//! [`MediaSettingsModel`]: *Load images from the web*, as the daemon keeps
//! it, for Settings' Network section (ADR 0132). A change saves at once;
//! until the daemon answers, the switch shows what the user asked for (see
//! [`crate::state::value`]).

use std::future::Future;

use concierge_client::{Client, ClientError, MediaSettings};
use gpui::{Context, Entity};

use crate::state::app::AppState;
use crate::state::value::{Setting, Value};

/// The setting and what became of the last change.
pub(crate) struct MediaSettingsModel {
    value: Value<MediaSettings>,
}

impl MediaSettingsModel {
    /// Reads the setting now, and again whenever the daemon comes back.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let mut this = Self {
            value: Value::new(app),
        };
        this.follow(cx);
        this
    }

    /// The app the setting belongs to.
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        self.value.app()
    }

    /// The setting the switch shows.
    pub(crate) fn shown(&self) -> Option<MediaSettings> {
        self.value.shown().copied()
    }

    /// Why the last change or read didn't work.
    pub(crate) fn problem(&self) -> Option<&str> {
        self.value.refusal().or_else(|| self.value.load_failed())
    }

    /// Whether a change is on its way.
    pub(crate) const fn saving(&self) -> bool {
        self.value.is_saving()
    }

    /// Turns *Load images from the web* on or off.
    pub(crate) fn set(&mut self, load_from_web: bool, cx: &mut Context<'_, Self>) {
        self.change_to(MediaSettings { load_from_web }, cx);
    }
}

impl Setting for MediaSettingsModel {
    type Data = MediaSettings;
    type Reply = MediaSettings;

    fn value(&mut self) -> &mut Value<MediaSettings> {
        &mut self.value
    }

    async fn read(client: Client) -> Result<MediaSettings, ClientError> {
        client.media_settings().await
    }

    fn write(
        client: Client,
        _stored: &MediaSettings,
        wanted: &MediaSettings,
    ) -> impl Future<Output = Result<MediaSettings, ClientError>> + Send + 'static + use<> {
        let wanted = *wanted;
        async move { client.set_media_settings(wanted).await }
    }

    /// Asks pictures answered under the old setting again after a save.
    fn accept(
        &mut self,
        reply: MediaSettings,
        saved: bool,
        cx: &mut Context<'_, Self>,
    ) -> MediaSettings {
        if saved {
            ensemblr_ui::markdown::forget_answers(cx);
        }
        reply
    }

    fn refused(&mut self, error: &ClientError) -> String {
        error.to_string()
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::TaskListEvent;
    use gpui::{AppContext as _, TestAppContext};
    use serde_json::json;

    use super::MediaSettingsModel;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};
    use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};

    #[gpui::test]
    fn a_reconnect_during_a_save_leaves_the_switch_usable(cx: &mut TestAppContext) {
        let (release, held) = std::sync::mpsc::channel::<()>();
        let held = std::sync::Mutex::new(held);
        let fake = FakeDaemon::start_concurrent(move |request| {
            let load_from_web = match request["action"].as_str() {
                Some("settings") => false,
                Some("set_settings") => {
                    let _released = held
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .recv_timeout(std::time::Duration::from_secs(10));
                    true
                }
                _ => return refused("unsupported", "not in this test"),
            };
            json!({"ok": {"type": "media_settings", "settings": {"load_from_web": load_from_web}}})
        });
        let runtime = runtime::start().unwrap();
        let client = fake.client(&runtime, cx);
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Connected {
                    client,
                    tasks: Vec::new(),
                },
                cx,
            );
        });
        let model = cx.new(|cx| MediaSettingsModel::new(app.clone(), cx));
        wait_until(cx, |cx| {
            model.read_with(cx, |model, _| model.shown().is_some())
        });

        model.update(cx, |model, cx| model.set(true, cx));
        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(Vec::new())), cx);
        });
        wait_until(cx, |_| {
            let asked = fake.requests("media");
            asked
                .iter()
                .filter(|request| request["action"] == "settings")
                .count()
                == 2
        });
        release.send(()).unwrap();

        wait_until(cx, |cx| model.read_with(cx, |model, _| !model.saving()));
        model.read_with(cx, |model, _| {
            assert!(model.shown().is_some_and(|shown| shown.load_from_web));
        });
    }
}
