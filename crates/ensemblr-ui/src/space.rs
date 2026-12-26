//! The spacing scale both apps lay out with, in px: 4, 8, 12, 16, 24, 32,
//! 48 and nothing between. A padding, gap or margin is one of these, or a
//! gpui helper on them (`_1` 4, `_2` 8, `_3` 12, `_4` 16, `_6` 24, `_8`
//! 32, `_12` 48). Only 1 px hairlines, the focus ring's room and the
//! window frame's platform insets sit off it.

/// Title to subtitle, an icon cluster, row to row in a list, a menu's edge.
pub const TIGHT: f32 = 4.;

/// Icon to label, control to control; a row's text inside its pill.
pub const INLINE: f32 = 8.;

/// Items stacked in a card; a heading to its group; a small card's padding.
pub const STACK: f32 = 12.;

/// A card's or a dialog's padding; between groups in a pane.
pub const CARD: f32 = 16.;

/// A dialog's inset.
pub const DIALOG: f32 = 20.;

/// A page's inset and the gap between its sections; nesting under a parent
/// row.
pub const PAGE: f32 = 24.;

/// Room around a page's own title block, and a dialog's lead.
pub const SECTION: f32 = 32.;

/// An empty state's or a welcome's padding.
pub const HERO: f32 = 48.;

/// Every step, smallest first.
pub const SCALE: [f32; 7] = [TIGHT, INLINE, STACK, CARD, PAGE, SECTION, HERO];

/// The rhythm of a pane's sections: a heading has [`SECTION`] above it
/// after an earlier section and [`STACK`] to its first row; rows in a
/// section sit [`INLINE`] apart or touch; a row's own lines [`TIGHT`].
pub mod rows {
    /// A menu, tree or file row, and a toolbar: the 28 px hit floor.
    pub const DENSE: f32 = 28.;

    /// A one-line row in a list, a picker or a nav.
    pub const ROW: f32 = 32.;

    /// A title over a caption.
    pub const TWO_LINE: f32 = 44.;

    /// A caption, a title and a line under it; or a title over two lines.
    pub const THREE_LINE: f32 = 64.;

    /// Every row height, shortest first.
    pub const HEIGHTS: [f32; 4] = [DENSE, ROW, TWO_LINE, THREE_LINE];
}

#[cfg(test)]
mod tests {
    use super::{SCALE, rows};
    use crate::type_ramp::{BODY, SMALL};

    #[test]
    fn every_step_is_on_the_four_pixel_grid_and_grows() {
        assert!(SCALE.iter().all(|step| step.rem_euclid(4.) == 0.));
        assert!(SCALE.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn every_row_height_is_on_the_four_pixel_grid_and_grows() {
        assert!(rows::HEIGHTS.iter().all(|row| row.rem_euclid(4.) == 0.));
        assert!(rows::HEIGHTS.windows(2).all(|pair| pair[0] < pair[1]));
    }

    /// A two-line row holds a body line over a small one with room for its
    /// edges; on less the caption touches the next row's name.
    #[test]
    fn a_two_line_row_fits_a_title_over_a_caption() {
        const { assert!(rows::TWO_LINE >= BODY.line + SMALL.line + super::TIGHT) };
        const { assert!(rows::THREE_LINE >= 2. * SMALL.line + BODY.line + super::INLINE) };
    }
}
