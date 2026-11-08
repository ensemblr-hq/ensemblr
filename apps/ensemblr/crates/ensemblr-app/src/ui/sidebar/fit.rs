//! Whether a Workspace's name fits its row's one line. A name that would
//! be cut takes both of the row's lines instead, and its status moves to
//! the name's tooltip, so the row keeps its height and never shows a cut
//! name over a fragment of the agent's words.

use ensemblr_ui::type_ramp::BODY;
use gpui::{App, FontWeight, px};
use gpui_component::ActiveTheme as _;

use super::rows::{GUTTER, SLOT};

/// The room a name has on its line in a sidebar `width` wide: the list's
/// inset and the row's on each side, the mark's slot and the gap after it,
/// and the pin and menu's gutter, which both lines leave.
pub(super) fn room(width: f32) -> f32 {
    width - 2. * super::ROW_INSET - 2. * ensemblr_ui::nav_row::INSET - SLOT - GAP - GUTTER
}

/// The gap between the mark and the name, `gap_2`.
const GAP: f32 = 8.;

/// What an unread name's dot takes from its line: the dot and its gap.
pub(super) const DOT_ROOM: f32 = ensemblr_ui::tab_strip::UNREAD_DOT + GAP;

/// Whether `name`, in the UI face at `weight`, fits in `room` px on one
/// line. It sums the glyphs' advances, without kerning, which only ever
/// lengthens a line by a hair: a name right at the edge counts as cut.
pub(super) fn fits(name: &str, weight: FontWeight, room: f32, cx: &App) -> bool {
    let mut font = gpui::font(cx.theme().font_family.clone());
    font.weight = weight;
    let text = cx.text_system();
    let id = text.resolve_font(&font);
    let size = px(BODY.size);
    let mut width = 0.;
    for ch in name.chars() {
        width += text
            .advance(id, size, ch)
            .map_or(BODY.size * 0.6, |advance| f32::from(advance.width));
        if width > room {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::room;

    #[test]
    fn a_name_has_the_row_less_its_insets_mark_and_actions() {
        // 300 less the list's and the row's insets, the mark and its gap,
        // and the pin and menu with the gap between them.
        assert!((room(300.) - (300. - 16. - 16. - 14. - 8. - 60.)).abs() < f32::EPSILON);
    }
}
