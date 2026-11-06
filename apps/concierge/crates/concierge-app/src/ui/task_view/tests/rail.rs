//! The history's rail: a tick per prompt beside the history, the current
//! one following the scroll, and the jumps between prompts.

use concierge_client::{Author, Entry, EntryKind, TaskStatus};
use ensemblr_ui::timeline::rail::Step;
use gpui::{TestAppContext, VisualTestContext, px, size};

use super::{attach, draw, entry, task_view};
use crate::ui::task_view::TaskView;

/// `turns` turns, each a prompt and an answer long enough to fill a
/// window.
pub(super) fn turns(turns: u64) -> Vec<Entry> {
    let says = |sequence, author, text: String| {
        entry(
            sequence,
            EntryKind::Message {
                author,
                text,
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: None,
            },
        )
    };
    (0..turns)
        .flat_map(|turn| {
            let answer = (0..30)
                .map(|line| format!("Line {line} of answer {turn}."))
                .collect::<Vec<_>>()
                .join("\n\n");
            [
                says(2 * turn + 1, Author::User, format!("Question {turn}")),
                says(2 * turn + 2, Author::Claude, answer),
            ]
        })
        .collect()
}

fn current(view: &gpui::Entity<TaskView>, cx: &mut VisualTestContext) -> Option<usize> {
    view.read_with(cx, |view, cx| view.rail.read(cx).current())
}

fn jump(view: &gpui::Entity<TaskView>, step: Step, cx: &mut VisualTestContext) {
    cx.update(|window, cx| view.update(cx, |view, cx| view.jump_prompt(step, window, cx)));
    draw(cx);
}

#[gpui::test]
fn the_rail_ticks_each_prompt_and_jumps_between_them(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    cx.simulate_resize(size(px(1400.), px(800.)));
    attach(&model, turns(4), TaskStatus::Idle, cx);
    draw(cx);
    let prompts = view.read_with(cx, |view, cx| view.rail.read(cx).prompts().len());
    assert_eq!(prompts, 4);
    assert!(cx.debug_bounds("timeline-rail").is_some());
    // The history opens at its end, in the last turn.
    assert_eq!(current(&view, cx), Some(3));

    jump(&view, Step::Previous, cx);
    assert_eq!(current(&view, cx), Some(3), "back to the turn's own prompt");
    jump(&view, Step::Previous, cx);
    assert_eq!(current(&view, cx), Some(2));
    jump(&view, Step::Previous, cx);
    jump(&view, Step::Previous, cx);
    assert_eq!(current(&view, cx), Some(0));
    jump(&view, Step::Next, cx);
    assert_eq!(current(&view, cx), Some(1));
}

#[gpui::test]
fn the_rail_waits_for_a_second_prompt_and_for_room(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    cx.simulate_resize(size(px(1400.), px(800.)));
    attach(&model, turns(1), TaskStatus::Idle, cx);
    draw(cx);
    assert!(cx.debug_bounds("timeline-rail").is_none());

    attach(&model, turns(3), TaskStatus::Idle, cx);
    cx.simulate_resize(size(px(780.), px(800.)));
    draw(cx);
    assert!(cx.debug_bounds("timeline-rail").is_none());
}
