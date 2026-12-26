//! A Task runs on the Harness it was started with (ADR 0087): on a Machine
//! without that Harness its history reads, a line says what to install, and
//! nothing can be sent.

use concierge_client::{TaskInfo, TaskStatus};
use concierge_core::Harness;
use gpui::{Entity, TestAppContext, VisualTestContext};

use super::sync::attach_task;
use super::{draw, info, task_view};
use crate::state::task::{Refused, TaskModel};

fn on(harness: Harness, missing: bool) -> TaskInfo {
    TaskInfo {
        harness,
        harness_missing: missing,
        can_change_harness: false,
        ..info(TaskStatus::Idle)
    }
}

fn send(model: &Entity<TaskModel>, cx: &mut VisualTestContext) -> bool {
    model.update(cx, |model, cx| {
        model.send("Hello".to_owned(), Vec::new(), Refused::StaysInHistory, cx)
    })
}

#[gpui::test]
fn a_task_whose_harness_is_missing_cant_send_and_says_what_to_install(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    attach_task(&model, on(Harness::Codex, true), &[], cx);
    draw(cx);

    assert!(cx.debug_bounds("task-harness-missing").is_some());
    let state = view.read_with(cx, |view, cx| view.composer().read(cx).state().clone());
    state.update(cx, |state, cx| state.edited("Hello", 5, cx));
    state.read_with(cx, |state, cx| assert!(!state.can_send(cx)));
    assert!(!send(&model, cx));
}

#[gpui::test]
fn a_task_whose_harness_is_installed_sends_and_says_nothing(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    attach_task(&model, on(Harness::Codex, false), &[], cx);
    draw(cx);

    assert!(cx.debug_bounds("task-harness-missing").is_none());
    assert_eq!(
        model.read_with(cx, |model, _| model.harness()),
        Harness::Codex
    );
    let state = view.read_with(cx, |view, cx| view.composer().read(cx).state().clone());
    state.update(cx, |state, cx| state.edited("Hello", 5, cx));
    state.read_with(cx, |state, cx| assert!(state.can_send(cx)));
}

#[gpui::test]
fn the_line_goes_when_the_harness_is_installed_later(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    attach_task(&model, on(Harness::Codex, true), &[], cx);
    draw(cx);
    assert!(cx.debug_bounds("task-harness-missing").is_some());

    attach_task(&model, on(Harness::Codex, false), &[], cx);
    draw(cx);

    assert!(cx.debug_bounds("task-harness-missing").is_none());
}
