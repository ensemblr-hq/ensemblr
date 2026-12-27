//! The main window's first view.

use gpui_kit::component::{ActiveTheme, label::Label, v_flex};
use gpui_kit::*;

/// The empty state the app starts with.
pub struct HomeView;

impl Render for HomeView {
    /// Draws the empty state, centered in the window.
    ///
    /// The window is not used; `cx` supplies the theme. Returns the element tree.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("home")
            .test_support()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .p_6()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(Label::new("Nothing here yet").text_lg())
            .child(
                Label::new("Your first feature goes in this window.")
                    .text_sm()
                    .text_color(cx.theme().muted_foreground),
            )
    }
}
