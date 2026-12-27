//! When the Main window opens the invite to star the repository (ADR 0286):
//! never on the app's first launch nor in a run that started on the Setup
//! screen, and otherwise once nothing else has the window.

use ensemblr_ui::star_invite;
use gpui::base::Root;
use gpui::{Context, IntoElement as _, Window, px};
use gpui_component::WindowExt as _;

use super::MainWindow;
use crate::state::app::AppState;
use crate::ui::parts::brand_mark;

impl MainWindow {
    /// Looks whether to invite now that `window` stands, and again through
    /// `cx` whenever its dialogs change, so the invite follows one it waited
    /// for.
    pub(super) fn watch_for_star_invite(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(root) = window.root::<Root>().flatten() {
            cx.observe_in(&root, window, |this, _, window, cx| {
                this.invite_to_star(window, cx);
            })
            .detach();
        }
        self.invite_to_star(window, cx);
    }

    /// Opens the invite in `window`, through `cx`, if the user is still to be
    /// asked and no dialog or Settings is up.
    pub(super) fn invite_to_star(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.app.read(cx).star_invite_due()
            || self.settings.is_some()
            || window.root::<Root>().flatten().is_none()
            || window.has_active_dialog(cx)
        {
            return;
        }
        let app = self.app.clone();
        star_invite::open(
            "Concierge",
            || brand_mark(px(star_invite::LOGO)).into_any_element(),
            move |cx| app.update(cx, AppState::star_invite_answered),
            window,
            cx,
        );
    }
}

#[cfg(test)]
mod tests;
