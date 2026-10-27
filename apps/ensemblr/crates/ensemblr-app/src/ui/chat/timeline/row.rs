//! Every timeline row's look (phase 8, Builder B; the plan's §1.1 and
//! §1.4, `docs/plan/ensemblr/design/timeline.md`): one exhaustive match on
//! [`Row`] and the entry's kind, so a new kind doesn't compile until it has
//! a look; phase 11's plan submission adds one arm. A user prompt is shown
//! verbatim, clamped with Show more; assistant text is Markdown; thinking,
//! tool calls, task lists of finished turns and Subagent cards collapse;
//! resolved approvals and answered Questions are one line; a failure says
//! what happened in the app's words, with only the recoveries it earns
//! (`model::chat::failure`). Builder B's private views go in `row/`.

mod failure;
mod frame;
mod live;
mod menu;
mod prompt;
mod resolved;
mod subagent;
mod tasks;
mod text;
mod tool;

use gpui::{AnyElement, App, Entity, IntoElement as _, Window};

use ensemblr_core::timeline::EntryKind;

use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::rows::EntryRow;
use crate::state::chat::timeline::SessionTimeline;

pub(crate) use frame::{reach, tabular};
pub(crate) use tool::input_text;

/// The row `row` of `timeline`, as the list draws it.
pub(crate) fn row(
    row: &Row,
    timeline: &Entity<SessionTimeline>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let place = frame::Place::of(row, timeline.read(cx));
    let body = match row {
        Row::LoadingOlder => Some(live::loading_older(cx)),
        Row::Entry(entry) => entry_row(entry, timeline, window, cx),
        Row::Pending { id, message } => Some(prompt::pending(*id, message, timeline, cx)),
        Row::Live => live::live(timeline, cx),
    };
    match body {
        Some(body) => place.wrap(body),
        None => gpui::Empty.into_any_element(),
    }
}

/// The row of one top-level entry; `None` for an entry that only
/// completes another, whose start the window doesn't hold.
fn entry_row(
    entry: &EntryRow,
    timeline: &Entity<SessionTimeline>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    match &entry.entry.kind {
        EntryKind::UserPrompt { .. } => prompt::prompt(entry, timeline, cx),
        EntryKind::Text { text, incomplete } => Some(text::answer(
            entry.entry.seq,
            text,
            *incomplete,
            timeline,
            cx,
        )),
        EntryKind::Thinking { text, .. } => Some(text::thinking(entry, text, timeline, cx)),
        EntryKind::ToolCall { tool, .. } if tool::is_shown_elsewhere(tool) => None,
        EntryKind::ToolCall { tool, input, .. } => {
            Some(tool::call(entry, (tool, input), timeline, cx))
        }
        EntryKind::SubagentStarted { call, description } => {
            Some(subagent::card(entry, call, description, timeline, cx))
        }
        EntryKind::TaskList { items } => Some(tasks::list(entry, items, timeline, cx)),
        EntryKind::ApprovalRequested {
            request,
            tool,
            input,
            ..
        } => Some(resolved::approval(
            entry,
            (request, tool, input),
            timeline,
            cx,
        )),
        EntryKind::ToolRefused { tool, .. } => Some(failure::refused(entry, tool, timeline, cx)),
        EntryKind::QuestionAsked { request, questions } => Some(resolved::questions(
            entry,
            (request, questions),
            timeline,
            cx,
        )),
        EntryKind::Notice { notice } => Some(resolved::notice(*notice, cx)),
        // Phase 11's, Builder A's.
        EntryKind::Plan { .. } => crate::ui::agent::modes::plan_card(entry, timeline, cx),
        EntryKind::PlanDecided { decision } => crate::ui::agent::modes::plan_decided(*decision, cx),
        EntryKind::Failure { failure } => {
            Some(failure::failure(entry, *failure, timeline, window, cx))
        }
        // These complete another entry's row (`model::chat::timeline::rows`);
        // alone, their start is outside the window.
        EntryKind::ToolResult { .. }
        | EntryKind::SubagentEnded { .. }
        | EntryKind::ApprovalWithdrawn { .. }
        | EntryKind::ApprovalAnswered { .. }
        | EntryKind::QuestionAnswered { .. } => None,
    }
}

#[cfg(test)]
mod tests;
