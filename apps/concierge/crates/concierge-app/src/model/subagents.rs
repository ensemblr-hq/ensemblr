//! The Subagents a Task's history shows, one card each: what Claude asked
//! for, how far it got, how long it has taken and how many tools it called.
//!
//! A card stands for the call that started its Subagent: its Harness's own
//! `Agent`, or Concierge's tool, which starts one on any Harness. Its steps
//! are what the Subagent wrote and the tools it called, nested Subagents'
//! included; its result is that call's result. Plain data, read from the
//! timeline.

use concierge_client::Author;
use ensemblr_lang::Msg;
use ensemblr_ui::harness_mark::Mark;

use crate::model::harness::ModelLists;
use crate::model::picker;
use crate::model::timeline::{Item, StartedAgent, Timeline, ToolCall};
use crate::words::{msg, tr_with};

/// What a card says when Claude gave its Subagent no description.
const UNDESCRIBED: Msg = msg("timeline-subagent-undescribed");

/// Where a Subagent is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SubagentState {
    /// At work.
    Running,
    /// Finished with a result.
    Done,
    /// Finished with a failure.
    Failed,
    /// Stopped before it finished: by the user, or by Claude.
    Stopped,
}

/// What Claude asked a Subagent to do, from its call's input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Brief {
    /// A few words on the work, such as "Read alpha".
    pub(crate) description: String,
    /// The kind of Subagent, such as "general-purpose", when Claude named
    /// one; of one that Concierge started, its Harness and model.
    pub(crate) kind: Option<String>,
    /// The logo of the Harness that `kind` names.
    pub(crate) mark: Option<Mark>,
}

impl Brief {
    /// The brief of the Subagent the call `tool` started: what Concierge
    /// recorded of it, its model by its name in `lists`, or else what the
    /// call's input says.
    pub(crate) fn of(tool: &ToolCall, lists: &ModelLists) -> Self {
        if let Some(agent) = &tool.agent {
            return Self {
                description: agent.description.clone(),
                kind: Some(runs_on(agent, lists)),
                mark: Some(picker::mark(agent.harness)),
            };
        }
        let input = serde_json::from_str::<serde_json::Value>(&tool.input).ok();
        let field = |name: &str| {
            input
                .as_ref()
                .and_then(|input| input.get(name)?.as_str())
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
        };
        Self {
            description: field("description").unwrap_or_else(|| UNDESCRIBED.get().to_owned()),
            kind: field("subagent_type"),
            mark: None,
        }
    }
}

/// What `agent` runs on, in words: its Harness, and the model it was given,
/// by its name in `lists`.
fn runs_on(agent: &StartedAgent, lists: &ModelLists) -> String {
    let harness = agent.harness.to_string();
    match &agent.model {
        Some(model) => format!("{harness} · {}", lists.name_of(agent.harness, model)),
        None => harness,
    }
}

/// Whether `item` is a call that started a Subagent.
pub(crate) fn is_subagent_call(item: &Item) -> bool {
    matches!(item, Item::Tool(tool) if tool.is_subagent())
}

/// Whether the user can stop the Subagent the call `call` started, and leave
/// the rest of the Task at work.
pub(crate) fn is_stoppable(timeline: &Timeline, call: &str) -> bool {
    timeline
        .running()
        .iter()
        .any(|running| running.stoppable && running.call == call)
}

/// Where the Subagent whose card is at `card` is: running while the daemon
/// says so, which it does before its call reaches the history, and stopped
/// when it ended without a result, or was refused before it started. Only
/// its own result says it failed: one that got past a failed tool call of
/// its own is done.
pub(crate) fn state(timeline: &Timeline, card: usize) -> SubagentState {
    let Some(Item::Tool(tool)) = timeline.items().get(card) else {
        return SubagentState::Stopped;
    };
    match &tool.result {
        Some(result) if result.refused => SubagentState::Stopped,
        Some(result) if result.failed => SubagentState::Failed,
        Some(_) => SubagentState::Done,
        None if timeline
            .running()
            .iter()
            .any(|running| running.call == tool.call) =>
        {
            SubagentState::Running
        }
        None => SubagentState::Stopped,
    }
}

/// How many tools the Subagent at `card` called, its nested Subagents'
/// included.
pub(crate) fn tool_calls(timeline: &Timeline, card: usize) -> usize {
    timeline
        .steps(card)
        .iter()
        .filter(|&&index| matches!(timeline.items().get(index), Some(Item::Tool(_))))
        .count()
}

/// The steps the card at `card` shows, oldest first: all of them but a last
/// message that says what its result says, which shows once, as the result.
pub(crate) fn shown_steps(timeline: &Timeline, card: usize) -> Vec<usize> {
    let steps = timeline.steps(card);
    let items = timeline.items();
    let result = match items.get(card) {
        Some(Item::Tool(tool)) => tool.result.as_ref().map(|result| result.output.trim()),
        _ => None,
    };
    let repeats = steps.last().is_some_and(|&last| match items.get(last) {
        Some(Item::Message {
            author: Author::Claude,
            text,
            ..
        }) => result == Some(text.trim()),
        _ => false,
    });
    let shown = steps.len() - usize::from(repeats);
    steps.get(..shown).unwrap_or_default().to_vec()
}

/// How long the Subagent at `card` has worked, in milliseconds, as of `now`:
/// to its result once it has one, and to its last step when it was stopped.
pub(crate) fn took(
    timeline: &Timeline,
    card: usize,
    state: SubagentState,
    now: u64,
) -> Option<u64> {
    let began = timeline.called(card)?;
    let ended = match state {
        SubagentState::Running => now,
        SubagentState::Done | SubagentState::Failed => timeline.stamp(card),
        SubagentState::Stopped => timeline
            .steps(card)
            .iter()
            .map(|&index| timeline.stamp(index))
            .max()
            .unwrap_or(began),
    };
    ended
        .checked_sub(began)
        .filter(|took| *took > 0 || state == SubagentState::Running)
}

/// How many Subagents are running, in words: "1 Subagent running".
pub(crate) fn running_label(running: usize) -> String {
    tr_with("timeline-subagents-running", &[("count", running.into())])
}

#[cfg(test)]
mod tests;
