//! The fill a row or card takes under the pointer and when selected: the
//! sidebar's accent laid on stronger. Dark's accent is a faint white that
//! drew almost nothing over the translucent chrome, so Dark lays it on
//! harder than Light; the contrast tests hold both to their floors.

use gpui::{App, Hsla};
use gpui_component::ActiveTheme as _;

/// What a row is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowFill {
    /// Under the pointer.
    Hover,
    /// The selected row.
    Selected,
}

impl RowFill {
    /// How many times the sidebar's accent the fill takes, in `dark` or
    /// light mode.
    #[must_use]
    pub const fn strength(self, dark: bool) -> f32 {
        match (self, dark) {
            (Self::Hover, false) => 1.4,
            (Self::Selected, false) => 2.6,
            (Self::Hover, true) => 1.9,
            (Self::Selected, true) => 3.0,
        }
    }

    /// The fill, see-through like the accent, for a row on the sidebar.
    #[must_use]
    pub fn color(self, cx: &App) -> Hsla {
        let theme = cx.theme();
        let accent = theme.sidebar_accent;
        Hsla {
            a: (accent.a * self.strength(theme.mode.is_dark())).min(1.),
            ..accent
        }
    }

    /// The fill laid on `base` as one opaque colour, for a surface that
    /// must not show what is behind it.
    #[must_use]
    pub fn on(self, base: Hsla, cx: &App) -> Hsla {
        Hsla { a: 1., ..base }.blend(self.color(cx))
    }
}
