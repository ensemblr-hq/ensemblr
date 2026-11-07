//! The one tab strip both apps draw: Ensemblr's chat tabs and its right
//! panel's, Concierge's Project and Automation tabs. A strip is a row of
//! square tabs on a hairline, the first flush with the panel's edge; the
//! tab in front takes the selected row fill and a 2 px underline in the app's accent, a
//! label keeps one weight in every state (an unread tab adds [`unread_dot`]), a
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

use crate::state::Fill;
use crate::type_ramp::TypeRamp as _;

/// A strip's height, in px.
pub const STRIP_HEIGHT: f32 = 36.;

/// The underline under the tab in front, in px.
pub const UNDERLINE: f32 = 2.;

/// The room on each side of a tab's content, in px.
pub const TAB_PAD: f32 = crate::space::STACK;

/// The fill under the pointer: the state token every row hovers with.
#[must_use]
pub fn hover_fill(cx: &App) -> Hsla {
    Fill::Hover.color(cx)
}

/// The fill of the tab in front: the selected state token.
#[must_use]
pub fn active_fill(cx: &App) -> Hsla {
    Fill::Selected.color(cx)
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
    let (hover, front, pressed) = (hover_fill(cx), active_fill(cx), Fill::Pressed.color(cx));
    h_flex()
        .id(id)
        .role(gpui::Role::Tab)
        .relative()
        .flex_none()
        .h_full()
        .items_center()
        .gap_2()
        .px(px(TAB_PAD))
        // Every tab keeps the underline's room, so its content sits on one
        // line in front, behind and under the pointer.
        .pb(px(UNDERLINE))
        .cursor_pointer()
        .when(active, |tab| tab.bg(front))
        .when(!active, |tab| tab.hover(move |style| style.bg(hover)))
        .active(move |style| style.bg(pressed))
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

/// The mark after an unread tab's label: the accent's dot. A label keeps
/// one weight in every state; this says "unread".
pub fn unread_dot(cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .size(px(UNREAD_DOT))
        .rounded_full()
        .bg(cx.theme().primary)
}

/// The unread dot's size, in px.
pub const UNREAD_DOT: f32 = 6.;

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

    use gpui::{Context, Render, TestAppContext, Window};

    /// Two tabs side by side, the first in front with its underline.
    struct Strip;

    impl Render for Strip {
        fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            strip("strip", cx)
                .child(
                    tab("front", true, cx)
                        .child(
                            label("Fix the login redirect", true, cx)
                                .debug_selector(|| "front-label".into()),
                        )
                        .child(underline(cx)),
                )
                .child(tab("behind", false, cx).child(
                    label("Review the diff", false, cx).debug_selector(|| "behind-label".into()),
                ))
        }
    }

    /// The label in front and the one behind sit on one line: the
    /// underline takes no room from the tab in front alone.
    #[gpui::test]
    fn a_label_sits_on_the_same_line_in_front_and_behind(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let (_, cx) = cx.add_window_view(|_, _| Strip);
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
        let front = cx.debug_bounds("front-label").unwrap();
        let behind = cx.debug_bounds("behind-label").unwrap();
        assert_eq!(front.top(), behind.top());
        assert_eq!(front.size.height, behind.size.height);
    }

    #[test]
    fn a_tab_keeps_its_content_off_both_edges_on_the_spacing_scale() {
        assert!(crate::space::SCALE.contains(&TAB_PAD));
        const { assert!(UNDERLINE < STRIP_HEIGHT / 4.) };
    }
}
