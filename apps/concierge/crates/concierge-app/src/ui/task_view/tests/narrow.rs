//! The Task view in a narrow window: the header stays one row of icons,
//! which scroll in a strip of their own, moved by the mouse wheel, only
//! where the column is too narrow for them; the context line under the
//! composer wraps inside the window; a permission request puts Deny and
//! Allow under its heading rather than past its card.

use concierge_client::{PermissionPrompt, TaskStatus};
use gpui::{
    Bounds, Entity, Modifiers, Pixels, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase,
    VisualTestContext, point, px, size,
};

use super::{Kept, attach, attach_asking, draw, history, task_view};
use crate::state::task::{Refused, TaskModel};
use crate::ui::task_view::{HEADER_HEIGHT, TaskView};

/// Where the header, the strip its icons scroll in and the icons
/// themselves were drawn.
#[derive(Debug)]
struct Header {
    whole: Bounds<Pixels>,
    strip: Bounds<Pixels>,
    buttons: Bounds<Pixels>,
}

/// The header as drawn last.
fn header(cx: &mut VisualTestContext) -> Header {
    Header {
        whole: cx.debug_bounds("task-header").unwrap(),
        strip: cx.debug_bounds("task-controls").unwrap(),
        buttons: cx.debug_bounds("task-buttons").unwrap(),
    }
}

/// Draws the window `width` wide.
fn resize(width: f32, cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(width), px(800.)));
    draw(cx);
}

/// Whether `inner` lies wholly inside `outer`.
fn inside(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    inner.left() >= outer.left()
        && inner.right() <= outer.right()
        && inner.top() >= outer.top()
        && inner.bottom() <= outer.bottom()
}

/// Whether two edges are the same, give or take rounding.
fn level(a: Pixels, b: Pixels) -> bool {
    (a - b).abs() < px(0.5)
}

/// Attaches the Task with Claude waiting for the user to allow a write.
fn attach_waiting_on_a_write(model: &Entity<TaskModel>, kept: &Kept, cx: &mut VisualTestContext) {
    let prompt = PermissionPrompt {
        request: "perm-1".to_owned(),
        tool: "Write".to_owned(),
        display_name: Some("Write".to_owned()),
        description: Some("Create notes.md".to_owned()),
        input: "{}".to_owned(),
        reason: None,
        blocked_path: None,
        why: concierge_core::AskReason::ApprovalMode,
        trigger: None,
        allow_for_task: None,
        agent: None,
    };
    attach_asking(
        model,
        history(kept.files.path()),
        TaskStatus::AwaitingApproval,
        vec![prompt],
        cx,
    );
}

#[gpui::test]
fn the_header_shows_every_icon_without_scrolling_wide_or_narrow(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);

    for width in [1600., 480.] {
        resize(width, cx);
        let header = header(cx);

        assert_eq!(header.whole.size.height, px(HEADER_HEIGHT), "{header:?}");
        assert!(inside(header.buttons, header.strip), "{width}: {header:?}");
        assert!(inside(header.strip, header.whole), "{width}: {header:?}");
    }
}

#[gpui::test]
fn the_header_holds_icons_and_the_composer_holds_the_tasks_context(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);

    resize(1600., cx);
    let header = header(cx);
    let composer = cx.debug_bounds("task-composer").unwrap();
    let line = cx.debug_bounds("task-context").unwrap();

    // The Access level, the Connectors and the Folders left the header
    // for the line under the composer.
    for part in ["task-reach", "task-folders"] {
        let part = cx.debug_bounds(part).unwrap();
        assert!(inside(part, line), "{part:?} in {line:?}");
    }
    assert!(
        line.top() >= composer.bottom(),
        "{line:?} under {composer:?}"
    );
    assert!(line.bottom() <= px(800.), "{line:?}");
    assert!(
        cx.debug_bounds("publish-button")
            .is_some_and(|button| inside(button, header.whole))
    );
}

#[gpui::test]
fn a_narrow_context_line_wraps_inside_the_window(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);

    resize(1600., cx);
    let wide = cx.debug_bounds("task-context").unwrap();
    resize(300., cx);
    let narrow = cx.debug_bounds("task-context").unwrap();
    let reach = cx.debug_bounds("task-reach").unwrap();
    let folders = cx.debug_bounds("task-folders").unwrap();

    assert!(narrow.right() <= px(300.), "{narrow:?}");
    assert!(
        inside(reach, narrow) && inside(folders, narrow),
        "{narrow:?}"
    );
    // The Folders drop under the Access level rather than run past it.
    assert!(folders.top() >= reach.bottom(), "{reach:?} {folders:?}");
    assert!(narrow.size.height > wide.size.height, "{wide:?} {narrow:?}");
}

#[gpui::test]
fn a_narrow_window_folds_the_outputs_away_and_their_button_opens_them(cx: &mut TestAppContext) {
    let (view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);

    resize(1600., cx);
    assert!(cx.debug_bounds("outputs").is_some());

    resize(700., cx);
    assert!(cx.debug_bounds("outputs").is_none());

    view.update(cx, TaskView::toggle_outputs);
    draw(cx);
    assert!(cx.debug_bounds("outputs").is_some());
}

#[gpui::test]
fn beside_outputs_opened_in_a_narrow_window_the_wheel_scrolls_the_last_icon_into_view(
    cx: &mut TestAppContext,
) {
    let (view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);
    resize(360., cx);
    // The window folded the Outputs away; the user opens them anyway, which
    // leaves the header less room than its icons take.
    view.update(cx, TaskView::toggle_outputs);
    draw(cx);
    let before = header(cx);
    assert_eq!(before.whole.size.height, px(HEADER_HEIGHT), "{before:?}");
    assert!(inside(before.strip, before.whole), "{before:?}");
    assert!(
        level(before.buttons.left(), before.strip.left()),
        "{before:?}"
    );
    assert!(before.buttons.right() > before.strip.right(), "{before:?}");

    // An ordinary wheel turns only up and down.
    let over = before.strip.center();
    cx.simulate_mouse_move(over, None, Modifiers::none());
    draw(cx);
    cx.simulate_event(ScrollEvent {
        position: over,
        delta: ScrollDelta::Pixels(point(px(0.), px(-2000.))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    draw(cx);

    let after = header(cx);
    assert!(
        level(after.buttons.right(), after.strip.right()),
        "{after:?}"
    );
}

/// Where a permission request's card, heading, and Deny and Allow were
/// drawn.
fn card(cx: &mut VisualTestContext) -> (Bounds<Pixels>, Bounds<Pixels>, Bounds<Pixels>) {
    (
        cx.debug_bounds("permission-perm-1").unwrap(),
        cx.debug_bounds("permission-heading").unwrap(),
        cx.debug_bounds("permission-answers").unwrap(),
    )
}

#[gpui::test]
fn a_wide_permission_card_puts_deny_and_allow_under_what_it_asks(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach_waiting_on_a_write(&model, &kept, cx);

    resize(1600., cx);
    let (card, heading, answers) = card(cx);

    assert!(answers.top() >= heading.bottom(), "{heading:?} {answers:?}");
    assert!(inside(answers, card), "{card:?} {answers:?}");
    // The Approval mode's routine reason waits under Details.
    assert!(cx.debug_bounds("permission-why").is_none());
}

#[gpui::test]
fn a_narrow_permission_card_puts_deny_and_allow_under_its_heading(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach_waiting_on_a_write(&model, &kept, cx);
    model.update(cx, TaskModel::toggle_outputs);

    resize(400., cx);
    let (card, heading, answers) = card(cx);

    assert!(answers.top() >= heading.bottom(), "{heading:?} {answers:?}");
    assert!(inside(answers, card), "{card:?} {answers:?}");
    assert!(inside(heading, card), "{card:?} {heading:?}");
}

#[gpui::test]
fn a_narrow_not_sent_line_stays_inside_the_window(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);
    model.update(cx, TaskModel::toggle_outputs);
    // No daemon: it is refused at once.
    model.update(cx, |model, cx| {
        model.send(
            "Make the bars red".to_owned(),
            Vec::new(),
            Refused::StaysInHistory,
            cx,
        );
    });

    resize(400., cx);
    let selector = super::sending::not_sent(&model, cx);
    let line = cx.debug_bounds(selector).unwrap();

    assert!(line.right() <= px(400.), "{line:?}");
}

#[gpui::test]
fn the_history_the_permission_card_and_the_composer_share_their_edges_wide_or_narrow(
    cx: &mut TestAppContext,
) {
    let (_view, model, cx, kept) = task_view(cx);
    attach_waiting_on_a_write(&model, &kept, cx);
    model.update(cx, TaskModel::toggle_outputs);

    for width in [1600., 600.] {
        resize(width, cx);
        let column = cx.debug_bounds("timeline-column").unwrap();
        let (card, _, _) = card(cx);
        let composer = cx.debug_bounds("task-composer").unwrap();

        for (name, part) in [("card", card), ("composer", composer)] {
            assert!(
                level(part.left(), column.left()) && level(part.right(), column.right()),
                "{width}: the {name} {part:?} against the history's column {column:?}"
            );
        }
    }
}

#[gpui::test]
fn a_long_prompts_bubble_stays_in_the_history_column_wide_or_narrow(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);
    model.update(cx, TaskModel::toggle_outputs);
    let key = model.read_with(cx, |model, _| model.timeline().items().len());
    let bubble: &'static str = Box::leak(format!("user-message-{key}").into_boxed_str());
    // No daemon: it is refused at once, and stays in the history.
    model.update(cx, |model, cx| {
        model.send(
            "Make one combined list of every field both invoice templates ask for, \
             with types and options baked in, so an agent can build the form."
                .repeat(3),
            Vec::new(),
            Refused::StaysInHistory,
            cx,
        );
    });

    for width in [2560., 1280., 600.] {
        resize(width, cx);
        let column = cx.debug_bounds("timeline-column").unwrap();
        let drawn = cx.debug_bounds(bubble).unwrap();

        assert!(
            drawn.left() >= column.left() && level(drawn.right(), column.right()),
            "{width}: the bubble {drawn:?} in the column {column:?}, at its right"
        );
        assert!(
            drawn.size.width <= column.size.width * 0.8 + px(0.5),
            "{width}: the bubble {drawn:?} is at most 80% of the column {column:?}"
        );
    }
}
