//! When the Main window opens the invite to star the repository (ADR 0286):
//! never on the app's first launch nor in a run that showed the wizard, and
//! otherwise once the start is settled and nothing else has the window.

use ensemblr_ui::star_invite;
use gpui::base::Root;
use gpui::{Context, Entity, Subscription, Window, px};

use super::MainWindow;
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::strings::tray::APP_NAME;
use crate::ui::lockup::app_icon;

impl MainWindow {
    /// Looks whether to invite once `window` stands, and whenever the wizard's
    /// state, `app` or the window's dialogs change, through `cx`. Returns the
    /// subscriptions to the first two, none where nothing made the wizard; the
    /// one to the dialogs ends with the window's [`Root`].
    pub(super) fn watch_for_star_invite(
        app: &Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Vec<Subscription> {
        let Some(onboarding) = Prefs::get(cx).map(|prefs| prefs.onboarding.clone()) else {
            return Vec::new();
        };
        cx.defer_in(window, |this, window, cx| {
            if let Some(root) = window.root::<Root>().flatten() {
                cx.observe_in(&root, window, |this, _, window, cx| {
                    this.invite_to_star(window, cx);
                })
                .detach();
            }
            this.invite_to_star(window, cx);
        });
        vec![
            cx.observe_in(&onboarding, window, |this, _, window, cx| {
                this.invite_to_star(window, cx);
            }),
            cx.observe_in(app, window, |this, _, window, cx| {
                this.invite_to_star(window, cx);
            }),
        ]
    }

    /// Opens the invite in `window`, through `cx`, if the user is still to be
    /// asked, an earlier run finished the wizard, and no dialog, Settings,
    /// wizard or cutover review is up.
    fn invite_to_star(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.layout.read(cx).star_invite_due()
            || !Prefs::get(cx).is_some_and(|prefs| prefs.onboarding.read(cx).done_before_this_run())
            || self.app.read(cx).view().covers_window()
            || window.root::<Root>().flatten().is_none()
            || crate::ui::cutover::dialog_open(window, cx)
        {
            return;
        }
        let layout = self.layout.clone();
        star_invite::open(
            APP_NAME,
            || app_icon(px(star_invite::LOGO)),
            move |cx| layout.update(cx, Layout::star_invite_answered),
            window,
            cx,
        );
    }
}

#[cfg(test)]
mod tests;
