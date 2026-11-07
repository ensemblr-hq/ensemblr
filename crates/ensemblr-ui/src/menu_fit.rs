//! When a popup menu scrolls. gpui-component's `PopupMenu::scrollable`
//! makes its items a scroll box with a scrollbar, capped at half the
//! window or 450 px, whether or not the items need it. [`fit`] measures
//! the items as gpui-component lays them out and turns scrolling on only
//! when they outgrow that cap, so a menu that fits has no scrollbar and
//! nothing to scroll.

use gpui::{Pixels, Window, px};
use gpui_component::menu::PopupMenu;

/// A default-size item's height: `PopupMenu::render_item`'s 26 px. A label
/// has no height of its own and comes out shorter; counted as an item it
/// errs toward scrolling, which a menu that fits never shows.
pub const ITEM: f32 = 26.;
/// A separator: its 2 px bottom border and `my_0p5` above and below.
const SEPARATOR: f32 = 2. + 2. * 2.;
/// The items' box: `p_1` on every side.
const PADDING: f32 = 4.;
/// `gap_y_0p5` between two items.
const GAP: f32 = 2.;
/// gpui-component's cap with no `max_h`: never past 450 px.
const MOST: f32 = 450.;

/// What a menu holds, as [`fit`] measures it. Labels count as items; a
/// separator left last is not drawn and is not counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rows {
    /// Items and labels.
    pub items: usize,
    /// Separators between them.
    pub separators: usize,
    /// Whole pixels past [`ITEM`] that taller items take, a two-line
    /// choice say, summed.
    pub extra: u32,
}

impl Rows {
    /// The items' box's height, padding included.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "a menu holds far fewer than 2^24 rows"
    )]
    pub fn height(self) -> f32 {
        let rows = self.items + self.separators;
        let gaps = rows.saturating_sub(1);
        2. * PADDING
            + self.items as f32 * ITEM
            + self.separators as f32 * SEPARATOR
            + gaps as f32 * GAP
            + self.extra as f32
    }

    /// Whether these rows outgrow `cap`, so the menu must scroll.
    #[must_use]
    pub fn overflow(self, cap: f32) -> bool {
        self.height() > cap
    }
}

/// gpui-component's cap on a scrolling menu in `window`: half its height,
/// at most 450 px.
#[must_use]
pub fn cap(window: &Window) -> Pixels {
    (window.window_bounds().get_bounds().size.height * 0.5).min(px(MOST))
}

/// `menu`, scrolling under [`cap`] only when `rows` outgrow it.
#[must_use]
pub fn fit(menu: PopupMenu, rows: Rows, window: &Window) -> PopupMenu {
    let cap = cap(window);
    menu.scrollable(rows.overflow(f32::from(cap)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many items fill `cap` exactly, with no separator.
    fn filling(cap: f32) -> usize {
        (0..10_000)
            .take_while(|&n| {
                !Rows {
                    items: n + 1,
                    separators: 0,
                    ..Rows::default()
                }
                .overflow(cap)
            })
            .count()
    }

    #[test]
    fn a_menu_that_fits_does_not_scroll_and_one_more_item_does() {
        let cap = 450.;
        let fits = filling(cap);
        assert!(
            !Rows {
                items: fits,
                separators: 0,
                ..Rows::default()
            }
            .overflow(cap)
        );
        assert!(
            Rows {
                items: fits + 1,
                separators: 0,
                ..Rows::default()
            }
            .overflow(cap)
        );
    }

    #[test]
    fn height_counts_padding_items_separators_and_gaps() {
        // 4 + 26 + 2 + 6 + 2 + 26 + 4
        assert!(
            (Rows {
                items: 2,
                separators: 1,
                ..Rows::default()
            }
            .height()
                - 70.)
                .abs()
                < f32::EPSILON
        );
        assert!((Rows::default().height() - 8.).abs() < f32::EPSILON);
    }

    #[test]
    fn a_separator_can_tip_a_full_menu_into_scrolling() {
        // 15 items: 8 + 390 + 28 = 426; a separator adds 8 more, 434.
        let cap = 430.;
        assert!(
            !Rows {
                items: 15,
                separators: 0,
                ..Rows::default()
            }
            .overflow(cap)
        );
        assert!(
            Rows {
                items: 15,
                separators: 1,
                ..Rows::default()
            }
            .overflow(cap)
        );
    }
}
