//! The task list, "Tasks · 3 of 7 done", open while its turn runs with each
//! task's mark; and the place of older entries loading, three flat bars at
//! a line's height with no shimmer.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, div, px, relative,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::{Column, frame};
use crate::status_mark::{self as marks, Shape, Tone};
use crate::timeline::model::{Id, TaskList, TaskState};
use crate::timeline::words;
use crate::type_ramp::TypeRamp as _;

/// The task list `list` at `id`.
pub(super) fn tasks(column: &Column, id: &Id, list: &TaskList, cx: &App) -> AnyElement {
    let done = list
        .items
        .iter()
        .filter(|item| item.state == TaskState::Done)
        .count();
    let line = frame::line("tasks", id, cx)
        .child(frame::icon(frame::Drawn::ListChecks, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(words::tasks(done, list.items.len())),
        )
        .child(frame::chevron(list.open, cx));
    let line = frame::toggles(line, column, id, cx).into_any_element();
    if !list.open {
        return line;
    }
    v_flex()
        .child(line)
        .children(list.items.iter().map(|item| {
            let mark = match item.state {
                TaskState::ToDo => marks::mark(Shape::Ring, Tone::Idle, cx).into_any_element(),
                TaskState::Doing => marks::mark(Shape::Working, Tone::Ink, cx).into_any_element(),
                TaskState::Done => frame::done_mark(cx),
            };
            h_flex()
                .h(px(frame::LINE))
                .pl(px(frame::INDENT))
                .gap_2()
                .text_body()
                .child(mark)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .when(item.state == TaskState::Doing, |text| {
                            text.font_weight(FontWeight::MEDIUM)
                        })
                        .text_color(if item.state == TaskState::Done {
                            cx.theme().muted_foreground
                        } else {
                            cx.theme().foreground
                        })
                        .child(item.text.clone()),
                )
        }))
        .into_any_element()
}

/// Older entries on their way.
pub(super) fn loading(cx: &App) -> AnyElement {
    let bar = |width: f32| {
        div()
            .h(px(8.))
            .w(relative(width))
            .rounded_full()
            .bg(cx.theme().muted)
    };
    v_flex()
        .debug_selector(|| "timeline-loading".to_owned())
        .gap_2()
        .py_2()
        .child(bar(0.6))
        .child(bar(0.8))
        .child(bar(0.4))
        .into_any_element()
}
