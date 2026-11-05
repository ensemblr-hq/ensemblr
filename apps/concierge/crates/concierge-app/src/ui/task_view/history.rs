//! The rows of the Task's history: messages, tool calls, answered
//! Questions, a finished turn's folded work, Subagent cards
//! (`task_view::subagents`), each turn's Outputs, the answer Claude is
//! writing, the user's messages the daemon doesn't have yet, and the row
//! that says Claude is at work.

use concierge_client::Author;
use std::rc::Rc;
use std::time::Duration;

use concierge_client::NoticeRemedy;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::status_mark::{self as marks, Shape, Tone};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled, WeakEntity, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::file_menu::tool_file;
use crate::model::rows::{Activity, OutputFile, Row, WorkSummary, activity, elapsed, turn_began};
use crate::model::subagents::SubagentState;
use crate::model::timeline::{Item, ToolCall};
use crate::state::app::AppState;
use crate::state::task::{Refused, TaskModel};
use crate::ui::file_menu::{FileTarget, MenuHost, with_menu};
use crate::ui::keyboard::Reach as _;
use crate::ui::markdown;
use crate::ui::parts::{heading, no_text_selection, tool_icon};
use crate::ui::previews::{Toggle, ToggleLines, outputs_block};
use crate::ui::task_view::answered::answered_questions;
use crate::ui::task_view::menu::message_row;
use crate::ui::task_view::message::{
    Files, HELD_HERE, command_output, held_label, held_message, message, pending_message,
};
use crate::ui::task_view::permission::permission_line;
use crate::ui::task_view::subagents::{Card, subagent_card, subagent_end};
use crate::ui::task_view::{ROW_GAP, TaskView, elsewhere_label, readable, shortened};

/// The height of a tool call's row, of a finished turn's work row and of a
/// Subagent card.
pub(super) const TOOL_ROW_HEIGHT: f32 = 30.;

/// How far a row's padding reaches into the gutter, so its icon lines up
/// with the answer's text.
const TOOL_ROW_INSET: f32 = ensemblr_ui::space::INLINE;

/// How far a finished turn's opened steps sit in from its work row.
const STEP_INDENT: f32 = ensemblr_ui::space::STACK;

/// The shortest a notice's rules get beside a notice that wraps.
const NOTICE_RULE: f32 = 24.;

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
        Row::Item { step: true, .. } | Row::Tool { step: true, .. } | Row::SubagentEnd { .. }
    );
    // A message's row takes its menu and notes the pointer over it.
    let message_at = match row {
        Row::Item { item, .. } if has_text(&view, item, cx) => Some(item),
        _ => None,
    };
    let content = row_content(&view, index, row, cx);
    let (turn_starts, run_goes_on) = spacing(&view, index, cx);
    let row = h_flex()
        .w_full()
        .justify_center()
        .px_6()
        .when(index == 0, Styled::pt_5)
        // A turn opens with room above it; a run of tool calls holds
        // together as one quiet block.
        .when(index > 0 && turn_starts, |row| row.pt(px(TURN_GAP - ROW_GAP)))
        .when(run_goes_on, |row| row.mb(px(TOOL_GAP - ROW_GAP)))
        .text_reading()
        .child(readable(if step { step_row(content, cx) } else { content }));
    match message_at {
        Some(item) => message_row(row, &view, item, cx),
        None => row.into_any_element(),
    }
}

/// What the row at `index`, `row`, draws, before the history's spacing and
/// width.
fn row_content(view: &Entity<TaskView>, index: usize, row: Row, cx: &mut App) -> AnyElement {
    match row {
        Row::Item { item, answer, .. } => item_row(view, item, answer, cx),
        Row::Tool {
            item,
            open,
            cut_off,
            ..
        } => {
            let model = view.read(cx).model.read(cx);
            match model.timeline().items().get(item) {
                Some(Item::Tool(tool)) => tool_row(view, item, tool, open, cut_off, cx),
                _ => div().into_any_element(),
            }
        }
        Row::Subagent {
            item,
            state,
            tools,
            open,
            stacked,
        } => subagent_card(
            view,
            item,
            Card {
                state,
                tools,
                open,
                stacked,
            },
            cx,
        ),
        Row::SubagentEnd { item, state } => subagent_end(view, item, state, cx),
        Row::Work {
            turn,
            summary,
            open,
        } => work_row(view, turn, &summary, open, cx),
        Row::Outputs { turn, files } => outputs_row(view, index, turn, &files, cx),
        Row::Partial => {
            let model = view.read(cx).model.read(cx);
            let partial = model.timeline().partial().unwrap_or_default().to_owned();
            TextView::markdown("partial", partial)
                .plugin(markdown::History)
                .into_any_element()
        }
        Row::Pending { id, .. } => pending_message(view, id, cx),
        Row::Elsewhere { machine, by } => elsewhere_row(&machine, by.as_deref(), cx),
        Row::Held { text, attachments } => {
            held_message(view, index, (&text, &attachments), held_wait(view, cx), cx)
        }
        Row::Working => working_row(view, cx),
        Row::Asking => view.read(cx).questions.clone().into_any_element(),
    }
}

/// A turn's Outputs, their text previews opened and closed in the view.
fn outputs_row(
    view: &Entity<TaskView>,
    index: usize,
    turn: usize,
    files: &[OutputFile],
    cx: &mut App,
) -> AnyElement {
    let previews = view.read(cx).previews.clone();
    let weak = view.downgrade();
    let toggle_lines: ToggleLines = Rc::new(move |path, toggle, cx| {
        let _gone = weak.update(cx, |view, cx| match toggle {
            Toggle::Lines => view.toggle_lines(turn, path, cx),
            Toggle::Source => view.toggle_source(turn, path, cx),
        });
    });
    let model = view.read(cx).model.read(cx);
    let (app, elsewhere) = (model.app().clone(), model.elsewhere_files().clone());
    outputs_block(
        index,
        files,
        (&previews, &elsewhere),
        &toggle_lines,
        &app,
        cx,
    )
}

/// A spinner beside the history's muted words, in px.
const SPINNER: f32 = 14.;

/// The space above a user's message, which opens a turn.
const TURN_GAP: f32 = 32.;

/// The space between two tool calls in a row.
const TOOL_GAP: f32 = 4.;

/// Whether the row at `index` opens a turn (a message from the user), and
/// whether it is a tool call another tool call follows.
fn spacing(view: &Entity<TaskView>, index: usize, cx: &App) -> (bool, bool) {
    let this = view.read(cx);
    let items = this.model.read(cx).timeline().items();
    let opens = match this.shown.get(index) {
        Some(Row::Item { item, .. }) => matches!(
            items.get(*item),
            Some(Item::Message {
                author: Author::User,
                ..
            })
        ),
        Some(Row::Pending { .. } | Row::Held { .. }) => true,
        _ => false,
    };
    let is_tool = |row: Option<&Row>| matches!(row, Some(Row::Tool { open: false, .. }));
    let run = is_tool(this.shown.get(index)) && is_tool(this.shown.get(index + 1));
    (opens, run)
}

/// Whether the item at `item` is a message or a command's output with text
/// to select.
fn has_text(view: &Entity<TaskView>, item: usize, cx: &App) -> bool {
    match view.read(cx).model.read(cx).timeline().items().get(item) {
        Some(Item::Message { text, .. }) => !text.is_empty(),
        Some(Item::CommandOutput { .. }) => true,
        _ => false,
    }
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

/// A message or a notice; `answer` when it is Claude's answer to a turn
/// that is over. Elements that keep state between frames, such as a
/// message's text and its selection, are keyed by the item, not the row:
/// rows move when a turn folds or opens.
fn item_row(view: &Entity<TaskView>, item: usize, answer: bool, cx: &mut App) -> AnyElement {
    let this = view.read(cx);
    match this.model.read(cx).timeline().items().get(item).cloned() {
        Some(Item::Message {
            author,
            text,
            attachments,
            mentions,
            sender,
        }) => {
            let files = Files {
                attachments: &attachments,
                mentions: &mentions,
            };
            message(
                view,
                item,
                (author, sender.as_deref()),
                &text,
                files,
                answer,
                cx,
            )
        }
        Some(Item::Notice { text, remedy }) => {
            let model = this.model.read(cx);
            // A turn the user picked up again needs no second Continue.
            let remedy = remedy.filter(|remedy| {
                !matches!(remedy, NoticeRemedy::Continue)
                    || !model.timeline().user_wrote_after(item)
            });
            let targets = Targets {
                app: model.app().downgrade(),
                task: this.model.downgrade(),
            };
            notice_row(item, &text, remedy, targets, cx)
        }
        Some(Item::CommandOutput { command, text }) => {
            command_output(view, item, command.as_deref(), &text, cx)
        }
        Some(Item::Questions(asked)) => {
            answered_questions(&asked, this.model.read(cx).harness().agent(), cx)
        }
        Some(Item::Permission(line)) => permission_line(item, &line, cx),
        Some(Item::Tool(_) | Item::Output { .. }) | None => div().into_any_element(),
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
    no_text_selection(h_flex().id(("work", turn)).reachable())
        .debug_selector(move || format!("work-{turn}"))
        .h(px(TOOL_ROW_HEIGHT))
        .mx(px(-TOOL_ROW_INSET))
        .gap_2()
        .px(px(TOOL_ROW_INSET))
        .rounded_lg()
        .text_body()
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
                .flex_1()
                .min_w_0()
                .gap_1()
                // The headline gives way only once the failure after it has
                // nothing left.
                .child(div().min_w_0().truncate().child(summary.headline()))
                .children(summary.failure().map(|failure| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(cx.theme().danger)
                        .child(format!("· {failure}"))
                })),
        )
        .into_any_element()
}

/// The row under everything while Claude is at work: what it's doing and
/// for how long the turn has run, so a quiet minute reads as work going on.
fn working_row(view: &Entity<TaskView>, cx: &App) -> AnyElement {
    let model = view.read(cx).model.read(cx);
    let live = model.is_on_a_turn();
    let activity = activity(model.timeline(), live);
    let began = turn_began(model.timeline()).filter(|_| live);
    let waiting = activity == Activity::Waiting;
    let marker = if waiting {
        marks::mark(Shape::Diamond, Tone::Needs, cx).into_any_element()
    } else {
        marks::spinner(SPINNER, cx.theme().muted_foreground).into_any_element()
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
        .mx(px(-TOOL_ROW_INSET))
        .px(px(TOOL_ROW_INSET))
        .gap_2()
        .text_body()
        .child(marker)
        .child(h_flex().gap_1().child(label).children(began.map(|began| {
            div().text_color(cx.theme().muted_foreground).child(format!(
                "· {}",
                elapsed(ensemblr_ui::clock::now_ms(cx).saturating_sub(began))
            ))
        })))
        .into_any_element()
}

/// The row under the history while another Machine runs a turn in the
/// Task: it looks like the working row, quieter, and says whose turn it is.
fn elsewhere_row(machine: &str, by: Option<&str>, cx: &App) -> AnyElement {
    no_text_selection(h_flex().id("elsewhere-row"))
        .debug_selector(|| "elsewhere-row".to_owned())
        .h(px(TOOL_ROW_HEIGHT))
        .px_2()
        .gap_2()
        .text_body()
        .child(marks::spinner(SPINNER, cx.theme().muted_foreground))
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .child(elsewhere_label(machine, by)),
        )
        .into_any_element()
}

/// What the held messages wait for: the Machine that runs a turn in the
/// Task, while one does; this Task's own turn, which an Ensemblr agent's
/// message waits for (ADR 0124); else the Machine, when the daemon hasn't
/// said.
fn held_wait(view: &Entity<TaskView>, cx: &App) -> String {
    let model = view.read(cx).model.read(cx);
    if let Some(machine) = model.timeline().elsewhere() {
        return held_label(machine);
    }
    if model.info().is_some_and(|task| task.status.is_busy()) {
        return HELD_HERE.to_owned();
    }
    held_label("the other Machine")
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
    // A call that failed or was refused is marked quietly: Claude usually
    // gets past it, and the work row says so when it didn't.
    let prompts = view.read(cx).model.read(cx).timeline().prompts();
    let state = match &tool.result {
        None if cut_off => state_mark(SubagentState::Stopped, cx),
        None if tool.awaits_approval(prompts) => approval_mark(cx),
        None => state_mark(SubagentState::Running, cx),
        Some(result) if result.refused => quiet_mark(IconName::Ban, cx),
        Some(result) if result.failed => quiet_mark(IconName::CircleX, cx),
        // Done is the usual end: a muted check, so only a call that still
        // runs or waits draws the eye.
        Some(_) => quiet_mark(IconName::Check, cx),
    };
    let call = tool.call.clone();
    let app = view.read(cx).model.read(cx).app().clone();
    let view = view.downgrade();
    let card = v_flex()
        .id(("tool-card", item))
        // The row's icon lines up with the answer's text; its padding and
        // hover reach into the gutter.
        .mx(px(-TOOL_ROW_INSET))
        .rounded_lg()
        .when(expanded, |card| card.bg(cx.theme().muted.opacity(0.5)))
        // Secondary to the answer: the small size, so a run of calls reads
        // as one quiet block.
        .text_small()
        .child(
            h_flex()
                .id(("tool", item))
                .reachable()
                .h(px(TOOL_ROW_HEIGHT))
                .gap_2()
                .px(px(TOOL_ROW_INSET))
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
                        .min_w_0()
                        .truncate()
                        .text_color(cx.theme().muted_foreground)
                        .child(tool.label()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_small()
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
                    .px_2()
                    .pt_0p5()
                    .pb_3()
                    .child(code_block("Input", &tool.input, cx))
                    .children(
                        tool.result
                            .as_ref()
                            .map(|result| code_block("Result", &result.output, cx)),
                    ),
            )
        });
    // A call that read, wrote or edited a file has the file's menu.
    match tool_file(&tool.tool, &tool.input) {
        Some(path) => with_menu(card, FileTarget::of(&path), MenuHost::Own, &app),
        None => card.into_any_element(),
    }
}

/// How a tool call or a Subagent ended, or a spinner while it runs.
pub(super) fn state_mark(state: SubagentState, cx: &App) -> AnyElement {
    let (shape, tone) = match state {
        SubagentState::Running => (Shape::Working, Tone::Ink),
        SubagentState::Stopped => (Shape::Ring, Tone::Idle),
        SubagentState::Failed => (Shape::Triangle, Tone::Failed),
        SubagentState::Done => (Shape::Check, Tone::Finished),
    };
    marks::mark(shape, tone, cx).into_any_element()
}

/// A tool call that hasn't run because it waits for the user to allow it:
/// the bell and the words the header's mark uses, in the brand's color.
fn approval_mark(cx: &App) -> AnyElement {
    // The card under the history asks; the row says it waits on it, with
    // the card's needs-you mark so the two read as one.
    h_flex()
        .flex_none()
        .gap_2()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(marks::mark(Shape::Diamond, Tone::Needs, cx))
        .child("Waiting for you")
        .into_any_element()
}

/// `icon` in the muted text color, for how a tool call ended when that
/// needs no attention.
fn quiet_mark(icon: IconName, cx: &App) -> AnyElement {
    Icon::new(icon)
        .small()
        .text_color(cx.theme().muted_foreground)
        .into_any_element()
}

fn code_block(label: &'static str, text: &str, cx: &App) -> impl IntoElement {
    v_flex().gap_1().child(heading(label, cx)).child(
        div()
            .px_2()
            .py_2()
            .rounded_md()
            .bg(cx.theme().background)
            .border_1()
            .border_color(cx.theme().border)
            .font_family(cx.theme().mono_font_family.clone())
            .text_small()
            .child(shortened(text)),
    )
}

/// What a notice's link acts on: the app for a section of Settings, the
/// Task for a message.
struct Targets {
    app: WeakEntity<AppState>,
    task: WeakEntity<TaskModel>,
}

/// The message the Continue link of a notice sends, which picks a stopped
/// turn up again.
const CONTINUE: &str = "Continue";

/// A notice at `item`, between two rules. A long one wraps, centred, and
/// leaves the rules a stub either side. Only the column takes `min_w_0`:
/// on the text inside it, a min-content probe would wrap the text to
/// nothing, and the text keeps that size (`docs/gpui.md`).
fn notice_row(
    item: usize,
    text: &str,
    remedy: Option<NoticeRemedy>,
    targets: Targets,
    cx: &App,
) -> AnyElement {
    let rule = || {
        div()
            .flex_1()
            .min_w(px(NOTICE_RULE))
            .h(px(1.))
            .bg(cx.theme().border)
    };
    let link = remedy.map(|remedy| {
        let label = match &remedy {
            NoticeRemedy::NetworkSettings { .. } => "Open network settings",
            NoticeRemedy::Connectors { .. } => "Open Connectors",
            NoticeRemedy::Continue => CONTINUE,
        };
        let Targets { app, task } = targets;
        div()
            .debug_selector(move || format!("notice-remedy-{item}"))
            .child(
                Button::new(("notice-remedy", item))
                    .link()
                    .dense()
                    .label(label)
                    .on_click(move |_, _, cx| match remedy.clone() {
                        NoticeRemedy::NetworkSettings { refused } => {
                            let _gone = app.update(cx, |app, cx| {
                                app.open_network_settings(refused, cx);
                            });
                        }
                        NoticeRemedy::Connectors { connectors } => {
                            let _gone = app.update(cx, |app, cx| {
                                app.open_connectors_settings(connectors, cx);
                            });
                        }
                        NoticeRemedy::Continue => {
                            let _gone = task.update(cx, |task, cx| {
                                task.send(
                                    CONTINUE.to_owned(),
                                    Vec::new(),
                                    Refused::StaysInHistory,
                                    cx,
                                );
                            });
                        }
                    }),
            )
    });
    h_flex()
        .gap_3()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(rule())
        .child(
            v_flex()
                .min_w_0()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .debug_selector(move || format!("notice-{item}"))
                        .text_center()
                        .child(text.to_owned()),
                )
                .children(link),
        )
        .child(rule())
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
