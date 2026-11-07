//! The fill a row or card takes under the pointer and when selected, by
//! its older name: [`crate::state::Fill`]'s hover and selected, Concierge's
//! Task list's fills. New code names `state::Fill`; this stays until the
//! last caller moves.

use gpui::{App, Hsla};

use crate::state::Fill;

/// What a row is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowFill {
    /// Under the pointer: [`Fill::Hover`].
    Hover,
    /// The selected row: [`Fill::Selected`].
    Selected,
}

impl RowFill {
    /// The state token it names.
    #[must_use]
    pub const fn fill(self) -> Fill {
        match self {
            Self::Hover => Fill::Hover,
            Self::Selected => Fill::Selected,
        }
    }

    /// How many times the sidebar's accent the fill takes. The same in both
    /// modes now; the mode stays an argument for the callers that pass it.
    #[must_use]
    pub const fn strength(self, _dark: bool) -> f32 {
        self.fill().strength()
    }

    /// The fill, see-through like the accent.
    #[must_use]
    pub fn color(self, cx: &App) -> Hsla {
        self.fill().color(cx)
    }

    /// The fill laid on `base` as one opaque colour.
    #[must_use]
    pub fn on(self, base: Hsla, cx: &App) -> Hsla {
        self.fill().on(base, cx)
    }
}
