//! What covers the window's body, under the title band (phase 15, the
//! lead's): Settings or the wizard, made when it opens and dropped when it
//! closes, so a Settings pane lives for one visit.

use gpui::{AnyElement, AppContext as _, Context, Entity, IntoElement as _, Window};

use super::MainWindow;
use crate::model::View;
use crate::ui::onboarding::OnboardingView;
use crate::ui::settings::SettingsView;

/// The views that cover the body while they show.
#[derive(Debug, Default)]
pub(super) struct Overlays {
    settings: Option<Entity<SettingsView>>,
    /// Settings just closed, kept until the next draw: GPUI tells a field it
    /// lost focus at the end of the draw that hid it, and a field that saves
    /// on blur (Repository › Environment, Actions) must still be there to.
    closing: Option<Entity<SettingsView>>,
    onboarding: Option<Entity<OnboardingView>>,
}

impl MainWindow {
    /// The body Settings or the wizard puts over the sidebar and the
    /// content panel, while one shows.
    pub(super) fn overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Option<AnyElement> {
        let view = self.app.read(cx).view();
        if !matches!(view, View::Settings(_)) {
            self.overlays.closing = self.overlays.settings.take();
        }
        if view != View::Onboarding {
            self.overlays.onboarding = None;
        }
        let (app, layout) = (self.app.clone(), self.layout.clone());
        match view {
            View::Settings(_) => {
                let settings = self
                    .overlays
                    .settings
                    .get_or_insert_with(|| cx.new(|cx| SettingsView::new(app, layout, window, cx)));
                Some(settings.clone().into_any_element())
            }
            View::Onboarding => {
                let onboarding = self
                    .overlays
                    .onboarding
                    .get_or_insert_with(|| cx.new(|cx| OnboardingView::new(app, cx)));
                Some(onboarding.clone().into_any_element())
            }
            View::Workspace | View::Board | View::History | View::Issues => None,
        }
    }
}
