//! The selected task's detail under the list: what it is, its command, the
//! tail of its output, Copy and Stop.

use ensemblr_client::BackgroundTaskView;
use ensemblr_ui::icon_size;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, ScrollHandle, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex, v_flex};

use super::Handles;
use super::format::{
    OutputRead, OutputView, StopControl, elapsed_since, kind_icon, output_view, stop_control,
    stop_note, task_title,
};
use crate::strings::chat::activity as words;

/// The least the output box is tall.
const OUTPUT_MIN: f32 = 48.;

/// The most the output box is tall.
const OUTPUT_MAX: f32 = 200.;

/// What the rest of the popover takes of its height: the title, the
/// detail's own lines and its footer, and the gaps between.
const CHROME: f32 = 200.;

/// How far from the end still counts as following the tail.
const AT_BOTTOM: f32 = 2.;

/// The detail of `view`. `room` is the height the popover has left under
/// its title; the output box takes what the rest of the detail leaves.
/// `ended` is set when the task left the list while its output stays
/// open, for its last read.
pub(super) fn detail(
    handles: &Handles,
    view: &BackgroundTaskView,
    room: f32,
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
    let shown = ui.output_shown;
    let output = output_view(view, capabilities, shown, &read);
    let stop = if ended {
        StopControl::Off(words::TASK_ENDED)
    } else {
        stop_control(view, capabilities, request, held.activity().stale)
    };
    let note = stop_note(view, request);
    let copy = match &output {
        OutputView::Text { text, .. } => Some(text.clone()),
        _ => None,
    };
    let max = (room - CHROME).clamp(OUTPUT_MIN, OUTPUT_MAX);
    v_flex()
        .gap_2()
        .pt_2()
        .border_t_1()
        .border_color(cx.theme().border)
        .child(title(view, now, cx))
        .when_some(command_of(view), |column, command| {
            column.child(command_box(command, cx))
        })
        .child(output_area(handles, output, max, cx))
        .when_some(note, |column, note| {
            column.child(
                div()
                    .text_small()
                    .text_color(cx.theme().warning)
                    .child(note),
            )
        })
        .child(footer(handles, view, stop, copy, cx))
        .into_any_element()
}

/// The command, when it says more than the title.
fn command_of(view: &BackgroundTaskView) -> Option<String> {
    view.task
        .command
        .clone()
        .filter(|command| *command != task_title(&view.task))
}

/// The kind's icon, the task's name, and what runs it: its kind, age and
/// tokens.
fn title(view: &BackgroundTaskView, now: u64, cx: &App) -> impl IntoElement {
    let task = &view.task;
    let meta = [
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
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .gap_2()
                .items_start()
                .child(
                    Icon::default()
                        .path(kind_icon(&task.kind))
                        .size(px(icon_size::INLINE))
                        .text_color(cx.theme().muted_foreground),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .line_clamp(2)
                        .text_ellipsis()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child(task_title(task)),
                ),
        )
        .child(
            div()
                .pl(px(icon_size::INLINE + 8.))
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(meta),
        )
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
fn output_area(handles: &Handles, output: OutputView, max: f32, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let line = |text: String, ink| div().text_small().text_color(ink).child(text);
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
        OutputView::Empty => sunken(cx, max)
            .id("activity-output")
            .child(words::NO_OUTPUT)
            .into_any_element(),
        OutputView::Text { text, note } => {
            let follow = at_bottom(&handles.output_scroll);
            let lines: Vec<String> = text.lines().map(str::to_owned).collect();
            let end = lines.len();
            if follow {
                handles.output_scroll.scroll_to_item(end);
            }
            v_flex()
                .gap_1()
                .child(
                    sunken(cx, max)
                        .id("activity-output")
                        .track_scroll(&handles.output_scroll)
                        .overflow_y_scroll()
                        .children(lines.into_iter().map(|line| {
                            div().child(if line.is_empty() {
                                "\u{a0}".into()
                            } else {
                                line
                            })
                        }))
                        .child(div().h(px(0.))),
                )
                .when_some(note, |column, note| column.child(line(note, muted)))
                .into_any_element()
        }
    }
}

/// The output's box: mono, small and muted on the sunken fill, `max` tall.
fn sunken(cx: &App, max: f32) -> gpui::Div {
    div()
        .w_full()
        .min_h(px(OUTPUT_MIN))
        .max_h(px(max))
        .px_2()
        .py_1()
        .rounded_md()
        .bg(ensemblr_ui::parts::sunken(cx))
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .text_color(cx.theme().muted_foreground)
}

/// Copy and Stop, at the right.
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
                .outline()
                .label(label)
                .disabled(off)
                .tip(Tip::new(tip))
                .on_click(move |_, _, cx| {
                    timeline.update(cx, |timeline, cx| timeline.stop_background(&id, cx));
                }),
        )
}
