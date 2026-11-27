//! The selected task's detail under the list: what it is, its command, the
//! tail of its output, Copy and Stop.

use ensemblr_client::{BackgroundTaskView, StopProblem};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, InteractiveElement as _, IntoElement, ParentElement as _,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _, div, point, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::Handles;
use super::format::{
    OutputRead, OutputView, StopControl, elapsed_since, output_view, stop_control, stop_note,
    task_title,
};
use super::plan::{LINE, Plan};
use crate::model::chat::activity::StopRequest;
use crate::strings::chat::activity as words;

/// How far from the end still counts as following the tail.
const AT_BOTTOM: f32 = 2.;

/// The detail of `view`, with the heights `plan` gives its output and
/// command. `ended` is set when the task left the list while its output
/// stays open, for its last read.
pub(super) fn detail(
    handles: &Handles,
    view: &BackgroundTaskView,
    plan: Plan,
    (now, ended): (u64, bool),
    cx: &App,
) -> AnyElement {
    let held = handles.timeline.read(cx);
    let capabilities = held.activity().capabilities;
    let ui = held.activity_ui();
    let request = ui.stops.get(&view.task.id);
    let read = OutputRead {
        output: ui.output.as_ref(),
        failure: ui.output_failure.as_ref(),
    };
    let output = output_view(view, capabilities, ui.output_shown, &read);
    let stop = if ended {
        StopControl::Off(words::TASK_ENDED)
    } else {
        stop_control(view, capabilities, request, held.activity().stale)
    };
    let copy = match &output {
        OutputView::Text { text, .. } => Some(text.clone()),
        _ => None,
    };
    v_flex()
        .gap_2()
        .pt_2()
        .border_t_1()
        .border_color(cx.theme().border)
        .child(meta(view, now, cx))
        .when_some(
            command_of(view).filter(|_| plan.command),
            |column, command| column.child(command_box(command, cx)),
        )
        .child(output_area(handles, output, plan, cx))
        .when_some(stop_note(view, request), |column, note| {
            column.child(
                div()
                    .text_small()
                    .text_color(note_ink(view, request, cx))
                    .child(note),
            )
        })
        .child(footer(handles, view, stop, copy, cx))
        .into_any_element()
}

/// The ink of a stop's verdict: failed red where the Harness refused or
/// the request failed, neutral where the outcome is only unknown.
fn note_ink(view: &BackgroundTaskView, request: Option<&StopRequest>, cx: &App) -> gpui::Hsla {
    let failed = view.stop_problem == Some(StopProblem::Refused)
        || (view.stop_problem.is_none() && matches!(request, Some(StopRequest::Failed(_))));
    if failed {
        ensemblr_ui::theme::hues(cx).failed_text
    } else {
        cx.theme().muted_foreground
    }
}

/// The command, when it says more than the title.
pub(super) fn command_of(view: &BackgroundTaskView) -> Option<String> {
    view.task
        .command
        .clone()
        .filter(|command| *command != task_title(&view.task))
}

/// What runs the task: its kind, age and tokens under the divider. The
/// title is the selected row's, just above, and isn't said again.
fn meta(view: &BackgroundTaskView, now: u64, cx: &App) -> impl IntoElement {
    let task = &view.task;
    let line = [
        Some(words::kind(&task.kind)),
        elapsed_since(task.started_at, now),
        task.usage
            .as_ref()
            .filter(|usage| usage.tokens > 0)
            .map(|usage| words::tokens(usage.tokens, None)),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    div()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(line)
}

/// The command in mono on the sunken fill, one line, whole in its tooltip.
fn command_box(command: String, cx: &App) -> impl IntoElement {
    div()
        .id("activity-command")
        .w_full()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(ensemblr_ui::parts::sunken(cx))
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .text_color(cx.theme().foreground)
        .truncate()
        .child(command.clone())
        .tip(Tip::code(command))
}

/// Whether `scroll` shows its end, or has not been laid out yet.
fn at_bottom(scroll: &ScrollHandle) -> bool {
    scroll.offset().y + scroll.max_offset().y <= px(AT_BOTTOM)
}

/// What the output area shows.
fn output_area(handles: &Handles, output: OutputView, plan: Plan, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let line = |text: String, ink| div().text_small().text_color(ink).child(text);
    if !matches!(output, OutputView::Text { .. }) {
        handles.output_scroll.set_offset(point(px(0.), px(0.)));
    }
    match output {
        OutputView::NoOutput(reason) | OutputView::Unsupported(reason) => {
            line(reason.to_owned(), muted).into_any_element()
        }
        OutputView::Closed => {
            let timeline = handles.timeline.clone();
            h_flex()
                .child(
                    Button::new("activity-show-output")
                        .dense()
                        .outline()
                        .label(words::SHOW_OUTPUT)
                        .on_click(move |_, _, cx| {
                            timeline.update(cx, |timeline, cx| {
                                timeline.show_background_output(true, cx);
                            });
                        }),
                )
                .into_any_element()
        }
        OutputView::Loading => line(words::LOADING_OUTPUT.to_owned(), muted).into_any_element(),
        OutputView::Failed(sentence) => line(sentence, cx.theme().danger).into_any_element(),
        OutputView::Empty => sunken(cx, plan.output_height(1))
            .id("activity-output")
            .child(div().h(px(LINE)).child(words::NO_OUTPUT))
            .into_any_element(),
        OutputView::Text { text, note } => {
            let lines: Vec<&str> = text.lines().collect();
            v_flex()
                .gap_1()
                .child(tail_box(handles, &lines, plan, cx))
                .when_some(note, |column, note| column.child(line(note, muted)))
                .into_any_element()
        }
    }
}

/// The output tail: a box a whole number of lines tall, each line one line
/// high and cut with an ellipsis, so the last complete line is the last
/// one in view. It follows the end of the tail as lines arrive, and stops
/// following once the user scrolls up.
fn tail_box(handles: &Handles, lines: &[&str], plan: Plan, cx: &App) -> AnyElement {
    let shown = lines.len().clamp(1, plan.lines);
    let height = lines_px(shown);
    if at_bottom(&handles.output_scroll) {
        let hidden = (lines_px(lines.len()) - height).max(0.);
        handles.output_scroll.set_offset(point(px(0.), px(-hidden)));
    }
    sunken(cx, plan.output_height(shown))
        .id("activity-output")
        .child(
            div()
                .id("activity-output-lines")
                .h(px(height))
                .overflow_y_scroll()
                .track_scroll(&handles.output_scroll)
                .children(lines.iter().map(|line| {
                    div().h(px(LINE)).truncate().child(if line.is_empty() {
                        "\u{a0}".to_owned()
                    } else {
                        (*line).to_owned()
                    })
                })),
        )
        .into_any_element()
}

/// `lines` lines, in px.
#[expect(
    clippy::cast_precision_loss,
    reason = "a count of output lines, far under f32's integers"
)]
const fn lines_px(lines: usize) -> f32 {
    lines as f32 * LINE
}

/// The output's box: mono, small and muted on the sunken fill, `height`
/// tall.
fn sunken(cx: &App, height: f32) -> gpui::Div {
    div()
        .w_full()
        .h(px(height))
        .flex_none()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(ensemblr_ui::parts::sunken(cx))
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .text_color(cx.theme().muted_foreground)
}

/// Copy and Stop, at the right: Copy is neutral; Stop is a ghost button in
/// failed text, last, and plain `disabled` ink while it is off.
fn footer(
    handles: &Handles,
    view: &BackgroundTaskView,
    stop: StopControl,
    copy: Option<String>,
    cx: &App,
) -> impl IntoElement {
    let id = view.task.id.clone();
    let timeline = handles.timeline.clone();
    let (label, tip, off) = match stop {
        StopControl::Available => (words::STOP, words::STOP_TIP, false),
        StopControl::Stopping => (words::STOPPING, words::STOP_PENDING, true),
        StopControl::Off(reason) => (words::STOP, reason, true),
    };
    h_flex()
        .justify_end()
        .gap_2()
        .text_color(cx.theme().foreground)
        .child(
            Button::new("activity-copy")
                .dense()
                .outline()
                .icon(IconName::Copy)
                .label(words::COPY)
                .disabled(copy.is_none())
                .tip(Tip::new(if copy.is_some() {
                    words::COPY_TIP
                } else {
                    words::COPY_OFF
                }))
                .on_click(move |_, _, cx| {
                    if let Some(text) = &copy {
                        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                    }
                }),
        )
        .child(
            Button::new("activity-stop")
                .dense()
                .ghost()
                .when(!off, |button| {
                    button.text_color(ensemblr_ui::theme::hues(cx).failed_text)
                })
                .label(label)
                .disabled(off)
                .tip(Tip::new(tip))
                .on_click(move |_, _, cx| {
                    timeline.update(cx, |timeline, cx| timeline.stop_background(&id, cx));
                }),
        )
}
