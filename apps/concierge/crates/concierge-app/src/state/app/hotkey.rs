//! The global hotkey as [`AppState`] knows it: whether the desktop bound
//! it, where Settings' requests for it go, and whether the desktop's
//! settings for it could be opened.

use gpui::Context;
use tokio::sync::mpsc::UnboundedSender;

use super::AppState;
use crate::hotkey::HotkeyRequest;
use crate::model::status::Hotkey;
use crate::words::tr;

impl AppState {
    /// Records whether the global hotkey is bound.
    pub(crate) fn set_hotkey(&mut self, hotkey: Hotkey, cx: &mut Context<'_, Self>) {
        self.hotkey = hotkey;
        cx.notify();
    }

    /// Where to send what Settings asks of the global hotkey.
    pub(crate) fn set_hotkey_requests(&mut self, requests: UnboundedSender<HotkeyRequest>) {
        self.hotkey_requests = Some(requests);
    }

    /// Opens the desktop's settings for the global hotkey, to change its
    /// keys. Its new keys come back through [`AppState::set_hotkey`].
    pub(crate) fn configure_hotkey(&mut self, cx: &mut Context<'_, Self>) {
        let sent = self
            .hotkey_requests
            .as_ref()
            .is_some_and(|requests| requests.send(HotkeyRequest::Configure).is_ok());
        if !sent {
            tracing::warn!("the global hotkey isn't running; can't open its settings");
            self.hotkey_settings_failed(tr("app-global-shortcuts-not-running").to_owned(), cx);
        }
    }

    /// Records why the desktop's settings for the global hotkey couldn't be
    /// opened.
    pub(crate) fn hotkey_settings_failed(&mut self, reason: String, cx: &mut Context<'_, Self>) {
        self.hotkey_settings_failure = Some(reason);
        cx.notify();
    }

    /// Records the keys the desktop bound the global hotkey to. A `fresh`
    /// bind, in a new portal session, may reach a portal that can open the
    /// desktop's settings after all, so Settings offers to again.
    pub(crate) fn hotkey_bound(&mut self, hotkey: Hotkey, fresh: bool, cx: &mut Context<'_, Self>) {
        if fresh {
            self.hotkey_settings_failure = None;
        }
        self.set_hotkey(hotkey, cx);
    }

    /// Why the desktop's settings for the global hotkey couldn't be opened,
    /// once they couldn't.
    pub(crate) fn hotkey_settings_failure(&self) -> Option<&str> {
        self.hotkey_settings_failure.as_deref()
    }

    /// Whether the global hotkey is bound, and to what.
    pub(crate) const fn hotkey(&self) -> &Hotkey {
        &self.hotkey
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};

    use crate::model::status::{Hotkey, Trigger};
    use crate::runtime::{self, Io};
    use crate::state::app::AppState;

    fn bound() -> Hotkey {
        Hotkey::Bound {
            triggers: vec![Trigger {
                id: "quick-panel".to_owned(),
                keys: "Ctrl+Alt+Space".to_owned(),
            }],
            configurable: true,
        }
    }

    #[gpui::test]
    fn a_failure_to_open_the_settings_lasts_until_the_portal_binds_again(cx: &mut TestAppContext) {
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));

        app.update(cx, |app, cx| {
            app.hotkey_bound(bound(), true, cx);
            // Nothing takes the request: the hotkey isn't running.
            app.configure_hotkey(cx);
            assert!(app.hotkey_settings_failure().is_some());

            // New keys for the same session don't change that.
            app.hotkey_bound(bound(), false, cx);
            assert!(app.hotkey_settings_failure().is_some());

            app.hotkey_bound(bound(), true, cx);
            assert_eq!(app.hotkey_settings_failure(), None);
        });
    }
}
