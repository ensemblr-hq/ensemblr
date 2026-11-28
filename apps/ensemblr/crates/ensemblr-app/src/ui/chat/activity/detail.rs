//! The selected task's detail under the list: what it is (its title, kind,
//! age and tokens on one line that stays at every height), its command,
//! the tail of its output, and the footer: the reason Stop is off, Copy and
//! Stop.

use ensemblr_client::{BackgroundKind, BackgroundTaskView, StopProblem};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::base::ScrollbarMode;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, ScrollHandle, StatefulInteractiveElement as _, Styled as _, div, point, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::Scrollbar;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::Handles;
use super::format::{
    OutputRead, OutputView, StopControl, elapsed_since, output_view, stop_control, stop_note,
    task_title,
};
use super::plan::{LINE, Plan};
use crate::model::chat::activity::StopRequest;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::activity as words;

/// The least width the folded command keeps on the meta line, in px: the
/// title gives way to it.
const FOLDED_MIN: f32 = 96.;

/// How far from the end still counts as following the tail.
const AT_BOTTOM: f32 = 2.;

/// What the output box keeps for its scrollbar while its lines scroll, in
/// px: the bar has a gutter of its own, so it never covers a line's end.
const SCROLLBAR_GUTTER: f32 = 12.;

/// The call that launched `view`'s task, when it is a sub-agent whose
/// call has a card in `timeline`: where Show in conversation scrolls to.
/// A Claude Code Subagent has no chat of its own, so the call is the only
/// place to point at.
pub(super) fn launching_call(
    view: &BackgroundTaskView,
    timeline: &SessionTimeline,
) -> Option<String> {
    view.task.call.clone().filter(|call| {
        view.task.kind == BackgroundKind::Subagent && timeline.row_of_call(call).is_some()
    })
}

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
    let cut_note = match &output {
        OutputView::Text { note, .. } => note.clone(),
        _ => None,
    };
    let copy = match &output {
        OutputView::Text { text, .. } => Some(text.clone()),
        _ => None,
    };
    let folded = command_of(view).filter(|_| !plan.command);
    v_flex()
        .when(plan.tight, |column| column.gap_1().pt_1())
        .when(!plan.tight, |column| column.gap_2().pt_2())
        .border_t_1()
        .border_color(cx.theme().border)
        .child(meta(view, now, folded, cx))
        .when_some(
            command_of(view).filter(|_| plan.command),
            |column, command| column.child(command_box(command, cx)),
        )
        .child(output_area(
            handles,
            output,
            plan,
            launching_call(view, held),
            cx,
        ))
        .when_some(stop_note(view, request), |column, note| {
            column.child(
                div()
                    .text_small()
                    .text_color(note_ink(view, request, cx))
                    .child(note),
            )
        })
        .child(footer(handles, view, stop, (copy, cut_note), cx))
        .into_any_element()
}

/// The selected task's lines of output the detail asks for at most, which
/// [`super::plan::plan`] reserves room for: the tail's lines while the
/// output shows, one line for anything else (a sentence, or the button
/// that opens the output).
pub(super) fn wanted_lines(view: Option<&BackgroundTaskView>, shown: bool, tail: &str) -> usize {
    match view {
        Some(view) if view.task.has_output && shown && !tail.is_empty() => tail.lines().count(),
        _ => 1,
    }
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

/// What the selected task is, on one line under the divider: its title,
/// cut to the room, then its kind, age and tokens. The list's row may be
/// out of sight; this line says whose output and Stop these are. Its
/// tooltip is the whole title, and under it the `folded` command when the
/// popover has no room for the command's own line.
fn meta(view: &BackgroundTaskView, now: u64, folded: Option<String>, cx: &App) -> impl IntoElement {
    let task = &view.task;
    let facts = [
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
    h_flex()
        .id("activity-detail-title")
        .w_full()
        .min_w_0()
        .gap_2()
        .items_baseline()
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().foreground)
                .child(task_title(task)),
        )
        .child(
            div()
                .flex_none()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(facts),
        )
        .children(folded.clone().map(|command| folded_command(command, cx)))
        .tip(Tip::new(match folded {
            Some(command) => format!("{}\n{command}", task_title(task)),
            None => task_title(task),
        }))
}

/// What stands for a command the popover has no line for: the command in
/// mono on the meta line, cut to the room, and a Copy button beside it
/// named for what it does, so the invocation reads without a hover and
/// the keyboard copies it.
fn folded_command(command: String, cx: &App) -> impl IntoElement {
    let copied = command.clone();
    h_flex()
        .flex_1()
        .min_w(px(FOLDED_MIN))
        .gap_1()
        .items_center()
        .child(
            div()
                .min_w_0()
                .flex_1()
                .truncate()
                .font_family(cx.theme().mono_font_family.clone())
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(command),
        )
        .child(
            Button::new("activity-command-folded")
                .dense()
                .ghost()
                .icon(IconName::Copy)
                .accessibility_label(words::COPY_COMMAND)
                .tip(Tip::new(words::COPY_COMMAND))
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                }),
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
fn output_area(
    handles: &Handles,
    output: OutputView,
    plan: Plan,
    show_call: Option<String>,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let line = |text: String, ink| div().text_small().text_color(ink).child(text);
    let steady = |area: gpui::Div| {
        area.when(plan.reserved, |area| {
            area.min_h(px(plan.output_height(plan.lines)))
        })
    };
    if !matches!(output, OutputView::Text { .. }) {
        handles.output_scroll.set_offset(point(px(0.), px(0.)));
    }
    match output {
        OutputView::NoOutput(reason) => match show_call {
            Some(call) => div()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .text_small()
                                .text_color(muted)
                                .child(words::SUBAGENT_OUTPUT_SHOWN),
                        )
                        .child(show_in_conversation(handles, call)),
                )
                .into_any_element(),
            None => steady(div())
                .child(line(reason.to_owned(), muted))
                .into_any_element(),
        },
        OutputView::Unsupported(reason) => steady(div())
            .child(line(reason.to_owned(), muted))
            .into_any_element(),
        OutputView::Closed => {
            let timeline = handles.timeline.clone();
            steady(div())
                .child(
                    h_flex().child(
                        Button::new("activity-show-output")
                            .dense()
                            .outline()
                            .label(words::SHOW_OUTPUT)
                            .on_click(move |_, _, cx| {
                                timeline.update(cx, |timeline, cx| {
                                    timeline.show_background_output(true, cx);
                                });
                            }),
                    ),
                )
                .into_any_element()
        }
        OutputView::Loading => steady(div())
            .child(line(words::LOADING_OUTPUT.to_owned(), muted))
            .into_any_element(),
        OutputView::Failed(sentence) => steady(div())
            .child(line(sentence, cx.theme().danger))
            .into_any_element(),
        OutputView::Empty => sunken(cx, plan.output_height(1))
            .id("activity-output")
            .child(div().h(px(LINE)).child(words::NO_OUTPUT))
            .into_any_element(),
        OutputView::Text { text, .. } => {
            let lines: Vec<&str> = text.lines().collect();
            v_flex()
                .gap_1()
                .child(tail_box(handles, &lines, plan, cx))
                .into_any_element()
        }
    }
}

/// The ghost button beside a sub-agent's sentence that closes the popover
/// and scrolls the conversation to the call that launched it.
fn show_in_conversation(handles: &Handles, call: String) -> impl IntoElement {
    let timeline = handles.timeline.clone();
    Button::new("activity-show-call")
        .dense()
        .outline()
        .label(words::SHOW_IN_CONVERSATION)
        .tip(Tip::new(words::SHOW_IN_CONVERSATION_TIP))
        .on_click(move |_, _, cx| {
            timeline.update(cx, |timeline, cx| {
                timeline.set_activity_popover(None, cx);
                timeline.show_call(&call, cx);
            });
        })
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
    let scrolls = lines.len() > shown;
    sunken(cx, plan.output_height(shown))
        .id("activity-output")
        .relative()
        .child(
            div()
                .id("activity-output-lines")
                .h(px(height))
                .overflow_y_scroll()
                .when(scrolls, |area| area.pr(px(SCROLLBAR_GUTTER)))
                .track_scroll(&handles.output_scroll)
                .children(lines.iter().map(|line| {
                    div().h(px(LINE)).truncate().child(if line.is_empty() {
                        "\u{a0}".to_owned()
                    } else {
                        (*line).to_owned()
                    })
                })),
        )
        .when(scrolls, |area| {
            area.child(
                div().absolute().inset_0().child(
                    Scrollbar::vertical(&handles.output_scroll)
                        .viewport_from_layout()
                        .mode(ScrollbarMode::Always),
                ),
            )
        })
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

/// The reason Stop is off that the footer says in words: the ones a pointer
/// would have to find in a tooltip. Lost contact is said in full by the
/// banner over the list, and here in a few words so a greyed Stop has its
/// reason beside it.
fn visible_reason(stop: StopControl) -> Option<&'static str> {
    match stop {
        StopControl::Off(reason) if reason == words::STALE_OFF => Some(words::STALE_STOP_NOTE),
        StopControl::Off(reason) => Some(reason),
        _ => None,
    }
}

/// The footer: at its left, the reason Stop is off, or else the note on a
/// cut tail, cut to the room and whole in its tooltip; then Copy (shown only for a task that has output)
/// and Stop at the right. Copy is neutral; Stop is a ghost button in failed
/// text, last, and plain `disabled` ink while it is off.
fn footer(
    handles: &Handles,
    view: &BackgroundTaskView,
    stop: StopControl,
    (copy, cut_note): (Option<String>, Option<String>),
    cx: &App,
) -> impl IntoElement {
    let id = view.task.id.clone();
    let run = view.run.clone();
    let timeline = handles.timeline.clone();
    let cut = cut_note.is_some();
    let kept = cut_note.clone();
    let reason = visible_reason(stop).map(str::to_owned).or(cut_note);
    let (label, tip, off) = match stop {
        StopControl::Available => (words::STOP, words::stop_tip(&task_title(&view.task)), false),
        StopControl::Stopping => (words::STOPPING, words::STOP_PENDING.to_owned(), true),
        StopControl::Off(reason) => (words::STOP, reason.to_owned(), true),
    };
    h_flex()
        .gap_2()
        .items_center()
        .text_color(cx.theme().foreground)
        .child(
            div()
                .id("activity-stop-reason")
                .flex_1()
                .min_w_0()
                .truncate()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .children(reason.clone())
                .when_some(reason, |line, reason| line.tip(Tip::new(reason))),
        )
        .when(view.task.has_output, |footer| {
            footer.child(
                Button::new("activity-copy")
                    .dense()
                    .outline()
                    .icon(IconName::Copy)
                    .label(if cut { words::COPY_TAIL } else { words::COPY })
                    .disabled(copy.is_none())
                    .tip(Tip::new(match (&copy, &kept) {
                        (None, _) => words::COPY_OFF.to_owned(),
                        (Some(_), Some(kept)) => words::copy_tail_tip(kept),
                        (Some(_), None) => words::COPY_TIP.to_owned(),
                    }))
                    .on_click(move |_, _, cx| {
                        if let Some(text) = &copy {
                            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                        }
                    }),
            )
        })
        .child(
            Button::new("activity-stop")
                .dense()
                .ghost()
                .when(!off, |button| {
                    button.text_color(ensemblr_ui::theme::hues(cx).failed_text)
                })
                .label(label)
                .accessibility_label(words::stop_name(&task_title(&view.task)))
                .disabled(off)
                .tip(Tip::new(tip))
                .on_click(move |_, _, cx| {
                    timeline.update(cx, |timeline, cx| timeline.stop_background(&id, &run, cx));
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_says_its_reason_in_words_except_lost_contact() {
        assert_eq!(
            visible_reason(StopControl::Off(words::NO_STOP_SUBAGENT)),
            Some(words::NO_STOP_SUBAGENT)
        );
        assert_eq!(
            visible_reason(StopControl::Off(words::STALE_OFF)),
            Some(words::STALE_STOP_NOTE)
        );
        assert_eq!(visible_reason(StopControl::Available), None);
        assert_eq!(visible_reason(StopControl::Stopping), None);
    }
}
