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

/// A page's inset and the gap between its sections; nesting under a parent
/// row.
pub const PAGE: f32 = 24.;

/// Room around a page's own title block, and a dialog's lead.
pub const SECTION: f32 = 32.;

/// An empty state's or a welcome's padding.
pub const HERO: f32 = 48.;

/// Every step, smallest first.
pub const SCALE: [f32; 7] = [TIGHT, INLINE, STACK, CARD, PAGE, SECTION, HERO];

#[cfg(test)]
mod tests {
    use super::SCALE;

    #[test]
    fn every_step_is_on_the_four_pixel_grid_and_grows() {
        assert!(SCALE.iter().all(|step| step.rem_euclid(4.) == 0.));
        assert!(SCALE.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
