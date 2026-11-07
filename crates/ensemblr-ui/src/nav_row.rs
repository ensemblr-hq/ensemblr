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
use gpui::{App, Div, FontWeight, Hsla, Styled as _, px};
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

/// `fill` laid on the sidebar's own colour, painted as one opaque colour.
/// Over the translucent sidebar a see-through fill shows only as much as
/// the blur behind lets it: on macOS in Dark the selected and hovered rows
/// read the same as the sidebar. Opaque, the fill shows as set. Offscreen
/// the chrome is the opaque sidebar colour already, so renders don't change.
#[must_use]
pub fn on_sidebar(fill: Hsla, cx: &App) -> Hsla {
    Hsla {
        a: 1.,
        ..cx.theme().sidebar
    }
    .blend(fill)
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

/// Rows stacked [`GAP`] apart, in rems as Concierge's Task list is.
#[must_use]
pub fn list() -> Div {
    v_flex().gap_1()
}

/// A one-line row's frame: height, inset, corners, body text in its ink
/// and the selected fill. The caller adds the hover ([`hover_bg`], on an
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
        .text_color(ink(selected, cx))
        .when(selected, |row| row.bg(selected_bg(cx)))
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

    use super::{GAP, HEIGHT, INSET, hover_bg, selected_bg};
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
                    let sidebar = gpui::Hsla {
                        a: 1.,
                        ..cx.theme().sidebar
                    };
                    let (hover, selected) = (hover_bg(cx), selected_bg(cx));
                    assert_eq!((hover.a, selected.a), (1., 1.));
                    assert!(hover != sidebar && selected != sidebar && hover != selected);
                });
            }
        }
    }
}
