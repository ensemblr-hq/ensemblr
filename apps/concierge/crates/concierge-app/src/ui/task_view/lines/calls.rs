//! Claude's work as lines: tool calls in plain words (`model::tool_words`),
//! Subagent cards and their results, a finished turn's work line, and the
//! row that says what is under way, here or on another Machine.

use std::time::Duration;

use ensemblr_ui::timeline::{
    CallState, Entry, Id, Line, OUTPUT_HEAD, ReadImage, SubAgent, SubAgentResult, ToBackground,
    ToolCall, WorkLine, Working, cut, image_read, read_pictures,
};
use gpui::{App, Entity};

use crate::model::file_menu::tool_file;
use crate::model::rows::{Activity, Fold, WorkSummary, activity, activity_began};
use crate::model::subagents::{self, Brief, SubagentState};
use crate::model::timeline::{Item, ToolResult};
use crate::model::tool_words::words;
use crate::ui::parts::now_ms;
use crate::ui::task_view::lines::failures;
use crate::ui::task_view::{TaskView, elsewhere_label};
use crate::words::tr;

/// The line `view` draws for the tool call at `item`, the history's row
/// `index`: `open` when the user opened it, `cut_off` when its turn or its
/// Subagent ended first. `cx` is the app's context.
pub(super) fn tool(
    view: &Entity<TaskView>,
    (index, item): (usize, usize),
    (open, cut_off): (bool, bool),
    cx: &mut App,
) -> Line {
    let id = Id::new(item.to_string(), index);
    let image = read_image(view, item, open, cx);
    let model = view.read(cx).model.read(cx);
    let folders = model
        .info()
        .map(|info| info.folders.clone())
        .unwrap_or_default();
    let timeline = model.timeline();
    let Some(Item::Tool(call)) = timeline.items().get(item) else {
        return Line::new(id, Entry::Slot);
    };
    let state = match &call.result {
        None if cut_off => CallState::Stopped,
        None if call.awaits_approval(timeline.prompts()) => CallState::AwaitingApproval,
        None => CallState::Running,
        Some(result) => ended(result),
    };
    let said = words(call, call.result.is_none() && !cut_off, &folders);
    let (output_head, output_cut) = call
        .result
        .as_ref()
        .map(|result| {
            let (head, cut) = cut(&result.output, OUTPUT_HEAD);
            (head.to_owned(), cut)
        })
        .map_or((None, false), |(head, cut)| (Some(head.into()), cut));
    Line::new(
        id,
        Entry::Tool(ToolCall {
            kind: said.kind,
            verb: said.verb.into(),
            verb_after: said.target.is_some().then(|| said.verb_after.into()),
            target: said.target.map(Into::into),
            target_full: said.full.map(Into::into),
            state,
            duration: None,
            counts: None,
            input: said.input,
            output_head,
            output_cut,
            rich: None,
            file: tool_file(&call.tool, &call.input),
            line: None,
            image,
            to_background: ToBackground::No,
            open,
        }),
    )
}

/// The picture of the call at `item` when it read one, found once its line
/// is `open` and it has finished.
fn read_image(view: &Entity<TaskView>, item: usize, open: bool, cx: &mut App) -> Option<ReadImage> {
    let this = view.read(cx);
    let Some(Item::Tool(call)) = this.model.read(cx).timeline().items().get(item) else {
        return None;
    };
    let file = tool_file(&call.tool, &call.input)?;
    let output = call.result.as_ref().map(|result| result.output.as_str());
    if !image_read::is_image_read(&call.tool, Some(&file), output) {
        return None;
    }
    let finished = call.result.is_some();
    let details_open = this
        .history
        .is_open(&Fold::Details(call.call.as_str().into()));
    let (pictures, id) = (this.read_pictures.clone(), call.call.clone());
    let shown = read_pictures::shown_when_open(&pictures, (&id, &file), open && finished, cx);
    Some(ReadImage {
        name: read_pictures::file_name(&file.to_string_lossy()),
        shown,
        details_open,
    })
}

/// How a call with `result` ended. One that was refused is no failure of
/// Claude's; one that failed says why when it opens.
fn ended(result: &ToolResult) -> CallState {
    if result.refused {
        CallState::Refused
    } else if result.failed {
        CallState::Failed {
            reason: result
                .output
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .map(|line| line.to_owned().into()),
        }
    } else {
        CallState::Done
    }
}

/// The card of the Subagent started at `item`.
pub(super) fn subagent(
    view: &Entity<TaskView>,
    (index, item): (usize, usize),
    state: SubagentState,
    tools: usize,
    (open, stacked): (bool, bool),
    cx: &App,
) -> Line {
    let id = Id::new(item.to_string(), index);
    let model = view.read(cx).model.read(cx);
    let timeline = model.timeline();
    let Some(Item::Tool(call)) = timeline.items().get(item) else {
        return Line::new(id, Entry::Slot);
    };
    let brief = Brief::of(call, model.app().read(cx).model_lists());
    let took = subagents::took(timeline, item, state, now_ms(cx)).map(Duration::from_millis);
    Line::new(
        id,
        Entry::SubAgent(SubAgent {
            asked: brief.description.into(),
            kind: brief.kind.map(Into::into),
            mark: brief.mark,
            steps: tools,
            took,
            state: card_state(state),
            open,
            stacked,
            stoppable: subagents::is_stoppable(timeline, &call.call),
        }),
    )
}

/// A Subagent's state as a call's.
const fn card_state(state: SubagentState) -> CallState {
    match state {
        SubagentState::Running => CallState::Running,
        SubagentState::Done => CallState::Done,
        SubagentState::Failed => CallState::Failed { reason: None },
        SubagentState::Stopped => CallState::Stopped,
    }
}

/// The end of the opened card at `item`: the Subagent's result, why it failed,
/// or, with no steps and no result, a word on why there is nothing to show: one
/// that Concierge started is still starting. Keyed by the card's item, which no
/// message of its own uses.
pub(super) fn subagent_end(
    view: &Entity<TaskView>,
    (index, item): (usize, usize),
    state: SubagentState,
    cx: &App,
) -> Line {
    let id = Id::new(item.to_string(), index);
    let timeline = view.read(cx).model.read(cx).timeline();
    let Some(Item::Tool(call)) = timeline.items().get(item) else {
        return Line::new(id, Entry::Slot);
    };
    let end = match &call.result {
        None if state == SubagentState::Stopped => {
            SubAgentResult::Nothing(tr("timeline-subagent-stopped").into())
        }
        None if call.agent.is_some() => {
            SubAgentResult::Nothing(tr("timeline-subagent-starting").into())
        }
        None => SubAgentResult::Nothing(tr("timeline-subagent-no-result").into()),
        Some(result) if result.is_failure() => {
            SubAgentResult::Failed(Box::new(failures::agent(view, item, (call, result), cx)))
        }
        Some(result) => SubAgentResult::Reported {
            markdown: result.output.clone().into(),
            refused: result.refused,
        },
    };
    Line::new(id, Entry::SubAgentResult(end))
}

/// A finished turn's work line.
pub(super) fn work(index: usize, turn: usize, summary: &WorkSummary, open: bool) -> Line {
    Line::new(
        Id::new(turn.to_string(), index),
        Entry::Work(WorkLine {
            worked: summary.took.map(Duration::from_millis),
            calls: summary.tools,
            failed_calls: 0,
            failure: summary.failure.clone().map(Into::into),
            open,
        }),
    )
}

/// Another Machine runs a turn in the Task: the working row, quieter, and
/// whose turn it is.
pub(super) fn elsewhere(index: usize, machine: &str, by: Option<&str>) -> Line {
    Line::new(
        Id::new("elsewhere", index),
        Entry::Working(Working {
            label: elsewhere_label(machine, by).into(),
            elsewhere: true,
            ..Working::default()
        }),
    )
}

/// The row under everything while Claude is at work: what it is doing and for
/// how long, so a quiet minute reads as work going on. The time is the running
/// tool's, the first one's when it counts several, and the turn's otherwise.
///
/// `view` supplies the timeline, `index` identifies the line and `cx` supplies
/// the clock.
pub(super) fn working(view: &Entity<TaskView>, index: usize, cx: &App) -> Line {
    let model = view.read(cx).model.read(cx);
    let live = model.is_on_a_turn();
    let activity = activity(model.timeline(), live);
    let began = activity_began(model.timeline(), &activity).filter(|_| live);
    let now = now_ms(cx);
    Line::new(
        Id::new("working", index),
        Entry::Working(Working {
            label: activity.label().into(),
            elapsed: began.map(|began| Duration::from_millis(now.saturating_sub(began))),
            needs_you: activity == Activity::Waiting,
            elsewhere: false,
        }),
    )
}
