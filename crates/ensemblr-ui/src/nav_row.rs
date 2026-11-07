//! The one nav row both apps draw: Concierge's Task list, its Settings
//! nav, Ensemblr's Board and History rows, its Workspace rows and its
//! Settings nav. Rows sit [`GAP`] apart so a selected row and a hovered
//! neighbour never touch, are [`HEIGHT`] tall, inset [`INSET`] each side,
//! with `rounded_md` corners, and the theme's
//! [`selected_fill`](crate::theme::selected_fill) and
//! [`hover_fill`](crate::theme::hover_fill) laid on the sidebar opaque
//! ([`selected_bg`], [`hover_bg`]). A row with more in it (a second
//! line, marks, buttons) keeps its content and takes the frame, the gap and
//! the fills from here.

use gpui::prelude::FluentBuilder as _;
use gpui::{App, Div, FontWeight, Hsla, ParentElement as _, Styled as _, div, px};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::type_ramp::TypeRamp as _;

/// A one-line row's height, the 28 px hit floor.
pub const HEIGHT: f32 = crate::space::rows::DENSE;

/// The room between one row and the next, for a list that spaces its rows
/// itself. [`list`] uses gpui's `gap_1`, the same step in rems: 3.75 px at
/// the apps' 15 px rem, as Concierge's Task list has always drawn it.
pub const GAP: f32 = crate::space::TIGHT;

/// The room before a row's content. After it, gpui's `pr_2`, as
/// Concierge's Task rows have it.
pub const INSET: f32 = crate::space::INLINE;

/// The selected row's label weight.
pub const SELECTED_WEIGHT: FontWeight = FontWeight::MEDIUM;

/// A row's ink: the accent's foreground when selected, else the sidebar's.
#[must_use]
pub fn ink(selected: bool, cx: &App) -> Hsla {
    if selected {
        cx.theme().sidebar_accent_foreground
    } else {
        cx.theme().sidebar_foreground
    }
}

/// What a row's opaque fill is laid on: the sidebar as the chrome paints it.
/// Offscreen, where nothing blurs and with Increased contrast that is the
/// sidebar's colour, opaque. Over a blur the chrome is see-through, and in
/// a real macOS Dark window it shows well above its own colour (about
/// rgb(48,46,46) for #1c1b1a); see-through fills on it didn't show at all
/// in either app. So the chrome is laid on white, the lightest the blur can
/// show through, and a Dark row's fill reads above the sidebar, never under.
#[must_use]
pub fn sidebar_bg(cx: &App) -> Hsla {
    gpui::white().blend(crate::window_frame::see_through(cx.theme().sidebar, cx))
}

/// `fill` laid on [`sidebar_bg`] and painted as one opaque colour, which a
/// translucent sidebar can't swallow.
#[must_use]
pub fn on_sidebar(fill: Hsla, cx: &App) -> Hsla {
    sidebar_bg(cx).blend(fill)
}

/// The selected row's fill, opaque on the sidebar.
#[must_use]
pub fn selected_bg(cx: &App) -> Hsla {
    on_sidebar(crate::theme::selected_fill(cx), cx)
}

/// The fill under the pointer, opaque on the sidebar.
#[must_use]
pub fn hover_bg(cx: &App) -> Hsla {
    on_sidebar(crate::theme::hover_fill(cx), cx)
}

/// How wide the selected row's [`selected_mark`] is.
pub const MARK_WIDTH: f32 = 2.;

/// The selected row's second cue, one the pointer never gives: a short
/// bar in the app's accent against the row's left edge, so a selected row
/// beside a hovered one reads apart by more than a fill step and a
/// weight. Add it as a child of a `relative` row ([`frame`] does).
#[must_use]
pub fn selected_mark(cx: &App) -> Div {
    div()
        .absolute()
        .left_0()
        .top(px(crate::space::INLINE))
        .bottom(px(crate::space::INLINE))
        .w(px(MARK_WIDTH))
        .rounded_full()
        .bg(crate::theme::accent(cx))
}

/// Rows stacked [`GAP`] apart, in rems as Concierge's Task list is.
#[must_use]
pub fn list() -> Div {
    v_flex().gap_1()
}

/// A one-line row's frame: height, inset, corners, body text in its ink
/// and the selected fill and [`selected_mark`]. The caller adds the hover ([`hover_bg`], on an
/// unselected row) and the content.
#[must_use]
pub fn frame(selected: bool, cx: &App) -> Div {
    h_flex()
        .h(px(HEIGHT))
        .gap_2()
        .pl(px(INSET))
        .pr_2()
        .rounded_md()
        .text_body()
        .relative()
        .text_color(ink(selected, cx))
        .when(selected, |row| {
            row.bg(selected_bg(cx)).child(selected_mark(cx))
        })
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

    use super::{GAP, HEIGHT, INSET, hover_bg, selected_bg, sidebar_bg};
    use crate::theme::{HOVER_ALPHA, Look, hover_fill, selected_fill};

    #[test]
    fn rows_have_a_gap_and_sit_on_the_four_pixel_grid() {
        const { assert!(GAP > 0.) };
        for size in [GAP, HEIGHT, INSET] {
            assert_eq!(size.rem_euclid(4.), 0.);
        }
    }

    /// The fills are Concierge's Task list's: the accent when selected,
    /// 60% of it under the pointer, in both looks and both modes.
    #[gpui::test]
    fn fills_are_concierges_task_list_fills(cx: &mut TestAppContext) {
        for look in [Look::Concierge, Look::Ensemblr] {
            cx.update(|cx| crate::theme::init_with(look, cx));
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                cx.update(|cx| {
                    Theme::change(mode, None, cx);
                    let accent = cx.theme().sidebar_accent;
                    assert_eq!(selected_fill(cx), accent);
                    assert_eq!(hover_fill(cx), accent.opacity(HOVER_ALPHA));
                    assert!(hover_fill(cx).a > 0. && hover_fill(cx).a < accent.a);
                    // Laid on the sidebar opaque, so a translucent sidebar
                    // can't swallow them.
                    let sidebar = sidebar_bg(cx);
                    assert!((sidebar.a - 1.).abs() < f32::EPSILON);
                    let (hover, selected) = (hover_bg(cx), selected_bg(cx));
                    assert_eq!((hover.a, selected.a), (1., 1.));
                    assert!(hover != sidebar && selected != sidebar && hover != selected);
                });
            }
        }
    }
}
