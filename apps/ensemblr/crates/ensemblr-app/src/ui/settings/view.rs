//! [`SettingsView`] (phase 15 §1.1, §3.2, Builder C): the nav in the
//! sidebar's place and one pane in the content panel, built through the
//! registry the first time it shows and kept for the visit; Back and
//! Escape (in [`crate::command::settings::SETTINGS_CONTEXT`]) leave it once
//! nothing inside it is open; the block error over every You pane while
//! `config.json` doesn't parse.

use gpui::{Context, Entity, IntoElement, Render, Window};

use crate::state::app::AppState;
use crate::state::layout::Layout;

/// Settings, while it shows. The Main window makes it when Settings opens
/// and drops it when Settings closes.
#[derive(Debug)]
pub(crate) struct SettingsView {}

impl SettingsView {
    /// Settings for `app`, laid out as `layout` says.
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

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        gpui::Empty
    }
}
