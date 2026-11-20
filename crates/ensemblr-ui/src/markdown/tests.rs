use gpui::base::{Root, TextSelection};
use gpui::{
    AppContext as _, Context, IntoElement, Modifiers, MouseButton, ParentElement as _, Pixels,
    Point, Render, StyleRefinement, Styled as _, TestAppContext, VisualTestContext, Window, div,
    point, px,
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

/// The room a code box keeps at its top for its header.
const HEADER_ROOM: f32 = crate::space::TIGHT + crate::parts::DENSE_CONTROL;

/// A code box of `line`'s height as gpui-base 0.7 drew it, with the room
/// for its header and its hidden overflow, `padding` around the code.
fn today_box(
    line: f32,
    padding: impl FnOnce(StyleRefinement) -> StyleRefinement,
) -> StyleRefinement {
    padding(StyleRefinement::default())
        .border_0()
        .line_height(px(line))
        .pt(px(HEADER_ROOM))
        .overflow_hidden()
}

/// The sizes `style` gives h1 to h6.
fn heading_sizes(style: &gpui_component::text::TextViewStyle) -> [f32; 6] {
    let size = style.heading_font_size.as_ref().unwrap();
    [1, 2, 3, 4, 5, 6].map(|level| f32::from(size(level, px(14.))))
}

/// What Appearance never set, so the process starts as Concierge's look.
fn plain_app(cx: &mut TestAppContext) {
    cx.update(|cx| crate::theme::init_with(crate::theme::Look::Ensemblr, cx));
}

#[gpui::test]
fn the_default_look_styles_are_todays(cx: &mut TestAppContext) {
    use crate::type_ramp::{BODY, READING};
    plain_app(cx);
    let answer = super::answer_style(READING);
    assert_eq!(answer.paragraph_gap, gpui::rems(1.));
    assert_eq!(&answer.code_block, &today_box(24., StyleRefinement::p_3));
    assert_eq!(
        &super::answer_style(BODY).code_block,
        &today_box(20., StyleRefinement::p_3)
    );
    assert_eq!(heading_sizes(&answer), [20., 20., 15., 15., 15., 15.]);
    let titled = super::titled_style();
    assert_eq!(&titled.code_block, &today_box(24., StyleRefinement::p_3));
    assert_eq!(
        &super::text_style(READING).code_block,
        &StyleRefinement::default()
            .p_3()
            .border_0()
            .line_height(px(24.))
    );
    assert_eq!(super::inline_code(), StyleRefinement::default().px(px(2.)));
}

#[gpui::test]
fn the_code_surface_reaches_the_boxes_of_answers_and_titled_text(cx: &mut TestAppContext) {
    use crate::type_ramp::READING;
    plain_app(cx);
    let (background, ink) = (gpui::hsla(0.6, 0.4, 0.2, 1.), gpui::hsla(0.1, 0.5, 0.9, 1.));
    crate::theme::set_code_surface(Some((background, ink)));
    let on_surface = today_box(24., StyleRefinement::p_3)
        .bg(background)
        .text_color(ink)
        .border_1();
    assert_eq!(&super::answer_style(READING).code_block, &on_surface);
    assert_eq!(&super::titled_style().code_block, &on_surface);
    // The panes and the plain text keep the text style's.
    for plain in [super::text_style(READING), super::pane_style(READING)] {
        assert_eq!(
            &plain.code_block,
            &StyleRefinement::default()
                .p_3()
                .border_0()
                .line_height(px(24.))
        );
    }
    crate::theme::set_code_surface(None);
    assert_eq!(
        &super::answer_style(READING).code_block,
        &today_box(24., StyleRefinement::p_3)
    );
}

/// The Plan card keeps the Answer's code box and overrides only its headings.
#[gpui::test]
fn a_plan_cards_style_carries_the_code_surface(cx: &mut TestAppContext) {
    use crate::type_ramp::READING;
    plain_app(cx);
    let (background, ink) = (gpui::hsla(0.6, 0.4, 0.2, 1.), gpui::hsla(0.1, 0.5, 0.9, 1.));
    crate::theme::set_code_surface(Some((background, ink)));
    let card = super::answer_style(READING).heading_font_size(|_, _| px(READING.size));
    assert_eq!(
        &card.code_block,
        &today_box(24., StyleRefinement::p_3)
            .bg(background)
            .text_color(ink)
            .border_1()
    );
    crate::theme::set_code_surface(None);
}

#[gpui::test]
fn turning_ligatures_off_reaches_code_boxes_and_inline_code(cx: &mut TestAppContext) {
    use crate::type_ramp::READING;
    plain_app(cx);
    let off = gpui::FontFeatures(std::sync::Arc::new(vec![
        ("calt".into(), 0),
        ("liga".into(), 0),
    ]));
    let box_of = |line: f32| {
        StyleRefinement::default()
            .p_3()
            .border_0()
            .line_height(px(line))
    };
    cx.update(|cx| crate::theme::set_code_font(None, false, cx));
    assert_eq!(
        super::code_box(READING),
        box_of(24.).font_features(off.clone())
    );
    assert_eq!(
        super::inline_code(),
        StyleRefinement::default()
            .px(px(2.))
            .font_features(off.clone())
    );
    // Every style built on them carries it, density and surface apart.
    let features = |style: &gpui_component::text::TextViewStyle| style.code_block.clone();
    assert_eq!(
        features(&super::text_style(READING)),
        box_of(24.).font_features(off.clone())
    );
    assert_eq!(
        features(&super::pane_style(READING)),
        box_of(24.).font_features(off.clone())
    );
    assert_eq!(
        features(&super::answer_style(READING)),
        today_box(24., StyleRefinement::p_3).font_features(off)
    );
    cx.update(|cx| crate::theme::set_code_font(None, true, cx));
    assert_eq!(super::code_box(READING), box_of(24.));
    assert_eq!(super::inline_code(), StyleRefinement::default().px(px(2.)));
}

#[gpui::test]
fn density_reaches_the_timeline_styles_only(cx: &mut TestAppContext) {
    use crate::theme::Density;
    use crate::type_ramp::{HEADING, READING, SECTION, TITLE};
    plain_app(cx);
    let plain_text = || {
        (
            super::text_style(READING).paragraph_gap,
            super::pane_style(READING).paragraph_gap,
            super::titled_style().paragraph_gap,
        )
    };
    let before = plain_text();

    cx.update(|cx| crate::theme::set_density(Density::Compact, cx));
    let compact = super::answer_style(READING);
    assert_eq!(compact.paragraph_gap, gpui::rems(0.5));
    assert_eq!(&compact.code_block, &today_box(20., StyleRefinement::p_2));
    assert_eq!(
        heading_sizes(&compact),
        [
            SECTION.size,
            SECTION.size,
            HEADING.size,
            HEADING.size,
            HEADING.size,
            HEADING.size
        ]
    );
    assert_eq!(
        plain_text(),
        before,
        "text_style, pane_style and titled_style keep their own"
    );

    cx.update(|cx| crate::theme::set_density(Density::Prose, cx));
    let prose = super::answer_style(READING);
    assert_eq!(prose.paragraph_gap, gpui::rems(1.5));
    assert_eq!(&prose.code_block, &today_box(24., StyleRefinement::p_3));
    assert_eq!(
        heading_sizes(&prose),
        [
            TITLE.size,
            TITLE.size,
            HEADING.size,
            HEADING.size,
            HEADING.size,
            HEADING.size
        ]
    );
    assert_eq!(plain_text(), before);

    cx.update(|cx| crate::theme::set_density(Density::Default, cx));
    assert_eq!(super::answer_style(READING).paragraph_gap, gpui::rems(1.));
}

/// A header 2,000 columns wide over 2,000 one-cell rows: drawn as a table,
/// four million cells from 16 KB of source.
#[gpui::test]
fn a_table_far_wider_than_its_rows_shows_as_its_source(cx: &mut TestAppContext) {
    let markdown = format!(
        "{}|\n{}|\n{}",
        "| a ".repeat(2_000),
        "| - ".repeat(2_000),
        "| x |\n".repeat(2_000)
    );
    let started = std::time::Instant::now();
    let shown = open(Box::leak(markdown.into_boxed_str()), cx);
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
    assert!(shown.debug_bounds("table-0").is_none(), "no table is built");
}

#[gpui::test]
fn a_table_within_the_cap_draws_as_a_table(cx: &mut TestAppContext) {
    let shown = open("| a | b |\n| - | - |\n| x | y |\n", cx);
    assert!(shown.debug_bounds("table-0").is_some());
}
