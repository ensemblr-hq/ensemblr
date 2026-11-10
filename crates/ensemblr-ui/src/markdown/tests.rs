use gpui::base::{Root, TextSelection};
use gpui::{
    AppContext as _, Context, IntoElement, Modifiers, MouseButton, ParentElement as _, Pixels,
    Point, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, point, px,
};
use gpui_component::text::TextView;

use super::Answer as AnswerPlugin;

/// Claude's text, a table in it, drawn wide enough for every cell.
struct Answer(&'static str);

impl Render for Answer {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div().size_full().child(
            TextView::markdown("answer", self.0)
                .selectable(true)
                .plugin(AnswerPlugin),
        )
    }
}

/// Opens a window showing `markdown`, drawn until its tables know their
/// width.
fn open<'a>(markdown: &'static str, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Answer(markdown));
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    draw(cx);
    cx.run_until_parked();
    draw(cx);
    cx
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// Drags from `from` to `to` and returns what the window has selected. The
/// pointer gets to `from` first, as a mouse's does, so the window knows what
/// is under it when it presses.
fn drag(from: Point<Pixels>, to: Point<Pixels>, cx: &mut VisualTestContext) -> String {
    cx.simulate_mouse_move(from, None, Modifiers::default());
    draw(cx);
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    draw(cx);
    cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
    draw(cx);
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    draw(cx);
    cx.run_until_parked();
    cx.update(TextSelection::selected_text)
}

const TABLE: &str = "| Name | Tone |\n| --- | --- |\n| Servan | Warm |\n| Heinzel | Playful |";

const AROUND: &str = "Before the table.\n\n\
| Name | Tone |\n| --- | --- |\n| Servan | Warm |\n| Heinzel | Playful |\n\n\
After the table.";

/// How far a table's box sits below where the table starts: nothing, as
/// "Copy table" floats above it.
const STRIP: f32 = 0.;

/// The middle of a table's first row, from the top of its box.
const FIRST_ROW: f32 = 12. + STRIP;

/// A point in the header's first cell, and one in the first cell of the
/// second row, in [`AROUND`], under its first paragraph and a 1 rem gap.
const IN_HEADER: (f32, f32) = (40., 54. + STRIP);
const IN_ROW: (f32, f32) = (40., 84. + STRIP);

/// Past the end of everything, nearer the table's last row than the last
/// line of text.
const PAST_THE_END: (f32, f32) = (600., 400.);

fn at((x, y): (f32, f32)) -> Point<Pixels> {
    point(px(x), px(y))
}

#[gpui::test]
fn a_drag_inside_a_cell_selects_part_of_it(cx: &mut TestAppContext) {
    let cx = open(TABLE, cx);
    let selected = drag(at((10., FIRST_ROW)), at((40., FIRST_ROW)), cx);
    assert_eq!(selected.trim_end(), "Nam");
}

#[gpui::test]
fn a_drag_from_cell_to_cell_carries_on_in_reading_order(cx: &mut TestAppContext) {
    let cx = open(TABLE, cx);
    let selected = drag(at((10., FIRST_ROW)), at((40., 60. + STRIP)), cx);
    assert_eq!(selected.trim_end(), "Name\n\nTone\n\nSer");
}

#[gpui::test]
fn a_drag_over_the_table_copies_it_whole_and_in_order(cx: &mut TestAppContext) {
    let cx = open(AROUND, cx);
    let selected = drag(at((1., 5.)), at(PAST_THE_END), cx);
    assert_eq!(
        selected.trim_end(),
        "Before the table.\nName\tTone\nServan\tWarm\nHeinzel\tPlayful\nAfter the table."
    );
}

/// gpui-base 0.9 takes a block a plugin draws whole once a selection
/// crosses into it, as a drag over the table does.
#[gpui::test]
fn a_drag_from_the_text_into_a_cell_takes_the_whole_table(cx: &mut TestAppContext) {
    let cx = open(AROUND, cx);
    let selected = drag(at((1., 5.)), at(IN_ROW), cx);
    assert_eq!(
        selected.trim_end(),
        "Before the table.\nName\tTone\nServan\tWarm\nHeinzel\tPlayful"
    );
}

/// The cells leave selections as the pointer leaves the table, and
/// gpui-base 0.9 drops a selection once the view holding one of its ends
/// stops taking part.
#[gpui::test]
fn a_drag_from_a_cell_out_of_the_table_selects_nothing(cx: &mut TestAppContext) {
    let cx = open(AROUND, cx);
    assert_eq!(drag(at(IN_HEADER), at(PAST_THE_END), cx), "");
    assert_eq!(drag(at(IN_ROW), at((1., 5.)), cx), "");
}

#[gpui::test]
fn a_table_the_pointer_rested_on_stays_out_of_a_selection_around_it(cx: &mut TestAppContext) {
    let cx = open(AROUND, cx);
    // Over a cell, then away, as on the way to the text above.
    for to in [at(IN_ROW), at((1., 5.))] {
        cx.simulate_mouse_move(to, None, Modifiers::default());
        draw(cx);
    }
    let selected = drag(at((1., 5.)), at(PAST_THE_END), cx);
    assert_eq!(
        selected.trim_end(),
        "Before the table.\nName\tTone\nServan\tWarm\nHeinzel\tPlayful\nAfter the table."
    );
}

/// Cells that start like blocks, and a code span with the table's pipe
/// escape in it.
const BLOCKY: &str =
    "| Foo | - |\n| --- | --- |\n| # of users | 1. |\n| > 5 ms | `a \\| b` |\n| * note | <br> |";

/// The rows of [`BLOCKY`] are this far apart, the first at [`IN_HEADER`]'s
/// height.
const ROW_HEIGHT: f32 = 36.;

#[gpui::test]
fn a_cell_that_starts_like_a_block_is_text_in_the_cell(cx: &mut TestAppContext) {
    let cx = open(BLOCKY, cx);
    // Drawn as blocks, each would leave its marker out of the selection.
    for (row, text) in [(1., "# of"), (2., "> 5"), (3., "* no")] {
        let y = FIRST_ROW + ROW_HEIGHT * row;
        let selected = drag(at((10., y)), at((46., y)), cx);
        assert_eq!(selected.trim_end(), text, "row {row}");
    }
}

#[test]
fn under_a_title_every_heading_sits_a_step_below_it() {
    use crate::type_ramp::{HEADING, TITLE};
    assert!((1..=6).all(|level| super::heading_size(true, level) < TITLE.size));
    assert!((super::heading_size(true, 1) - HEADING.size).abs() < f32::EPSILON);
    assert!((super::heading_size(false, 1) - TITLE.size).abs() < f32::EPSILON);
}
