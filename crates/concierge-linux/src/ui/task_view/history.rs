//! The rows of the Task's history: messages, tool calls, answered
//! Questions, a finished turn's folded work, each turn's Outputs, the
//! answer Claude is writing, and the row that says Claude is at work.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use concierge_client::Author;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled,
    WeakEntity, div, px,
};
use gpui_component::spinner::Spinner;
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::previews::PreviewKind;
use crate::model::rows::{Activity, Row, WorkSummary, activity, elapsed, turn_began};
use crate::model::timeline::{Item, ToolCall};
use crate::state::previews::Previews;
use crate::ui::attachments::{ChipAction, attachment_chip};
use crate::ui::parts::{brand, heading, no_text_selection, now_ms, tool_icon};
use crate::ui::previews::{ToggleLines, attachment_thumbnail, outputs_block};
use crate::ui::task_view::answered::answered_questions;
use crate::ui::task_view::{CHAT_TEXT_SIZE, READING_WIDTH, ROW_GAP, TaskView, readable, shortened};

/// The height of a tool call's row, and of a finished turn's work row.
const TOOL_ROW_HEIGHT: f32 = 30.;

/// How far a finished turn's opened steps sit in from its work row.
const STEP_INDENT: f32 = 14.;

/// How long the working row's words take to fade out and back.
const BREATH: Duration = Duration::from_millis(2_000);

/// The row at `index` of the history.
pub(super) fn render_row(view: &WeakEntity<TaskView>, index: usize, cx: &mut App) -> AnyElement {
    let Some(view) = view.upgrade() else {
        return div().into_any_element();
    };
    let Some(row) = view.read(cx).shown.get(index).cloned() else {
        return div().into_any_element();
    };
    let step = matches!(
        row,
        Row::Item { step: true, .. } | Row::Tool { step: true, .. }
    );
    let content = match row {
        Row::Item { item, .. } => item_row(&view, item, cx),
        Row::Tool {
            item, open, step, ..
        } => {
            let model = view.read(cx).model.read(cx);
            match model.timeline().items().get(item) {
                // Only a finished turn's steps are opened, so a call there
                // without a result was cut off.
                Some(Item::Tool(tool)) => tool_row(&view, item, tool, open, step, cx),
                _ => div().into_any_element(),
            }
        }
        Row::Work {
            turn,
            summary,
            open,
        } => work_row(&view, turn, &summary, open, cx),
        Row::Outputs { turn, files } => {
            let previews = view.read(cx).previews.clone();
            let weak = view.downgrade();
            let toggle_lines: ToggleLines = Rc::new(move |path, cx| {
                let _gone = weak.update(cx, |view, cx| view.toggle_lines(turn, path, cx));
            });
            outputs_block(index, &files, &previews, &toggle_lines, cx)
        }
        Row::Partial => {
            let model = view.read(cx).model.read(cx);
            let partial = model.timeline().partial().unwrap_or_default().to_owned();
            TextView::markdown("partial", partial).into_any_element()
        }
        Row::Working => working_row(&view, cx),
    };
    h_flex()
        .w_full()
        .justify_center()
        .px_5()
        .when(index == 0, Styled::pt_5)
        .text_size(px(CHAT_TEXT_SIZE))
        .child(readable(if step { step_row(content, cx) } else { content }))
        .into_any_element()
}

/// One of a finished turn's opened steps, set in under its work row. Its
/// guide line runs on through the gap under it to the next step.
fn step_row(content: AnyElement, cx: &App) -> AnyElement {
    div()
        .pl(px(STEP_INDENT))
        .pb(px(ROW_GAP))
        .mb(px(-ROW_GAP))
        .border_l_2()
        .border_color(cx.theme().border)
        .child(content)
        .into_any_element()
}

/// A message or a notice. Elements that keep state between frames, such as
/// a message's text and its selection, are keyed by the item, not the row:
/// rows move when a turn folds or opens.
fn item_row(view: &Entity<TaskView>, item: usize, cx: &mut App) -> AnyElement {
    let this = view.read(cx);
    let previews = this.previews.clone();
    match this.model.read(cx).timeline().items().get(item).cloned() {
        Some(Item::Message {
            author,
            text,
            attachments,
        }) => message(item, author, &text, &attachments, &previews, cx),
        Some(Item::Notice(text)) => notice_row(&text, cx),
        Some(Item::CommandOutput { command, text }) => {
            command_output(item, command.as_deref(), &text, cx)
        }
        Some(Item::Questions(asked)) => answered_questions(&asked, cx),
        Some(Item::Tool(_) | Item::Output { .. }) | None => div().into_any_element(),
    }
}

fn message(
    item: usize,
    author: Author,
    text: &str,
    attachments: &[PathBuf],
    previews: &Entity<Previews>,
    cx: &mut App,
) -> AnyElement {
    match author {
        Author::User => {
            let (pictures, files): (Vec<&PathBuf>, Vec<&PathBuf>) = attachments
                .iter()
                .partition(|path| PreviewKind::of(path) == PreviewKind::Image);
            let thumbnails: Vec<AnyElement> = pictures
                .iter()
                .enumerate()
                .map(|(n, path)| {
                    attachment_thumbnail(
                        SharedString::from(format!("sent-picture-{item}-{n}")),
                        path,
                        previews,
                        cx,
                    )
                })
                .collect();
            v_flex()
                .items_end()
                .gap_1p5()
                .pt_1()
                .when(!thumbnails.is_empty(), |message| {
                    message.child(
                        h_flex()
                            .max_w(px(READING_WIDTH * 0.8))
                            .flex_wrap()
                            .justify_end()
                            .gap_1p5()
                            .children(thumbnails),
                    )
                })
                .when(!text.is_empty(), |message| {
                    message.child(
                        div()
                            .max_w(px(READING_WIDTH * 0.8))
                            .px_3p5()
                            .py_2()
                            .rounded_xl()
                            .bg(cx.theme().secondary)
                            .text_color(cx.theme().secondary_foreground)
                            .child(text.to_owned()),
                    )
                })
                .when(!files.is_empty(), |message| {
                    message.child(
                        h_flex()
                            .max_w(px(READING_WIDTH * 0.8))
                            .flex_wrap()
                            .justify_end()
                            .gap_1p5()
                            .children(files.iter().enumerate().map(|(n, path)| {
                                attachment_chip(
                                    SharedString::from(format!("sent-{item}-{n}")),
                                    path,
                                    ChipAction::Open,
                                    cx,
                                )
                            })),
                    )
                })
                .into_any_element()
        }
        Author::Claude => TextView::markdown(("message", item), text.to_owned())
            .selectable(true)
            .into_any_element(),
    }
}

/// The row that stands for a finished turn's work: what it came to, and a
/// click opens or folds its steps.
fn work_row(
    view: &Entity<TaskView>,
    turn: usize,
    summary: &WorkSummary,
    open: bool,
    cx: &App,
) -> AnyElement {
    let view = view.downgrade();
    no_text_selection(h_flex().id(("work", turn)))
        .h(px(TOOL_ROW_HEIGHT))
        .gap_2()
        .px_2p5()
        .rounded_lg()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(cx.theme().muted.opacity(0.5))
                .text_color(cx.theme().foreground)
        })
        .on_click(move |_, _, cx| {
            let _gone = view.update(cx, |view, cx| view.toggle_turn(turn, cx));
        })
        .child(
            Icon::new(if open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .small(),
        )
        .child(
            h_flex()
                .gap_1()
                .child(summary.headline())
                .children(summary.failures().map(|failures| {
                    div()
                        .text_color(cx.theme().danger)
                        .child(format!("· {failures}"))
                })),
        )
        .into_any_element()
}

/// The row under everything while Claude is at work: what it's doing and
/// for how long the turn has run, so a quiet minute reads as work going on.
fn working_row(view: &Entity<TaskView>, cx: &App) -> AnyElement {
    let model = view.read(cx).model.read(cx);
    let live = model.is_on_a_turn();
    let activity = activity(model.timeline(), live, model.is_sending());
    let began = turn_began(model.timeline()).filter(|_| live);
    let waiting = activity == Activity::Waiting;
    let marker = if waiting {
        Icon::new(IconName::Bell)
            .small()
            .text_color(brand())
            .into_any_element()
    } else {
        Spinner::new().small().color(brand()).into_any_element()
    };
    let label = div()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().foreground)
        .child(activity.label());
    let label = if waiting {
        label.into_any_element()
    } else {
        label
            .with_animation(
                "working-breath",
                Animation::new(BREATH).repeat(),
                |label, delta| label.opacity(breath(delta)),
            )
            .into_any_element()
    };
    no_text_selection(h_flex().id("working"))
        .h(px(TOOL_ROW_HEIGHT))
        .px_2p5()
        .gap_2()
        .text_sm()
        .child(marker)
        .child(h_flex().gap_1().child(label).children(began.map(|began| {
            div()
                .text_color(cx.theme().muted_foreground)
                .child(format!("· {}", elapsed(now_ms().saturating_sub(began))))
        })))
        .into_any_element()
}

/// How visible the working row's words are, `delta` of the way through a
/// breath: fully at the start and end, a little more than half midway.
fn breath(delta: f32) -> f32 {
    let depth = (delta * std::f32::consts::TAU).cos().mul_add(0.5, 0.5);
    depth.mul_add(0.45, 0.55)
}

/// A tool call, at `item` in the timeline; `cut_off` when its turn ended
/// before its result came.
fn tool_row(
    view: &Entity<TaskView>,
    item: usize,
    tool: &ToolCall,
    expanded: bool,
    cut_off: bool,
    cx: &App,
) -> AnyElement {
    let state: AnyElement = match &tool.result {
        None if cut_off => Icon::new(IconName::Ban)
            .small()
            .text_color(cx.theme().muted_foreground)
            .into_any_element(),
        None => Spinner::new().xsmall().into_any_element(),
        Some(result) if result.failed => Icon::new(IconName::CircleX)
            .small()
            .text_color(cx.theme().danger)
            .into_any_element(),
        Some(_) => Icon::new(IconName::Check)
            .small()
            .text_color(cx.theme().success)
            .into_any_element(),
    };
    let call = tool.call.clone();
    let view = view.downgrade();
    v_flex()
        .rounded_lg()
        .bg(cx.theme().muted.opacity(0.5))
        .text_sm()
        .child(
            h_flex()
                .id(("tool", item))
                .h(px(TOOL_ROW_HEIGHT))
                .gap_2()
                .px_2p5()
                .cursor_pointer()
                .rounded_lg()
                .hover(|style| style.bg(cx.theme().muted.opacity(0.8)))
                .on_click(move |_, _, cx| {
                    let _gone = view.update(cx, |view, cx| view.toggle_tool(&call, cx));
                })
                .child(
                    Icon::new(tool_icon(&tool.tool))
                        .small()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(tool.tool.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(tool.summary()),
                )
                .child(state)
                .child(
                    Icon::new(if expanded {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .small()
                    .text_color(cx.theme().muted_foreground),
                ),
        )
        .when(expanded, |row| {
            row.child(
                v_flex()
                    .gap_2()
                    .px_2p5()
                    .pt_0p5()
                    .pb_2p5()
                    .child(code_block("Input", &tool.input, cx))
                    .children(
                        tool.result
                            .as_ref()
                            .map(|result| code_block("Result", &result.output, cx)),
                    ),
            )
        })
        .into_any_element()
}

fn code_block(label: &'static str, text: &str, cx: &App) -> impl IntoElement {
    v_flex().gap_1().child(heading(label, cx)).child(
        div()
            .px_2p5()
            .py_2()
            .rounded_md()
            .bg(cx.theme().background)
            .border_1()
            .border_color(cx.theme().border)
            .font_family(cx.theme().mono_font_family.clone())
            .text_xs()
            .child(shortened(text)),
    )
}

/// What a local slash command printed: quieter than Claude's answers and
/// set off from them by a rule, under the command's name. Its text is
/// selectable, as a message's is.
fn command_output(item: usize, command: Option<&str>, text: &str, cx: &App) -> AnyElement {
    let label = command.map_or_else(|| "Command output".to_owned(), |name| format!("/{name}"));
    v_flex()
        .gap_1p5()
        .pl_3()
        .border_l_2()
        .border_color(cx.theme().border)
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(
            div()
                .text_xs()
                .font_family(cx.theme().mono_font_family.clone())
                .child(label),
        )
        .child(TextView::markdown(("command-output", item), text.to_owned()).selectable(true))
        .into_any_element()
}

fn notice_row(text: &str, cx: &App) -> AnyElement {
    h_flex()
        .gap_3()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(div().flex_1().h(px(1.)).bg(cx.theme().border))
        .child(text.to_owned())
        .child(div().flex_1().h(px(1.)).bg(cx.theme().border))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::breath;

    #[test]
    fn the_working_words_breathe_between_half_and_full() {
        assert!((breath(0.) - 1.).abs() < 1e-6);
        assert!((breath(0.5) - 0.55).abs() < 1e-6);
        assert!((breath(1.) - 1.).abs() < 1e-6);
    }
}
