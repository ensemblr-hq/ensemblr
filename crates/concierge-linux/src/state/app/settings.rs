//! Settings in the Main window.

use gpui::Context;

use super::AppState;

impl AppState {
    /// Opens Settings in the Main window, in place of the open Task.
    #[expect(clippy::unused_self, reason = "a stub until the Settings screen lands")]
    pub(crate) fn open_settings(&mut self, cx: &mut Context<'_, Self>) {
        // The Settings screen fills this in: it records that Settings is
        // open and notifies, and the Main window shows it.
        tracing::debug!("asked to open Settings");
        cx.notify();
    }
}
