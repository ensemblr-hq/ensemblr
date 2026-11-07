//! The one nav row both apps draw: Concierge's Task list, its Settings
//! nav, Ensemblr's Board and History rows, its Workspace rows and its
//! Settings nav. Rows sit [`GAP`] apart so a selected row and a hovered
//! neighbour never touch, are [`HEIGHT`] tall, inset [`INSET`] each side,
//! with `rounded_md` corners, the sidebar's accent under the selection and
//! [`HOVER_ALPHA`] of it under the pointer. A row with more in it (a second
//! line, marks, buttons) keeps its content and takes the frame, the gap and
//! the fills from here.

use gpui::prelude::FluentBuilder as _;
use gpui::{App, Div, FontWeight, Hsla, Styled as _, px};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::type_ramp::TypeRamp as _;

/// A one-line row's height, the 28 px hit floor.
pub const HEIGHT: f32 = crate::space::rows::DENSE;

/// The room between one row and the next.
pub const GAP: f32 = crate::space::TIGHT;

/// The room between a row's edges and its content, each side.
pub const INSET: f32 = crate::space::INLINE;

/// How strong the selected fill is under the pointer.
pub const HOVER_ALPHA: f32 = 0.6;

/// The selected row's label weight.
pub const SELECTED_WEIGHT: FontWeight = FontWeight::MEDIUM;

/// The selected row's fill: the sidebar's accent, see-through.
#[must_use]
pub fn selected_fill(cx: &App) -> Hsla {
    cx.theme().sidebar_accent
}

/// The fill under the pointer, and under a dragged row that would drop.
#[must_use]
pub fn hover_fill(cx: &App) -> Hsla {
    selected_fill(cx).opacity(HOVER_ALPHA)
}

/// A row's ink: the accent's foreground when selected, else the sidebar's.
#[must_use]
pub fn ink(selected: bool, cx: &App) -> Hsla {
    if selected {
        cx.theme().sidebar_accent_foreground
    } else {
        cx.theme().sidebar_foreground
    }
}

/// Rows stacked [`GAP`] apart.
#[must_use]
pub fn list() -> Div {
    v_flex().gap(px(GAP))
}

/// A one-line row's frame: height, inset, corners, body text in its ink
/// and the selected fill. The caller adds the hover ([`hover_fill`], on an
/// unselected row) and the content.
#[must_use]
pub fn frame(selected: bool, cx: &App) -> Div {
    h_flex()
        .h(px(HEIGHT))
        .gap_2()
        .px(px(INSET))
        .rounded_md()
        .text_body()
        .text_color(ink(selected, cx))
        .when(selected, |row| row.bg(selected_fill(cx)))
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

    use super::{GAP, HEIGHT, HOVER_ALPHA, INSET, hover_fill, selected_fill};
    use crate::theme::Look;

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
                });
            }
        }
    }
}
