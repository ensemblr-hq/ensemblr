//! The Task view in a narrow window: the header stays one row and its
//! buttons scroll in a strip of their own, which the mouse wheel moves,
//! rather than run over the Outputs panel or out of reach; a permission
//! request puts Deny and Allow under its heading rather than past its card.

use concierge_client::{PermissionPrompt, TaskStatus};
use gpui::{
    Bounds, Entity, Modifiers, Pixels, ScrollDelta, ScrollWheelEvent, TestAppContext, TouchPhase,
    VisualTestContext, point, px, size,
};

use super::{Kept, attach, attach_asking, draw, history, task_view};
use crate::state::task::{Refused, TaskModel};
use crate::ui::task_view::{HEADER_HEIGHT, TaskView};

/// Where the header, its title, the strip its buttons scroll in and the
/// buttons themselves were drawn.
#[derive(Debug)]
struct Header {
    whole: Bounds<Pixels>,
    title: Bounds<Pixels>,
    strip: Bounds<Pixels>,
    buttons: Bounds<Pixels>,
}

/// The header as drawn last.
fn header(cx: &mut VisualTestContext) -> Header {
    Header {
        whole: cx.debug_bounds("task-header").unwrap(),
        title: cx.debug_bounds("task-title").unwrap(),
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
fn a_wide_window_shows_every_header_button_without_scrolling(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);

    resize(1600., cx);
    let header = header(cx);

    assert_eq!(header.whole.size.height, px(HEADER_HEIGHT), "{header:?}");
    assert!(inside(header.buttons, header.strip), "{header:?}");
    assert!(inside(header.strip, header.whole), "{header:?}");
}

#[gpui::test]
fn beside_the_outputs_a_narrow_header_stays_one_row_and_scrolls_its_buttons(
    cx: &mut TestAppContext,
) {
    let (view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);

    resize(480., cx);
    // The window folded the Outputs away; the user opens them anyway.
    view.update(cx, TaskView::toggle_outputs);
    draw(cx);
    let header = header(cx);

    assert_eq!(header.whole.size.height, px(HEADER_HEIGHT), "{header:?}");
    // The strip ends where the header does, so nothing runs on over the
    // Outputs panel; the buttons it cuts off are there to scroll to.
    assert!(inside(header.strip, header.whole), "{header:?}");
    assert!(
        header.buttons.size.width > header.strip.size.width,
        "{header:?}"
    );
    // The Folders fold into one labelled button among the buttons, so the
    // chips' room goes to them.
    assert!(cx.debug_bounds("task-folders").is_some(), "{header:?}");
    assert!(inside(header.title, header.whole), "{header:?}");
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
fn the_mouse_wheel_scrolls_the_last_header_button_into_view(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);
    model.update(cx, TaskModel::toggle_outputs);
    resize(300., cx);
    let before = header(cx);
    assert!(
        level(before.buttons.left(), before.strip.left()),
        "{before:?}"
    );
    assert!(before.buttons.right() > before.strip.right(), "{before:?}");

    // An ordinary wheel turns only up and down.
    let over = before.strip.center();
    cx.simulate_mouse_move(over, None, Modifiers::none());
    draw(cx);
    cx.simulate_event(ScrollWheelEvent {
        position: over,
        delta: ScrollDelta::Pixels(point(px(0.), px(-2000.))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
    });
    draw(cx);

    let after = header(cx);
    assert!(
        level(after.buttons.right(), after.strip.right()),
        "{after:?}"
    );
    assert!(after.whole.right() <= px(400.), "{after:?}");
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
    let line = cx.debug_bounds("not-sent-0").unwrap();

    assert!(line.right() <= px(400.), "{line:?}");
}
