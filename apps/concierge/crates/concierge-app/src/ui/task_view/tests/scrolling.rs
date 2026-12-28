//! The history scrolled by the wheel or a trackpad reaches the same end as
//! Jump to latest, under the line that says Claude is at work, and the jump
//! button goes once it is there. New rows keep a history at its end there,
//! and leave one scrolled up where it was.

use std::time::Duration;

use concierge_client::{Author, TaskStatus, Update};
use gpui::{
    Bounds, Entity, Modifiers, Pixels, PlatformInput, ScrollDelta, ScrollEvent, TestAppContext,
    TouchPhase, VisualTestContext, point, px, size,
};
use gpui_component::message_scroller::MessageScrollerState;

use super::rail::turns;
use super::{Kept, attach, draw, said, shown, task_view};
use crate::model::rows::Row;
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::task_view::TaskView;

/// Turns the wheel over the history by `dy` pixels: up when positive.
fn wheel(dy: f32, cx: &mut VisualTestContext) {
    let over = point(px(500.), px(300.));
    cx.simulate_mouse_move(over, None, Modifiers::none());
    cx.simulate_event(ScrollEvent {
        position: over,
        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    draw(cx);
}

/// Whether the history shows Jump to latest.
fn jump_shown(view: &Entity<TaskView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, cx| view.rows.read(cx).is_scrolled_up())
}

/// Where the history's last row was drawn, if it was.
fn last_row(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.debug_bounds("history-last")
}

/// Where the last row sits once Jump to latest took the history down.
fn latest(view: &Entity<TaskView>, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let rows = view.read_with(cx, |view, _| view.rows.clone());
    rows.update(cx, MessageScrollerState::scroll_to_end);
    draw(cx);
    last_row(cx)
}

/// A Working Task three windows long, open at its end.
fn working(
    cx: &mut TestAppContext,
) -> (
    Entity<TaskView>,
    Entity<TaskModel>,
    &mut VisualTestContext,
    Kept,
) {
    let (view, model, cx, kept) = task_view(cx);
    cx.simulate_resize(size(px(1000.), px(800.)));
    attach(&model, turns(3), TaskStatus::Working, cx);
    draw(cx);
    assert_eq!(shown(&view, cx).last(), Some(&Row::Working));
    assert!(!jump_shown(&view, cx), "opens at the end");
    (view, model, cx, kept)
}

/// Claude's message `sequence` arrives: `model` receives it, and `cx` redraws
/// the view.
fn says(model: &Entity<TaskModel>, sequence: u64, cx: &mut VisualTestContext) {
    let says = said(
        sequence,
        Author::Claude,
        &format!("Step {sequence} done.\n\nOn to the next."),
        None,
    );
    model.update(cx, |model, cx| {
        model.receive(TaskFeed::Update(Update::Entry { entry: says }), cx);
    });
    draw(cx);
}

#[gpui::test]
fn the_wheel_in_small_steps_comes_to_the_end_jump_to_latest_reaches(cx: &mut TestAppContext) {
    let (view, _model, cx, _kept) = working(cx);
    let end = latest(&view, cx);
    assert!(end.is_some());
    for _ in 0..10 {
        wheel(120., cx);
    }
    assert!(jump_shown(&view, cx), "the wheel left the end");

    // Back down in a trackpad's small steps, well past the end.
    for _ in 0..60 {
        wheel(-37., cx);
    }
    assert_eq!(last_row(cx), end);
    assert!(!jump_shown(&view, cx));
}

#[gpui::test]
fn one_long_flick_comes_to_the_end_jump_to_latest_reaches(cx: &mut TestAppContext) {
    let (view, _model, cx, _kept) = working(cx);
    let end = latest(&view, cx);
    assert!(end.is_some());
    wheel(1200., cx);
    assert!(jump_shown(&view, cx), "the wheel left the end");

    wheel(-5000., cx);
    assert_eq!(last_row(cx), end);
    assert!(!jump_shown(&view, cx));
}

#[gpui::test]
fn at_the_end_new_rows_keep_the_history_there_and_scrolled_up_they_dont(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = working(cx);
    wheel(1200., cx);
    wheel(-5000., cx);
    says(&model, 100, cx);
    says(&model, 101, cx);
    assert!(!jump_shown(&view, cx), "still at the end");
    let pinned = last_row(cx);
    assert!(pinned.is_some());
    assert_eq!(latest(&view, cx), pinned);

    wheel(1200., cx);
    says(&model, 102, cx);
    assert!(jump_shown(&view, cx), "left where the user was");
    assert_eq!(last_row(cx), None, "the new row stays out of view");
}

#[gpui::test]
fn a_language_change_lays_the_rows_out_again_where_the_user_was(cx: &mut TestAppContext) {
    let (view, _model, cx, _kept) = working(cx);
    for _ in 0..10 {
        wheel(120., cx);
    }
    assert!(jump_shown(&view, cx), "the wheel left the end");

    cx.update(|_, cx| ensemblr_ui::language::changed(cx));
    draw(cx);

    assert!(
        jump_shown(&view, cx),
        "the rows were measured again without taking the history to its end"
    );
}

#[gpui::test]
fn a_history_read_again_forgets_the_copied_mark_and_the_pointed_message(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    let history = vec![said(1, Author::User, "Hello", None)];
    attach(&model, history.clone(), TaskStatus::Idle, cx);
    view.update(cx, |view, _| {
        view.copied = Some(0);
        view.pointed.set(Some(0));
    });
    attach(&model, history, TaskStatus::Idle, cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.copied, None);
        assert_eq!(view.pointed.get(), None);
    });
}

/// A fling up through a long history moves the history's layer in far more
/// frames than it paints it again.
///
/// Motion is reduced: the bounce and the fade run on the wall clock, which
/// makes the counts differ from run to run. So does the hover gpui-fast holds
/// still for 100 ms after a wheel event, so each turn is a swipe with the
/// fingers down, which holds it until they lift.
///
/// Each turn of the wheel is drawn at most once, since a second frame with no
/// scroll in it ends the run of scrolled frames gpui-fast moves a layer for.
#[gpui::test]
fn a_fling_moves_the_rows_it_drew_rather_than_painting_them_again(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.simulate_resize(size(px(1000.), px(800.)));
    attach(&model, turns(40), TaskStatus::Idle, cx);
    draw(cx);
    wheel(800., cx);
    cx.executor().advance_clock(Duration::from_secs(1));
    draw(cx);
    cx.update(|window, _| window.reset_layout_stats());
    for _ in 0..60 {
        let before = cx.update(|window, _| window.layout_stats().frames);
        cx.update(|window, cx| {
            window.dispatch_event(
                PlatformInput::Scroll(ScrollEvent {
                    position: point(px(500.), px(300.)),
                    delta: ScrollDelta::Pixels(point(px(0.), px(80.))),
                    touch_phase: TouchPhase::Started,
                    ..Default::default()
                }),
                cx,
            );
        });
        cx.run_until_parked();
        if cx.update(|window, _| window.layout_stats().frames) == before {
            cx.update(|window, cx| {
                let _drawn = window.draw(cx);
            });
        }
    }
    let stats = cx.update(|window, _| window.layout_stats());
    let (composited, repainted) = (stats.layer_frames_composited, stats.layer_frames_repainted);

    assert!(
        composited > 2 * repainted,
        "{composited} frames composited, {repainted} repainted"
    );
}
