//! How Claude's Markdown is drawn wherever it shows: the Task's history,
//! the answer still streaming in, the Quick panel and a Question's preview.
//!
//! Tables are the reason this exists. gpui-base's default table layout
//! sizes its columns by how many characters they hold and squeezes them to
//! the frame, so a column of short names wraps them mid-word and the last
//! column is clipped at the frame's edge. Its scroll layout, which a table
//! style with `overflow_x: scroll` turns on, measures each column's text
//! instead: a column takes its widest cell when there is room, shrinks and
//! wraps between words down to a floor when there isn't, and below the
//! floors the table scrolls sideways inside its own box. A column whose
//! widest cell fits in 160 px never shrinks at all, and a wider one stops at
//! half its widest cell, between 160 and 480 px. Only a single word wider
//! than that floor is ever broken. `docs/gpui.md` has the details.

use gpui::{Overflow, StyleRefinement};
use gpui_component::text::TextViewStyle;

/// The style every `TextView` of Claude's text starts from.
pub(crate) fn style() -> TextViewStyle {
    TextViewStyle::default().table(scrolling(StyleRefinement::default()))
}

/// `table`, the style of a table's box, with the box scrolling sideways
/// when the table's columns don't fit.
pub(crate) fn scrolling(mut table: StyleRefinement) -> StyleRefinement {
    table.overflow.x = Some(Overflow::Scroll);
    table
}

#[cfg(test)]
mod tests {
    use gpui::{Overflow, StyleRefinement, Styled as _, transparent_black};

    use super::{scrolling, style};

    #[test]
    fn tables_scroll_sideways_instead_of_squeezing_their_columns() {
        assert_eq!(style().table.overflow.x, Some(Overflow::Scroll));
    }

    #[test]
    fn a_scrolling_table_keeps_the_rest_of_its_style() {
        let table = scrolling(StyleRefinement::default().bg(transparent_black()));
        assert_eq!(table.overflow.x, Some(Overflow::Scroll));
        assert_eq!(
            table.background,
            StyleRefinement::default()
                .bg(transparent_black())
                .background
        );
    }
}
