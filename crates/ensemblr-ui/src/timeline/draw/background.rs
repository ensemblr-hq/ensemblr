//! A background task's end: a quiet line like a tool call's, in the failed
//! ink when the task failed, that opens to the command, what the task
//! reported and the end of what it printed.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use super::{Column, frame, tool_detail};
use crate::probe::Probe as _;
use crate::timeline::model::{BackgroundEnd, CallInput, Id};
use crate::timeline::words;
use crate::tooltip::{Tip, Tipped as _};
use crate::type_ramp::TypeRamp as _;

/// The line `id` of `column` for `end`, and what it opens to once it is open.
/// The line keeps its height whatever the task is called; only the reason of a
/// failure adds to it, on at most two lines of its own.
pub(super) fn end(column: &Column, id: &Id, end: &BackgroundEnd, cx: &App) -> AnyElement {
    let key = id.key.clone();
    let muted = cx.theme().muted_foreground;
    let ink = end.failed.then(|| cx.theme().danger);
    let head = h_flex()
        .w_full()
        .h(px(frame::LINE))
        .gap_2()
        .child(
            frame::icon(Icon::default().path(end.icon), cx)
                .when_some(ink, gpui::Styled::text_color),
        )
        .child(
            div()
                .flex_none()
                .when_some(ink, gpui::Styled::text_color)
                .child(end.label.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_small()
                .text_color(muted)
                .children(end.name.clone()),
        )
        .children(
            end.exit
                .clone()
                .filter(|_| end.failed || end.open)
                .map(|exit| frame::figure(exit, cx)),
        )
        .children(
            end.duration
                .map(|took| frame::figure(words::duration(took), cx)),
        )
        .child(frame::chevron(end.open, cx));
    let reason = end.reason.clone().filter(|_| !end.open).map(|reason| {
        div()
            .w_full()
            .pl(px(frame::INDENT))
            .pb_1()
            .line_clamp(2)
            .text_ellipsis()
            .text_small()
            .text_color(muted)
            .child(reason)
    });
    let line = frame::line("background", id, cx)
        .debug_selector(move || format!("background-{key}"))
        .flex_col()
        .h_auto()
        .gap_0()
        .child(head)
        .children(reason)
        .probe(format!("background-end-{}", id.key))
        .tip(Tip::new(end.name_full.clone()).detail(end.task.clone()));
    let line = frame::toggles(line, column, id, cx);
    if !end.open {
        column.forget_scroll(&id.key);
        return line.into_any_element();
    }
    v_flex()
        .child(line)
        .child(detail(column, id, end, cx))
        .into_any_element()
}

/// What the line `id` of `column` opens to for `end`: its command, its report,
/// and its output in the shared box, at the output's end, with the note on it
/// under that.
fn detail(column: &Column, id: &Id, end: &BackgroundEnd, cx: &App) -> AnyElement {
    let command = end.command.clone().and_then(|command| {
        let copy = tool_detail::copy(id, "copy-input", Some(command.clone()));
        let shown = tool_detail::input(id, &CallInput::Command(command), cx)?;
        Some(
            v_flex()
                .gap_1()
                .child(tool_detail::heading(words::INPUT, copy, cx))
                .child(shown),
        )
    });
    let output = end.output.as_ref().map(|output| {
        crate::commands::output_box_tracking(
            frame::element_id("background-output", id),
            output.lines().map(held_open),
            "",
            Some(&column.scroll_at_end(&id.key)),
            cx,
        )
    });
    let copy = tool_detail::copy(id, "copy-output", end.output.clone());
    let key = id.key.clone();
    frame::sunken(cx)
        .debug_selector(move || format!("background-detail-{key}"))
        .children(command)
        .children(end.report.clone().map(|report| div().child(report)))
        .child(
            v_flex()
                .gap_1()
                .child(tool_detail::heading(words::OUTPUT, copy, cx))
                .children(output)
                .children(
                    end.output_note
                        .clone()
                        .map(|note| div().text_color(cx.theme().muted_foreground).child(note)),
                ),
        )
        .into_any_element()
}

/// `line` of an output, with a no-break space in place of nothing, so a blank
/// line keeps its height.
fn held_open(line: &str) -> String {
    if line.is_empty() {
        "\u{a0}".to_owned()
    } else {
        line.to_owned()
    }
}
