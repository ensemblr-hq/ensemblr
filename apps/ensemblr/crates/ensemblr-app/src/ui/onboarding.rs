//! The first-run wizard (phase 15 §1.5, Builder C): a 560 px column over
//! the whole window, its steps Welcome, Harness, GitHub, Linear and Ready,
//! each one doable later, the whole of it skippable and run again from
//! Settings and Help. Its steps go in `onboarding/`, declared here.

use gpui::{Context, Entity, IntoElement, Render, Window};

use crate::state::app::AppState;
use crate::state::layout::Layout;

/// The wizard, while it shows. The Main window makes it when the wizard
/// opens and drops it when it closes.
#[derive(Debug)]
pub(crate) struct OnboardingView {}

impl OnboardingView {
    /// The wizard for `app`.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let _ = (app, layout, window, cx);
        Self {}
    }
}

impl Render for OnboardingView {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        gpui::Empty
    }
}
