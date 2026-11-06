//! One icon size per context, in px, on gpui-component's own steps: a
//! status mark or an icon beside small text is `.xsmall()`, one beside body
//! text `.small()`, one in a row, a toolbar or the composer `.medium()`, an
//! empty state's `.large()`. An icon on a button or in a menu takes the
//! control's size. Icons are Lucide's, at its 2 px stroke on a 24 px grid.

/// Status marks and the results on tool rows.
pub const MARK: f32 = 12.;

/// Beside small text: meta, warnings under a row, hints.
pub const META: f32 = 12.;

/// Beside body text: tool rows, cards, chips, strips, dense buttons.
pub const INLINE: f32 = 14.;

/// Rows, the Task's header, the composer, the title bar.
pub const ROW: f32 = 16.;

/// Empty states only, above their text.
pub const HERO: f32 = 24.;

/// [`ROW`] on anything gpui-component sizes: the step `Sizable` has no
/// method for.
pub trait Row: gpui_component::Sizable + Sized {
    /// Sets the element at gpui-component's medium step, [`ROW`] for an icon.
    #[must_use]
    fn medium(self) -> Self {
        self.with_size(gpui_component::Size::Medium)
    }
}

impl<T: gpui_component::Sizable> Row for T {}
