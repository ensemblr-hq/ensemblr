use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div, point, px, size,
};

use super::*;
use crate::timeline::READING_WIDTH;

fn prompts(rows: &[usize]) -> Vec<RailPrompt> {
    rows.iter()
        .map(|row| RailPrompt::new(*row, &format!("Prompt at {row}"), "The reply."))
        .collect()
}

#[test]
fn the_current_prompt_is_the_last_at_or_above_the_anchor() {
    let prompts = prompts(&[0, 4, 9]);
    assert_eq!(current(&prompts, None), None);
    assert_eq!(current(&prompts, Some(0)), Some(0));
    assert_eq!(current(&prompts, Some(3)), Some(0));
    assert_eq!(current(&prompts, Some(4)), Some(1));
    assert_eq!(current(&prompts, Some(8)), Some(1));
    assert_eq!(current(&prompts, Some(40)), Some(2));
    // Above the first prompt, a notice say, the first is current.
    assert_eq!(current(&self::prompts(&[2, 5]), Some(0)), Some(0));
    assert_eq!(current(&[], Some(3)), None);
}

#[test]
fn previous_goes_back_to_the_turns_prompt_then_to_the_one_before() {
    let prompts = prompts(&[0, 4, 9]);
    // At a prompt: the one before.
    assert_eq!(target(&prompts, Some(4), Step::Previous), Some(0));
    // Inside its turn: back to it.
    assert_eq!(target(&prompts, Some(6), Step::Previous), Some(1));
    assert_eq!(target(&prompts, Some(0), Step::Previous), None);
    assert_eq!(target(&prompts, None, Step::Previous), None);
}

#[test]
fn next_goes_to_the_prompt_after() {
    let prompts = prompts(&[2, 4, 9]);
    assert_eq!(target(&prompts, Some(4), Step::Next), Some(2));
    assert_eq!(target(&prompts, Some(6), Step::Next), Some(2));
    assert_eq!(target(&prompts, Some(9), Step::Next), None);
    // Above the first prompt, Next goes to it.
    assert_eq!(target(&prompts, Some(0), Step::Next), Some(0));
}

#[test]
fn prompts_the_list_has_not_loaded_tick_and_take_jumps_past_its_rows() {
    let prompts = [
        RailPrompt::at(Place::Above(3), "Older", ""),
        RailPrompt::at(Place::Above(8), "Old", ""),
        RailPrompt::new(4, "Loaded", ""),
        RailPrompt::at(Place::Below(90), "Newer", ""),
    ];
    // In the rows above the first loaded prompt: the turn of the last one
    // above them.
    assert_eq!(current(&prompts, Some(1)), Some(1));
    assert_eq!(target(&prompts, Some(1), Step::Previous), Some(1));
    assert_eq!(target(&prompts, Some(1), Step::Next), Some(2));
    // At the loaded prompt: Previous leaves the rows, and so does Next.
    assert_eq!(current(&prompts, Some(4)), Some(2));
    assert_eq!(target(&prompts, Some(4), Step::Previous), Some(1));
    assert_eq!(target(&prompts, Some(40), Step::Next), Some(3));
    assert_eq!(current(&prompts, Some(40)), Some(2));
}

#[test]
fn the_rail_shows_for_two_prompts_with_room_beside_the_column() {
    let roomy = READING_WIDTH + 4. * CLEARANCE;
    assert!(!shows(0, roomy));
    assert!(!shows(1, roomy));
    assert!(shows(2, roomy));
    assert!(shows(300, roomy));
    let least = READING_WIDTH + 2. * CLEARANCE;
    assert!(shows(2, least));
    assert!(!shows(2, least - 1.));
    assert!(!shows(2, 600.));
}

#[test]
fn wherever_the_rail_shows_it_stays_clear_of_the_reading_column() {
    let least = READING_WIDTH + 2. * CLEARANCE;
    for width in [least, 1000., 1440., 2560.] {
        assert!(shows(2, width), "no rail at {width}");
        let column = (width - READING_WIDTH) / 2.;
        assert!(
            column - (EDGE + RAIL_WIDTH) >= model::DOCK_GAP,
            "the rail crowds the column at {width}"
        );
    }
    // Any narrower and it would crowd the column: it doesn't show.
    assert!(!shows(2, least - 1.));
}

#[test]
fn few_prompts_all_fit_and_none_fades() {
    assert_eq!(slots(640.), 51);
    assert_eq!(span(3, Some(1), slots(640.)), 0..3);
    for index in 0..3 {
        assert!((strength(index, &(0..3), 3) - 1.).abs() < f32::EPSILON);
    }
}

#[test]
fn a_long_conversation_shows_the_ticks_around_the_current_one() {
    let slots = slots(640.);
    assert_eq!(span(300, Some(150), slots), 125..176);
    assert_eq!(span(300, Some(2), slots), 0..51);
    assert_eq!(span(300, Some(299), slots), 249..300);
    // Before anything was measured the list sits at its end.
    assert_eq!(span(300, None, slots), 249..300);
    assert_eq!(slots, span(300, Some(150), slots).len());
}

#[test]
fn a_cut_end_fades_and_a_whole_end_does_not() {
    let shown = 125..176;
    assert!(strength(125, &shown, 300) < strength(126, &shown, 300));
    assert!(strength(129, &shown, 300) < 1.);
    assert!((strength(130, &shown, 300) - 1.).abs() < f32::EPSILON);
    assert!(strength(175, &shown, 300) < 1.);
    // The first tick of the whole conversation doesn't fade.
    assert!((strength(0, &(0..51), 300) - 1.).abs() < f32::EPSILON);
    assert!(strength(50, &(0..51), 300) < 1.);
}

#[test]
fn the_ticks_beside_the_current_one_are_magnified_and_fall_off() {
    let (one, one_lift) = falloff(1).unwrap();
    let (two, two_lift) = falloff(2).unwrap();
    // Longer and brighter than at rest, less so two away, and never as
    // long as the current tick or the one under the pointer.
    assert!(one > two && two > 9.);
    assert!(one <= 12.);
    assert!(one_lift > two_lift && two_lift > 0.);
    assert_eq!(falloff(0), None);
    assert_eq!(falloff(3), None);
}

#[test]
fn a_preview_takes_the_first_line_and_the_reply_as_plain_text() {
    let prompt = RailPrompt::new(
        3,
        "\n  Sort the invoices  \nby month",
        "I found **four**\n\ninvoices.",
    );
    assert_eq!(prompt.title.as_ref(), "Sort the invoices");
    assert_eq!(prompt.reply.as_ref(), "I found four invoices.");
    let long = RailPrompt::new(0, "Hi", &"word ".repeat(200));
    assert!(long.reply.ends_with('…'));
    assert!(long.reply.chars().count() <= 401);
}

#[test]
fn the_probe_anchors_at_the_row_under_the_viewports_top() {
    let probe = Probe::default();
    assert_eq!(probe.anchor(), None);
    let bounds = |top: f32, height: f32| gpui::Bounds {
        origin: point(px(0.), px(top)),
        size: size(px(900.), px(height)),
    };
    probe.saw_viewport(bounds(100., 600.));
    probe.saw_row(3, bounds(-200., 280.));
    probe.saw_row(4, bounds(80., 100.));
    probe.saw_row(5, bounds(180., 100.));
    assert_eq!(probe.anchor(), Some(4));
    // A row that starts within the prompt's own room above it counts.
    probe.saw_viewport(bounds(100., 600.));
    probe.saw_row(5, bounds(120., 100.));
    probe.saw_row(6, bounds(220., 100.));
    assert_eq!(probe.anchor(), Some(5));
    assert_eq!(probe.size(), Some((900., 600.)));
}

/// Rows 100 px tall, a prompt every third, scrolled by `offset` under a
/// rail.
struct History {
    rail: Entity<Rail>,
    rows: usize,
    offset: Rc<Cell<f32>>,
}

const ROW: f32 = 100.;

impl Render for History {
    /// The history at its scroll offset, with the rail beside it; `cx`
    /// reads the rail.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let probe = self.rail.read(cx).probe();
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .child(probe.viewport())
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(-self.offset.get()))
                    .flex()
                    .flex_col()
                    .children((0..self.rows).map(|row| {
                        probe.row(
                            row,
                            div()
                                .flex_none()
                                .h(px(ROW))
                                .w_full()
                                .child(format!("row {row}")),
                        )
                    })),
            )
            .child(watch(&self.rail))
            .child(self.rail.clone())
    }
}

fn history(
    rows: usize,
    width: f32,
    cx: &mut TestAppContext,
) -> (Entity<Rail>, Rc<Cell<f32>>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    let offset = Rc::new(Cell::new(0.));
    let jumped = offset.clone();
    let mut rail = None;
    let (_, cx) = cx.add_window_view(|_, cx| {
        let this = cx.new(|_| {
            Rail::new(move |place, window, _| {
                let Place::Row(row) = place else {
                    panic!("every prompt of this history is loaded")
                };
                jumped.set(f32::from(u16::try_from(row).unwrap()) * ROW);
                window.refresh();
            })
        });
        rail = Some(this.clone());
        History {
            rail: this,
            rows,
            offset: offset.clone(),
        }
    });
    let rail = rail.unwrap();
    let every_third = (0..rows).step_by(3).collect::<Vec<_>>();
    rail.update(cx, |rail, cx| rail.set_prompts(prompts(&every_third), cx));
    cx.simulate_resize(size(px(width), px(640.)));
    cx.run_until_parked();
    (rail, offset, cx)
}

#[gpui::test]
fn scrolling_within_one_prompts_answer_leaves_the_rail_alone(cx: &mut TestAppContext) {
    let (rail, offset, cx) = history(30, 1200., cx);
    let notified = Rc::new(Cell::new(0));
    let seen = notified.clone();
    let _watch = cx.update(|_, cx| cx.observe(&rail, move |_, _| seen.set(seen.get() + 1)));
    let scroll = |row: f32, cx: &mut VisualTestContext| {
        offset.set(row * ROW);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    };

    scroll(1., cx);
    scroll(2., cx);
    assert_eq!(notified.get(), 0, "the top row is under the same prompt");

    scroll(4., cx);
    assert_eq!(notified.get(), 1, "the next prompt is at the top");
}

#[gpui::test]
fn the_current_tick_follows_the_scroll(cx: &mut TestAppContext) {
    let (rail, offset, cx) = history(30, 1200., cx);
    assert_eq!(rail.read_with(cx, |rail, _| rail.current()), Some(0));
    offset.set(4. * ROW);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(rail.read_with(cx, |rail, _| rail.current()), Some(1));
    offset.set(9. * ROW);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(rail.read_with(cx, |rail, _| rail.current()), Some(3));
}

#[gpui::test]
fn jumps_scroll_to_the_prompt_before_and_after(cx: &mut TestAppContext) {
    let (rail, offset, cx) = history(30, 1200., cx);
    let jump = |step, cx: &mut VisualTestContext| {
        let landed =
            cx.update(|window, cx| rail.update(cx, |rail, cx| rail.jump(step, window, cx)));
        cx.run_until_parked();
        landed
    };
    assert!(jump(Step::Next, cx));
    assert!((offset.get() - 3. * ROW).abs() < f32::EPSILON);
    assert!(jump(Step::Next, cx));
    assert!((offset.get() - 6. * ROW).abs() < f32::EPSILON);
    assert!(jump(Step::Previous, cx));
    assert!((offset.get() - 3. * ROW).abs() < f32::EPSILON);
    assert!(jump(Step::Previous, cx));
    assert!(!jump(Step::Previous, cx));
    // The card of the prompt a jump landed on shows for a moment.
    assert!(jump(Step::Next, cx));
    assert!(cx.debug_bounds("rail-card").is_some());
    cx.executor().advance_clock(PREVIEW_FOR);
    cx.run_until_parked();
    assert!(cx.debug_bounds("rail-card").is_none());
}

#[gpui::test]
fn clicking_a_tick_jumps_to_its_prompt(cx: &mut TestAppContext) {
    let (_rail, offset, cx) = history(30, 1200., cx);
    let tick = cx.debug_bounds("rail-tick-4").unwrap();
    cx.simulate_click(tick.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert!((offset.get() - 12. * ROW).abs() < f32::EPSILON);
}

#[gpui::test]
fn hovering_a_tick_shows_its_card(cx: &mut TestAppContext) {
    let (_rail, _offset, cx) = history(30, 1200., cx);
    assert!(cx.debug_bounds("rail-card").is_none());
    let tick = cx.debug_bounds("rail-tick-2").unwrap();
    cx.simulate_mouse_move(tick.center(), None, gpui::Modifiers::default());
    cx.run_until_parked();
    let card = cx.debug_bounds("rail-card").unwrap();
    assert!(card.origin.x > tick.origin.x + tick.size.width);
}

#[gpui::test]
fn one_prompt_draws_no_rail(cx: &mut TestAppContext) {
    let (_rail, _offset, cx) = history(3, 1200., cx);
    assert!(cx.debug_bounds("timeline-rail").is_none());
}

#[gpui::test]
fn a_narrow_window_draws_no_rail(cx: &mut TestAppContext) {
    let (rail, _offset, cx) = history(30, 760., cx);
    assert!(cx.debug_bounds("timeline-rail").is_none());
    assert!(!rail.read_with(cx, |rail, _| rail.showing()));
    cx.simulate_resize(size(px(1200.), px(640.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("timeline-rail").is_some());
}

#[gpui::test]
fn the_ticks_show_at_rest_against_the_left_edge(cx: &mut TestAppContext) {
    let (rail, _offset, cx) = history(30, 1200., cx);
    // Nothing woke it, and its ticks are there all the same.
    assert!(!rail.read_with(cx, |rail, _| rail.lit()));
    let strip = cx.debug_bounds("timeline-rail").unwrap();
    assert_eq!(strip.origin.x, px(EDGE));
    let tick = cx.debug_bounds("rail-tick-0").unwrap();
    assert_eq!(tick.origin.x, px(EDGE));
    // The ticks centre in the strip.
    let last = cx.debug_bounds("rail-tick-9").unwrap();
    let above = tick.origin.y - strip.origin.y;
    let below = strip.origin.y + strip.size.height - (last.origin.y + last.size.height);
    assert!(f32::from(above - below).abs() <= 1., "{above:?} {below:?}");
}

#[gpui::test]
fn the_ticks_lift_while_the_pointer_is_on_the_strip(cx: &mut TestAppContext) {
    let (rail, _offset, cx) = history(30, 1200., cx);
    let strip = cx.debug_bounds("timeline-rail").unwrap();
    // The strip's top, above the ticks: the whole strip wakes it.
    let top = point(strip.center().x, strip.origin.y + px(2.));
    cx.simulate_mouse_move(top, None, gpui::Modifiers::default());
    cx.run_until_parked();
    assert!(rail.read_with(cx, |rail, _| rail.lit()));
    cx.simulate_mouse_move(point(px(1100.), px(300.)), None, gpui::Modifiers::default());
    cx.run_until_parked();
    assert!(!rail.read_with(cx, |rail, _| rail.lit()));
    assert!(cx.debug_bounds("rail-tick-0").is_some());
}

#[gpui::test]
fn a_jump_from_the_keyboard_lifts_the_rail_for_a_moment(cx: &mut TestAppContext) {
    let (rail, _offset, cx) = history(30, 1200., cx);
    cx.update(|window, cx| rail.update(cx, |rail, cx| rail.jump(Step::Next, window, cx)));
    cx.run_until_parked();
    assert!(rail.read_with(cx, |rail, _| rail.lit()));
    cx.executor().advance_clock(PREVIEW_FOR);
    cx.run_until_parked();
    assert!(!rail.read_with(cx, |rail, _| rail.lit()));
}
