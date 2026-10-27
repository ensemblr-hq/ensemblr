//! A Subagent's card (Concierge's `ui/task_view/subagents.rs`, on the
//! surface step): its mark, what it was asked, its kind, how many tools it
//! called and how long it took. Subagents started together share one frame,
//! split by hairlines. Opened, its steps as ledger lines, then its result as
//! Markdown. A finished Subagent's mark is the check in ink.

use ensemblr_core::timeline::{EntryKind, SubagentOutcome, TimelineEntry, TimelineSeq};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};
use serde_json::Value;

use super::frame::{self, SMALL};
use super::text::last_sentence;
use super::tool::{self, Status};
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::rows::EntryRow;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::timeline as words;

/// A card's header height.
const HEADER: f32 = 36.;
/// The part of a card's row its result is, in the timeline's text cache.
const RESULT_PART: u32 = 1;
/// How far back a card looks for the call that launched it.
const LAUNCH_SEARCH: usize = 8;

/// Where a Subagent stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Running,
    Ended(SubagentOutcome),
}

impl State {
    /// The Subagent's state from its explicit end, or from whether its
    /// owning turn still runs when no end arrived.
    fn of(end: Option<SubagentOutcome>, turn: u32, running: Option<u32>) -> Self {
        end.map_or_else(
            || {
                if running == Some(turn) {
                    Self::Running
                } else {
                    Self::Ended(SubagentOutcome::Stopped)
                }
            },
            Self::Ended,
        )
    }
}

/// The card of the Subagent the call `call` started.
pub(super) fn card(
    entry: &EntryRow,
    call: &str,
    description: &str,
    timeline: &Entity<SessionTimeline>,
    cx: &mut App,
) -> AnyElement {
    let seq = entry.entry.seq;
    let read = timeline.read(cx);
    let open = frame::toggled(read, seq);
    let (above, below) = stacked(read.rows(), seq);
    let kind = launch(read.rows(), seq, call)
        .and_then(|input| input.get("subagent_type").and_then(Value::as_str))
        .map(str::to_owned);
    let end = entry
        .followers
        .iter()
        .find_map(|follower| match &follower.kind {
            EntryKind::SubagentEnded {
                outcome, summary, ..
            } => Some((follower.at, *outcome, summary.as_str())),
            _ => None,
        });
    let state = State::of(
        end.map(|(_, outcome, _)| outcome),
        entry.entry.turn,
        frame::running_turn(read),
    );
    let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
    let calls = entry
        .steps
        .iter()
        .filter(|step| matches!(step.kind, EntryKind::ToolCall { .. }))
        .count();
    let facts = card_facts(calls, state, entry.entry.at, end.map(|(at, ..)| at), now);
    let theme = cx.theme();
    let header = h_flex()
        .id(("subagent", seq.0))
        .group(frame::LINE_GROUP)
        .h(px(HEADER))
        .gap_2()
        .px_2p5()
        .cursor_pointer()
        .hover(|style| style.bg(theme.list_hover))
        .text_sm()
        .child(mark(state, cx))
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(description.to_owned()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(SMALL))
                .text_color(theme.muted_foreground)
                .children(kind),
        )
        .child(frame::figure(facts, cx))
        .child(frame::chevron(open, cx));
    let header = {
        let timeline = timeline.downgrade();
        header.on_click(move |_, _, cx| {
            let _gone = timeline.update(cx, |timeline, cx| timeline.toggle(seq, cx));
        })
    };
    let body = open.then(|| {
        let result = end
            .map(|(_, _, summary)| summary)
            .filter(|summary| !summary.is_empty());
        opened(entry, state, result, timeline, cx)
    });
    let theme = cx.theme();
    v_flex()
        .w_full()
        .overflow_hidden()
        .bg(theme.background)
        .border_color(theme.border)
        .border_l_1()
        .border_r_1()
        .border_b_1()
        .when(!above, |card| card.border_t_1().rounded_t_lg())
        .when(!below, gpui::Styled::rounded_b_lg)
        .child(header)
        .children(body)
        .into_any_element()
}

/// A card's mark: working, the ink check, the ring of one that was
/// stopped, or the triangle.
fn mark(state: State, cx: &App) -> AnyElement {
    match state {
        State::Running => frame::working(cx),
        State::Ended(SubagentOutcome::Completed) => frame::done_mark(cx),
        State::Ended(SubagentOutcome::Stopped) => frame::pending_mark(cx),
        State::Ended(SubagentOutcome::Failed) => frame::failed_mark(cx),
    }
}

/// What an open card shows under its header: its steps, then its result.
fn opened(
    entry: &EntryRow,
    state: State,
    result: Option<&str>,
    timeline: &Entity<SessionTimeline>,
    cx: &mut App,
) -> AnyElement {
    let running = (state == State::Running).then_some(entry.entry.turn);
    let steps: Vec<AnyElement> = entry
        .steps
        .iter()
        .filter_map(|step| step_line(step, &entry.steps, running, cx))
        .collect();
    let seq = entry.entry.seq;
    let tail = match (result, state) {
        (Some(result), _) => {
            let state = timeline.update(cx, |timeline, cx| {
                timeline.text(seq, RESULT_PART, result, cx)
            });
            v_flex()
                .gap_0p5()
                .child(
                    div()
                        .text_size(px(SMALL))
                        .text_color(cx.theme().muted_foreground)
                        .child(words::RESULT),
                )
                .child(
                    div().text_size(px(frame::READ)).line_height(px(20.)).child(
                        TextView::new(&state)
                            .selectable(true)
                            .plugin(ensemblr_ui::markdown::Claude),
                    ),
                )
                .into_any_element()
        }
        (None, State::Ended(SubagentOutcome::Stopped | SubagentOutcome::Failed)) => {
            quiet(words::STOPPED_EARLY, cx)
        }
        (None, _) if steps.is_empty() => quiet(words::NOTHING_YET, cx),
        (None, _) => gpui::Empty.into_any_element(),
    };
    v_flex()
        .border_t_1()
        .border_color(cx.theme().border)
        .px_1()
        .pt_1()
        .pb_2()
        .children(steps)
        .child(div().pl(px(frame::INDENT)).pr_2p5().pt_1().child(tail))
        .into_any_element()
}

/// One of a Subagent's steps: a call as a ledger line, its words as one
/// quiet line.
fn step_line(
    step: &TimelineEntry,
    steps: &[TimelineEntry],
    running: Option<u32>,
    cx: &App,
) -> Option<AnyElement> {
    let id = ("subagent-step", step.seq.0);
    match &step.kind {
        EntryKind::ToolCall { call, tool, input } => {
            let results: Vec<TimelineEntry> = steps
                .iter()
                .filter(|other| {
                    matches!(&other.kind, EntryKind::ToolResult { call: of, .. } if of == call)
                })
                .cloned()
                .collect();
            let status = Status::of(step, &results, running);
            Some(
                tool::ledger_line(id, tool, input, status, None, cx)
                    .h(px(24.))
                    .into_any_element(),
            )
        }
        EntryKind::Text { text, .. } => Some(
            frame::line(id, cx)
                .h(px(24.))
                .child(frame::icon(IconName::Bot, cx))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(last_sentence(text).to_owned()),
                )
                .into_any_element(),
        ),
        _ => None,
    }
}

/// A sentence where an open card has nothing more to show.
fn quiet(text: &'static str, cx: &App) -> AnyElement {
    div()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

/// A card's step count and duration. Without a terminal event there is no
/// honest duration to show once the owning turn has stopped.
fn card_facts(
    calls: usize,
    state: State,
    started_at: i64,
    ended_at: Option<i64>,
    now: i64,
) -> String {
    let steps = words::steps(calls);
    let elapsed = match (ended_at, state) {
        (Some(ended_at), _) => Some(ended_at - started_at),
        (None, State::Running) => Some(now - started_at),
        (None, State::Ended(_)) => None,
    };
    elapsed.map_or(steps.clone(), |elapsed| {
        format!("{steps} · {}", words::duration(elapsed))
    })
}

/// Whether the card of `seq` stacks under a card and over one: Subagents
/// started together share a frame.
fn stacked(rows: &[Row], seq: TimelineSeq) -> (bool, bool) {
    let shown: Vec<(TimelineSeq, bool)> = rows
        .iter()
        .filter_map(|row| match row {
            Row::Entry(entry) => match &entry.entry.kind {
                EntryKind::ToolCall { tool, .. } if tool::is_shown_elsewhere(tool) => None,
                EntryKind::ToolResult { .. }
                | EntryKind::SubagentEnded { .. }
                | EntryKind::ApprovalWithdrawn { .. }
                | EntryKind::ApprovalAnswered { .. }
                | EntryKind::QuestionAnswered { .. } => None,
                EntryKind::SubagentStarted { .. } => Some((entry.entry.seq, true)),
                _ => Some((entry.entry.seq, false)),
            },
            _ => None,
        })
        .collect();
    let Some(at) = shown.iter().position(|(shown, _)| *shown == seq) else {
        return (false, false);
    };
    let is_card = |at: Option<usize>| {
        at.and_then(|at| shown.get(at))
            .is_some_and(|(_, card)| *card)
    };
    (is_card(at.checked_sub(1)), is_card(Some(at + 1)))
}

/// The input of the call `call` that launched the card at `seq`: its kind
/// is there.
fn launch<'a>(rows: &'a [Row], seq: TimelineSeq, call: &str) -> Option<&'a Value> {
    rows.iter()
        .rev()
        .filter_map(|row| match row {
            Row::Entry(entry) if entry.entry.seq < seq => Some(&entry.entry),
            _ => None,
        })
        .take(LAUNCH_SEARCH)
        .find_map(|entry| match &entry.kind {
            EntryKind::ToolCall {
                call: launched,
                input,
                ..
            } if launched == call => Some(input),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unfinished_subagent_is_stopped_after_its_turn_ends() {
        assert_eq!(
            State::of(None, 4, None),
            State::Ended(SubagentOutcome::Stopped)
        );
    }

    #[test]
    fn an_unfinished_subagent_runs_with_its_turn() {
        assert_eq!(State::of(None, 4, Some(4)), State::Running);
    }

    #[test]
    fn an_explicit_subagent_outcome_wins() {
        assert_eq!(
            State::of(Some(SubagentOutcome::Completed), 4, Some(4)),
            State::Ended(SubagentOutcome::Completed)
        );
    }

    #[test]
    fn an_implicitly_stopped_subagent_has_no_made_up_duration() {
        assert_eq!(
            card_facts(
                2,
                State::Ended(SubagentOutcome::Stopped),
                1_000,
                None,
                9_000
            ),
            words::steps(2)
        );
    }
}
