//! The one tab strip both apps draw: Ensemblr's chat tabs and its right
//! panel's, Concierge's Project and Automation tabs. A strip is a row of
//! square tabs on a hairline, the first flush with the panel's edge; the
//! tab in front takes the selected row fill and a 2 px underline in the app's accent, a
//! tab under the pointer the hover fill. The fills are the sidebar rows'
//! (Concierge's Task rows), so a tab and a row say "here" the same way.
//!
//! An app builds its strip from [`strip`] and each tab from [`tab`], adds
//! its own icon, label ([`label`]) and trailing controls, and puts
//! [`underline`] on the tab in front. A tab in the panel's rounded corner
//! takes [`in_corner`], so its fill follows the corner.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Div, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    px,
};
use gpui_component::{ActiveTheme as _, h_flex};

use crate::type_ramp::TypeRamp as _;

/// A strip's height, in px.
pub const STRIP_HEIGHT: f32 = 36.;

/// The underline under the tab in front, in px.
pub const UNDERLINE: f32 = 2.;

/// The room on each side of a tab's content, in px.
pub const TAB_PAD: f32 = crate::space::STACK;

/// How strong the hover fill is, of the selected one: the sidebar rows'.
const HOVER_ALPHA: f32 = 0.6;

/// The fill under the pointer: the sidebar rows' hover.
#[must_use]
pub fn hover_fill(cx: &App) -> Hsla {
    cx.theme().sidebar_accent.opacity(HOVER_ALPHA)
}

/// The fill of the tab in front: the sidebar rows' selected fill.
#[must_use]
pub fn active_fill(cx: &App) -> Hsla {
    cx.theme().sidebar_accent
}

/// The strip: a full-width row on a hairline, its first tab flush with
/// the left edge.
pub fn strip(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    h_flex()
        .id(id)
        .role(gpui::Role::TabList)
        .w_full()
        .h(px(STRIP_HEIGHT))
        .flex_none()
        .relative()
        .items_center()
        .border_b_1()
        .border_color(cx.theme().border)
}

/// A square tab, in front when `active`: full height, its content
/// [`TAB_PAD`] in from each side, the fills on hover and in front.
pub fn tab(id: impl Into<ElementId>, active: bool, cx: &App) -> Stateful<Div> {
    let (hover, front) = (hover_fill(cx), active_fill(cx));
    h_flex()
        .id(id)
        .role(gpui::Role::Tab)
        .relative()
        .flex_none()
        .h_full()
        .items_center()
        .gap_2()
        .px(px(TAB_PAD))
        .cursor_pointer()
        .when(active, |tab| tab.bg(front))
        .when(!active, |tab| tab.hover(move |style| style.bg(hover)))
        .active(move |style| style.bg(front))
}

/// A tab in the panel's top-left corner: its fill rounds with the panel,
/// which doesn't clip what it holds.
#[must_use]
pub fn in_corner(tab: Stateful<Div>) -> Stateful<Div> {
    tab.rounded_tl(px(crate::chrome::PANEL_RADIUS))
}

/// A tab's label: body text, medium, in ink in front and secondary behind.
pub fn label(text: impl Into<SharedString>, active: bool, cx: &App) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_body()
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active {
            cx.theme().foreground
        } else {
            cx.theme().muted_foreground
        })
        .child(text.into())
}

/// The accent line under the tab in front, on the strip's hairline:
/// Concierge's amber, Ensemblr's blue.
pub fn underline(cx: &App) -> impl IntoElement {
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .h(px(UNDERLINE))
        .bg(cx.theme().primary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_keeps_its_content_off_both_edges_on_the_spacing_scale() {
        assert!(crate::space::SCALE.contains(&TAB_PAD));
        const { assert!(UNDERLINE < STRIP_HEIGHT / 4.) };
    }
}
