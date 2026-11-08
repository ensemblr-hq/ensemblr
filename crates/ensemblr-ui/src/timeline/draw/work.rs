//! A settled turn's work line, "Worked for 9s · 4 tool calls", that opens
//! the ledger in place; and the working row, the last line while a turn
//! runs, the only thing in the column that moves.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use crate::type_ramp::TypeRamp as _;

use super::{Column, frame};
use crate::status_mark::{self as marks, Shape, Tone};
use crate::timeline::model::{Id, WorkLine, Working};
use crate::timeline::words;

/// How long the working row's words take to fade out and back.
const BREATH: Duration = Duration::from_millis(2_000);

/// The work line of a settled turn.
pub(super) fn work(column: &Column, id: &Id, work: &WorkLine, cx: &App) -> AnyElement {
    let key = id.key.clone();
    let failed = marks::tone_color(Tone::Failed, cx);
    let line = frame::line("work", id, cx)
        .debug_selector(move || format!("work-{key}"))
        .child(frame::icon(
            if work.open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            },
            cx,
        ))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                // The headline gives way only once what follows it has
                // nothing left.
                .child(div().min_w_0().truncate().child(words::worked(work)))
                // "· ⊗ 1 failed": the crossed circle with the red, so the
                // count never rests on colour alone.
                .children(words::failed_calls(work).map(|failed_calls| {
                    h_flex()
                        .flex_none()
                        .gap_1()
                        .child("·")
                        .child(marks::mark(Shape::Failed, Tone::Failed, cx))
                        .child(div().text_color(failed).child(failed_calls))
                })),
        );
    let line = frame::toggles(line, column, id, cx);
    // The reason wraps on a line of its own, under the words, so a narrow
    // column never cuts it.
    match work.failure.clone() {
        None => line.into_any_element(),
        Some(failure) => v_flex()
            .child(line)
            .child(
                div()
                    .pl(px(frame::INDENT))
                    .pb_1()
                    .text_body()
                    // The reason in the text's own ink: the red stays on
                    // the mark and the count above it.
                    .text_color(cx.theme().foreground)
                    .child(failure),
            )
            .into_any_element(),
    }
}

/// The working row: the mark, what is under way and for how long. While
/// the agent waits for the user, the diamond, still; elsewhere, quieter.
pub(super) fn working(_column: &Column, id: &Id, working: &Working, cx: &App) -> AnyElement {
    let marker = if working.needs_you {
        marks::mark(Shape::NeedsYou, Tone::Needs, cx).into_any_element()
    } else {
        marks::mark(Shape::Working, Tone::Ink, cx).into_any_element()
    };
    let label = div()
        .font_weight(FontWeight::MEDIUM)
        .text_color(if working.elsewhere {
            cx.theme().muted_foreground
        } else {
            cx.theme().foreground
        })
        .child(working.label.clone());
    let label = if working.needs_you || working.elsewhere {
        label.into_any_element()
    } else {
        label
            .with_animation(
                frame::element_id("working-breath", id),
                Animation::new(BREATH).repeat(),
                |label, delta| label.opacity(breath(delta)),
            )
            .into_any_element()
    };
    let selector = if working.elsewhere {
        "elsewhere-row"
    } else {
        "working-row"
    };
    frame::line("working", id, cx)
        .debug_selector(move || selector.to_owned())
        .child(marker)
        .child(
            h_flex()
                .gap_1()
                .child(label)
                .children(working.elapsed.map(|took| {
                    frame::tabular(div())
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("· {}", words::elapsed(took)))
                })),
        )
        .into_any_element()
}

/// How visible the working row's words are, `delta` of the way through a
/// breath: fully at the start and end, a little more than half midway.
#[must_use]
pub fn breath(delta: f32) -> f32 {
    let depth = (delta * std::f32::consts::TAU).cos().mul_add(0.5, 0.5);
    depth.mul_add(0.45, 0.55)
}
