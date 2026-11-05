//! The Task view's rows: the timeline grouped into turns.
//!
//! A turn is a message from the user and everything after it, up to the
//! next one. Once a turn is over, the work Claude did on the way, its tool
//! calls and what it said between them, folds behind one row that sums it
//! up, and the answer after its last tool call stays in view. Each turn's
//! Outputs come together at its end, each file once; its Work files don't
//! show, and a file that is gone shows but can't be opened. The user's message on
//! its way to the daemon comes after every turn, where its copy will be,
//! and the ones the daemon refused after that. While Claude works, and from
//! the moment the user sends a message, a last row says what it is doing.
//!
//! Each Subagent Claude started is a card that stays in view, after a
//! finished turn's work, and Subagents started together stack. A card opens
//! to show the Subagent's steps under it, then its result.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use concierge_client::Author;
use concierge_core::OutputChange;

use crate::model::subagents::{self, SubagentState, is_subagent_call};
use crate::model::timeline::{
    ASK_USER_QUESTION, Item, PendingMessage, Timeline, ToolCall, TurnEnd, is_subagent_tool,
};

/// One row of the Task view's history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Row {
    /// The timeline's item at this index, a message or a notice, as it is.
    Item {
        /// Its index in the timeline.
        item: usize,
        /// Whether it is one of the steps of a finished turn's opened work.
        step: bool,
        /// Whether it is Claude's answer: its last message in a turn that is
        /// over.
        answer: bool,
    },
    /// A tool call.
    Tool {
        /// Its index in the timeline.
        item: usize,
        /// Whether its result came.
        done: bool,
        /// Whether the user opened it to see its input and result.
        open: bool,
        /// Whether it is one of the steps of a finished turn's opened work,
        /// or of an opened Subagent card.
        step: bool,
        /// Whether its result will never come: its turn, or its Subagent,
        /// ended first.
        cut_off: bool,
    },
    /// A Subagent Claude started, as a card.
    Subagent {
        /// Its call's index in the timeline.
        item: usize,
        /// Where it is.
        state: SubagentState,
        /// How many tools it called.
        tools: usize,
        /// Whether the user opened it to see its steps and result.
        open: bool,
        /// Whether the next row is another card of the Subagents started
        /// with it, which sits close under it.
        stacked: bool,
    },
    /// The end of an opened Subagent card: its result, or a word on why
    /// there is nothing to show.
    SubagentEnd {
        /// The card's index in the timeline.
        item: usize,
        /// Where the Subagent is.
        state: SubagentState,
    },
    /// What a finished turn did before its answer, folded behind one row.
    Work {
        /// The turn, by the index of its first item in the timeline.
        turn: usize,
        /// What the work came to.
        summary: WorkSummary,
        /// Whether the user opened it to see its steps.
        open: bool,
    },
    /// The Outputs a turn created or changed, each once, in the order it
    /// first touched them. Work files aren't among them.
    Outputs {
        /// The turn, by the index of its first item in the timeline.
        turn: usize,
        /// The files.
        files: Vec<OutputFile>,
    },
    /// The answer Claude is writing.
    Partial,
    /// A message of the user's the history doesn't have yet.
    Pending {
        /// The message, by its id among the timeline's pending ones.
        id: u64,
        /// Whether the daemon refused it.
        failed: bool,
    },
    /// Another Machine runs a turn in the Task: this one holds what the
    /// user writes until it ends.
    Elsewhere {
        /// The Machine.
        machine: String,
        /// The Account whose message it works on, when not this one's.
        by: Option<String>,
    },
    /// A message of the user's that waits for the Machine at work to finish
    /// (ADR 0077).
    Held {
        /// What it says.
        text: String,
        /// The files attached to it, as copied into the Task's Scratch.
        attachments: Vec<PathBuf>,
    },
    /// Claude is at work.
    Working,
    /// The agent's Questions, as the card that asks them, at the end of the
    /// history under the turn that asked: never docked apart from it.
    Asking,
}

/// A file a turn created or changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OutputFile {
    /// The file.
    pub(crate) path: PathBuf,
    /// Created when the turn made it, even if it changed it again after.
    pub(crate) change: OutputChange,
    /// How many times the Task has created or changed it so far, so a
    /// preview of it is made again after each.
    pub(crate) revision: usize,
    /// Whether the user opened its first lines. Only a text file has them,
    /// and they start folded.
    pub(crate) open: bool,
    /// Whether the user turned its opened lines back to their source: a
    /// Markdown file's open formatted until then.
    pub(crate) source: bool,
    /// Whether the file is gone from where the Task left it, so it can't be
    /// opened.
    pub(crate) gone: bool,
}

/// What a turn did to its files, as in "2 files created, 1 changed".
pub(crate) fn tally(files: &[OutputFile]) -> String {
    let created = files
        .iter()
        .filter(|file| file.change == OutputChange::Created)
        .count();
    let changed = files.len() - created;
    match (created, changed) {
        (0, changed) => format!("{} changed", count(changed, "file")),
        (created, 0) => format!("{} created", count(created, "file")),
        (created, changed) => format!("{} created, {changed} changed", count(created, "file")),
    }
}

/// Where `new` differs from `old`: the rows of `old` to replace, and how many
/// rows of `new` replace them. `None` when they're the same.
pub(crate) fn changed(old: &[Row], new: &[Row]) -> Option<(Range<usize>, usize)> {
    let same_start = old
        .iter()
        .zip(new)
        .take_while(|(old, new)| old == new)
        .count();
    if same_start == old.len() && same_start == new.len() {
        return None;
    }
    let same_end = old
        .get(same_start..)
        .unwrap_or_default()
        .iter()
        .rev()
        .zip(new.get(same_start..).unwrap_or_default().iter().rev())
        .take_while(|(old, new)| old == new)
        .count();
    Some((
        same_start..old.len() - same_end,
        new.len() - same_start - same_end,
    ))
}

/// What the work of a finished turn came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WorkSummary {
    /// How many tools Claude called.
    pub(crate) tools: usize,
    /// How long the turn took, in milliseconds, when its times are known.
    pub(crate) took: Option<u64>,
    /// Why the turn failed, in a line, when a failure mattered: the turn
    /// ended in an error, or Claude's last tool call failed and it said
    /// nothing after. A call that failed on the way, which Claude got past,
    /// or one that was refused, isn't one.
    pub(crate) failure: Option<String>,
}

impl WorkSummary {
    /// The row's words: how long Claude worked and how many tools it called.
    pub(crate) fn headline(&self) -> String {
        let calls = count(self.tools, "tool call");
        match self.took.filter(|took| *took >= 1_000) {
            Some(took) => format!("Worked for {} · {calls}", elapsed(took)),
            None => calls,
        }
    }

    /// Why the turn failed, when a failure mattered.
    pub(crate) fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }
}

/// The longest reason a work row gives for a failure, in characters.
const REASON_LENGTH: usize = 120;

/// What the view folds and how far Claude is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fold<'a> {
    /// Whether Claude is on the last turn: working on it, or waiting for the
    /// user to answer a permission request in it. Subagents still running
    /// keep it on.
    pub(crate) live: bool,
    /// Whether the history ends with the row that says Claude is at work:
    /// while it is, and from the moment the user's message goes until
    /// Claude starts on it.
    pub(crate) working: bool,
    /// The finished turns whose work the user opened, by their first item.
    pub(crate) open_turns: &'a HashSet<usize>,
    /// The tool calls and Subagent cards the user opened, by their call.
    pub(crate) open_tools: &'a HashSet<String>,
    /// The Outputs whose first lines the user opened, by their turn's first
    /// item and their path.
    pub(crate) open_lines: &'a HashSet<(usize, PathBuf)>,
    /// The opened Markdown Outputs the user turned back to their source, by
    /// their turn's first item and their path.
    pub(crate) source_lines: &'a HashSet<(usize, PathBuf)>,
    /// The Outputs found to be gone from where the Task left them.
    pub(crate) gone: &'a HashSet<PathBuf>,
}

/// The rows the history shows, oldest first.
pub(crate) fn rows(timeline: &Timeline, fold: &Fold<'_>) -> Vec<Row> {
    let items = timeline.items();
    let starts = turn_starts(items);
    let revisions = revisions(items);
    // A message on its way starts the turn the answer being written will
    // land in, so the answer streams in under it.
    let partial_after = timeline.is_posting();
    let mut rows = Vec::new();
    let mut asked = 0;
    for (n, &start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(items.len());
        let last = n + 1 == starts.len();
        let opener = items.get(start).is_some_and(is_users);
        // A turn is over once Claude has answered the message that began
        // it, and what came before the user's first message once anything
        // came after it.
        let finished = !fold.live
            || if opener {
                asked < timeline.answered()
            } else {
                !last
            };
        asked += usize::from(opener);
        rows.extend(turn_rows(timeline, start..end, finished, fold));
        // What Claude is writing lands as a message before the turn's
        // Outputs, so it streams in there.
        if last && !partial_after && timeline.partial().is_some() {
            rows.push(Row::Partial);
        }
        let files = outputs(items, start..end, &revisions, fold);
        if !files.is_empty() {
            rows.push(Row::Outputs { turn: start, files });
        }
    }
    if starts.is_empty() && !partial_after && timeline.partial().is_some() {
        rows.push(Row::Partial);
    }
    // The message on its way goes where the daemon's copy of it will be, so
    // nothing moves when the copy takes its place; the refused ones wait
    // after everything else.
    let (going, refused): (Vec<_>, Vec<_>) = timeline
        .pending()
        .iter()
        .partition(|pending| pending.is_on_its_way());
    let pending = |pending: &PendingMessage| Row::Pending {
        id: pending.id,
        failed: !pending.is_on_its_way(),
    };
    rows.extend(going.into_iter().map(pending));
    if partial_after && timeline.partial().is_some() {
        rows.push(Row::Partial);
    }
    rows.extend(refused.into_iter().map(pending));
    // A Task waiting for the user says so in the card that asks, under
    // the history; a second line saying it would only repeat it.
    if fold.working && !timeline.waits_for_user() {
        rows.push(Row::Working);
    }
    rows.extend(timeline.elsewhere().map(|machine| Row::Elsewhere {
        machine: machine.to_owned(),
        by: timeline.elsewhere_by().map(str::to_owned),
    }));
    rows.extend(timeline.held().iter().map(|held| Row::Held {
        text: held.text.clone(),
        attachments: held.attachments.clone(),
    }));
    rows
}

/// What Claude is doing on the turn it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Activity {
    /// The user's message is on its way to the daemon.
    Sending,
    /// A permission request or Questions wait for the user.
    Waiting,
    /// Claude is writing its answer.
    Writing,
    /// Claude called tools that haven't finished: the last one called, and
    /// how many are running.
    Running {
        /// The last tool called.
        tool: String,
        /// How many are running.
        count: usize,
    },
    /// Nothing else is going on but Subagents at work.
    Subagents {
        /// How many are running.
        count: usize,
    },
    /// Claude is thinking, or nothing else says what it is doing.
    Thinking,
}

impl Activity {
    /// What the Task does, in a word or two.
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Sending => "Sending".to_owned(),
            Self::Waiting => "Waiting for your answer".to_owned(),
            Self::Writing => "Writing".to_owned(),
            Self::Running { tool, count: 1 } => format!("Running {tool}"),
            Self::Running { count, .. } => format!("Running {count} tools"),
            Self::Subagents { count } => subagents::running_label(*count),
            Self::Thinking => "Thinking".to_owned(),
        }
    }
}

/// What Claude is doing, from the history: `live` as in [`Fold`].
pub(crate) fn activity(timeline: &Timeline, live: bool) -> Activity {
    if timeline.waits_for_user() {
        return Activity::Waiting;
    }
    if !live && timeline.is_posting() {
        return Activity::Sending;
    }
    if timeline.partial().is_some() {
        return Activity::Writing;
    }
    let items = timeline.items();
    let start = live_turn(timeline).unwrap_or_default();
    // A Subagent's call and the tools it calls are on its card.
    let running: Vec<&ToolCall> = (start..items.len())
        .filter(|&index| timeline.owner(index).is_none())
        .filter_map(|index| match items.get(index) {
            Some(Item::Tool(tool)) if tool.result.is_none() && !is_subagent_tool(&tool.tool) => {
                Some(tool)
            }
            _ => None,
        })
        .collect();
    let subagents = timeline.running().len();
    match running.last() {
        Some(tool) => Activity::Running {
            tool: tool.tool.clone(),
            count: running.len(),
        },
        None if subagents > 0 => Activity::Subagents { count: subagents },
        None => Activity::Thinking,
    }
}

/// When the turn Claude is on began, in milliseconds since the Unix epoch:
/// the time of the user's message that began it.
pub(crate) fn turn_began(timeline: &Timeline) -> Option<u64> {
    live_turn(timeline)
        .map(|start| timeline.stamp(start))
        .filter(|began| *began > 0)
}

/// Where the turn Claude is on begins: at the first message from the user it
/// hasn't finished answering, or the last one when they all look answered.
fn live_turn(timeline: &Timeline) -> Option<usize> {
    let items = timeline.items();
    let asked: Vec<usize> = (0..items.len())
        .filter(|&index| items.get(index).is_some_and(is_users))
        .collect();
    asked
        .get(timeline.answered())
        .or_else(|| asked.last())
        .copied()
}

/// `ms` as a person reads a stopwatch: "12s", "3m 05s", "1h 02m".
pub(crate) fn elapsed(ms: u64) -> String {
    let seconds = ms / 1_000;
    match (seconds / 3_600, seconds / 60 % 60, seconds % 60) {
        (0, 0, seconds) => format!("{seconds}s"),
        (0, minutes, seconds) => format!("{minutes}m {seconds:02}s"),
        (hours, minutes, _) => format!("{hours}h {minutes:02}m"),
    }
}

/// `n` and `noun`, plural unless there is one.
pub(crate) fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// Where each turn begins: at every message from the user, and at the first
/// item when something came before the user's first message.
fn turn_starts(items: &[Item]) -> Vec<usize> {
    (0..items.len())
        .filter(|&index| index == 0 || items.get(index).is_some_and(is_users))
        .collect()
}

fn is_users(item: &Item) -> bool {
    matches!(
        item,
        Item::Message {
            author: Author::User,
            ..
        }
    )
}

fn is_claudes(item: &Item) -> bool {
    matches!(
        item,
        Item::Message {
            author: Author::Claude,
            ..
        }
    )
}

/// The rows of the turn at `turn`, but for its Outputs. A finished turn that
/// called tools folds everything up to its last tool call behind a work row,
/// but for what Claude said last, which stays in view even when a tool call
/// came after it. Its Subagents' cards stay in view too, after the work row
/// and where they came among the rest.
fn turn_rows(timeline: &Timeline, turn: Range<usize>, finished: bool, fold: &Fold<'_>) -> Vec<Row> {
    let items = timeline.items();
    let opener = items.get(turn.start).is_some_and(is_users);
    let visible: Vec<usize> = turn
        .clone()
        .skip(usize::from(opener))
        // A Subagent's steps show on its card.
        .filter(|&index| timeline.owner(index).is_none())
        .filter(|&index| match items.get(index) {
            Some(Item::Output { .. }) => false,
            // Questions waiting show in their own card, not as a call.
            Some(Item::Tool(tool)) => tool.tool != ASK_USER_QUESTION || tool.result.is_some(),
            _ => true,
        })
        .collect();
    let (cards, shown): (Vec<usize>, Vec<usize>) = visible
        .iter()
        .partition(|&&index| items.get(index).is_some_and(is_subagent_call));
    // Claude's answer is what it said last, once the turn is over, even when
    // a tool call came after it.
    let answer = shown
        .iter()
        .rev()
        .find(|&&index| items.get(index).is_some_and(is_claudes))
        .copied()
        .filter(|_| finished);
    let row = |index: usize, step: bool| match items.get(index) {
        // Only a finished turn's steps are opened, so a call there without
        // a result was cut off.
        Some(Item::Tool(tool)) => Row::Tool {
            item: index,
            done: tool.result.is_some(),
            open: fold.open_tools.contains(&tool.call),
            step,
            cut_off: step && tool.result.is_none(),
        },
        _ => Row::Item {
            item: index,
            step,
            answer: answer == Some(index),
        },
    };
    let head = opener.then_some(Row::Item {
        item: turn.start,
        step: false,
        answer: false,
    });
    let last_tool = shown
        .iter()
        .rposition(|&index| matches!(items.get(index), Some(Item::Tool(_))))
        .filter(|_| finished);
    let Some(last_tool) = last_tool else {
        return head
            .into_iter()
            .chain(slot_rows(timeline, &visible, fold, &row))
            .collect();
    };
    let (work, answer) = shown.split_at(last_tool + 1);
    let said = |index: &usize| items.get(*index).is_some_and(is_claudes);
    let answered = answer.iter().any(said);
    let failure = failure(timeline, turn.start, work.last().copied(), answered);
    let last_words = work.iter().rposition(said).filter(|_| !answered);
    let (work, answer): (Vec<usize>, Vec<usize>) = match last_words {
        Some(at) => (
            work.iter()
                .enumerate()
                .filter(|&(n, _)| n != at)
                .map(|(_, &index)| index)
                .collect(),
            work.get(at).into_iter().chain(answer).copied().collect(),
        ),
        None => (work.to_vec(), answer.to_vec()),
    };
    // What the user answered Claude's Questions stays in view, as their
    // messages do.
    let asked = |index: &usize| matches!(items.get(*index), Some(Item::Questions(_)));
    let (questions, work): (Vec<usize>, Vec<usize>) = work.into_iter().partition(asked);
    // The work row says why the turn failed, so the notice saying it too
    // goes.
    let notice = match timeline.turn_end(turn.start) {
        Some(TurnEnd::Failed { notice, .. }) => *notice,
        _ => None,
    };
    let answer: Vec<usize> = questions
        .into_iter()
        .chain(answer)
        .filter(|&index| Some(index) != notice)
        .collect();
    let after = place_cards(&answer, &cards);
    let open = fold.open_turns.contains(&turn.start);
    let steps = work.iter().filter(|_| open).map(|&index| row(index, true));
    head.into_iter()
        .chain([Row::Work {
            turn: turn.start,
            summary: summary(timeline, turn, &work, failure),
            open,
        }])
        .chain(steps)
        .chain(slot_rows(timeline, &after, fold, &row))
        .collect()
}

/// `cards` among `rows`, each before the first row that came after it.
fn place_cards(rows: &[usize], cards: &[usize]) -> Vec<usize> {
    let mut cards = cards.iter().copied().peekable();
    let mut placed = Vec::with_capacity(rows.len() + cards.len());
    for &row in rows {
        while let Some(card) = cards.next_if(|&card| card < row) {
            placed.push(card);
        }
        placed.push(row);
    }
    placed.extend(cards);
    placed
}

/// The rows of the items at `slots`, each by `row` but for Subagent cards,
/// which come with their opened steps. Cards next to each other stack.
fn slot_rows(
    timeline: &Timeline,
    slots: &[usize],
    fold: &Fold<'_>,
    row: &impl Fn(usize, bool) -> Row,
) -> Vec<Row> {
    let is_card = |index: usize| timeline.items().get(index).is_some_and(is_subagent_call);
    slots
        .iter()
        .enumerate()
        .flat_map(|(n, &index)| {
            if is_card(index) {
                let followed = slots.get(n + 1).is_some_and(|&next| is_card(next));
                card_rows(timeline, index, fold, followed)
            } else {
                vec![row(index, false)]
            }
        })
        .collect()
}

/// The Subagent card at `card`, and once the user opened it, its steps and
/// its end; `followed` when another card comes right after it.
fn card_rows(timeline: &Timeline, card: usize, fold: &Fold<'_>, followed: bool) -> Vec<Row> {
    let items = timeline.items();
    let Some(Item::Tool(call)) = items.get(card) else {
        return Vec::new();
    };
    let state = subagents::state(timeline, card);
    let open = fold.open_tools.contains(&call.call);
    let head = Row::Subagent {
        item: card,
        state,
        tools: subagents::tool_calls(timeline, card),
        open,
        stacked: followed && !open,
    };
    if !open {
        return vec![head];
    }
    let steps = subagents::shown_steps(timeline, card);
    let step_rows = steps.iter().map(|&index| match items.get(index) {
        Some(Item::Tool(tool)) => Row::Tool {
            item: index,
            done: tool.result.is_some(),
            open: fold.open_tools.contains(&tool.call),
            step: true,
            cut_off: tool.result.is_none() && state != SubagentState::Running,
        },
        _ => Row::Item {
            item: index,
            step: true,
            answer: false,
        },
    });
    let end = (call.result.is_some() || steps.is_empty())
        .then_some(Row::SubagentEnd { item: card, state });
    std::iter::once(head).chain(step_rows).chain(end).collect()
}

/// Why the finished turn at `turn` failed, in a line, when a failure
/// mattered: it ended in an error, or the tool call at `last_tool`, Claude's
/// last, failed and Claude said nothing after it, `answered` being whether
/// it did. A turn the user stopped didn't fail.
fn failure(
    timeline: &Timeline,
    turn: usize,
    last_tool: Option<usize>,
    answered: bool,
) -> Option<String> {
    match timeline.turn_end(turn) {
        Some(TurnEnd::Failed { reason, .. }) => return Some(one_line(reason)),
        Some(TurnEnd::Interrupted) => return None,
        None => {}
    }
    if answered {
        return None;
    }
    let Some(Item::Tool(tool)) = timeline.items().get(last_tool?) else {
        return None;
    };
    let result = tool.result.as_ref().filter(|result| result.is_failure())?;
    let name = if tool.tool.is_empty() {
        "The last tool call"
    } else {
        tool.tool.as_str()
    };
    let why = one_line(&result.output);
    Some(if why.is_empty() {
        format!("{name} failed")
    } else {
        one_line(&format!("{name} failed: {why}"))
    })
}

/// The first line of `text` with words in it, trimmed and cut short at
/// [`REASON_LENGTH`] characters.
fn one_line(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    let mut chars = line.chars();
    let shown: String = chars.by_ref().take(REASON_LENGTH).collect();
    if chars.next().is_some() {
        format!("{}…", shown.trim_end())
    } else {
        shown
    }
}

/// What `work`, the folded items of the turn at `turn`, came to, with
/// `failure` as why it failed.
fn summary(
    timeline: &Timeline,
    turn: Range<usize>,
    work: &[usize],
    failure: Option<String>,
) -> WorkSummary {
    let tools = work
        .iter()
        .filter(|&&index| matches!(timeline.items().get(index), Some(Item::Tool(_))))
        .count();
    // A notice may come long before or after the work, when the user changes
    // the Task between turns.
    // A Subagent's steps are its own.
    let worked: Vec<u64> = turn
        .filter(|&index| timeline.owner(index).is_none())
        .filter(|&index| !matches!(timeline.items().get(index), Some(Item::Notice { .. })))
        .map(|index| timeline.stamp(index))
        .collect();
    let began = worked.first().copied().unwrap_or_default();
    let ended = worked.iter().max().copied().unwrap_or_default();
    WorkSummary {
        tools,
        took: ended.checked_sub(began).filter(|_| began > 0),
        failure,
    }
}

/// The Outputs of the turn at `turn`, each file once, without its Work
/// files.
fn outputs(
    items: &[Item],
    turn: Range<usize>,
    revisions: &HashMap<&Path, usize>,
    fold: &Fold<'_>,
) -> Vec<OutputFile> {
    let start = turn.start;
    let touched: Vec<(&Path, OutputChange)> = items
        .get(turn)
        .unwrap_or_default()
        .iter()
        .filter_map(|item| match item {
            Item::Output {
                path,
                change,
                work_file: false,
            } => Some((path.as_path(), *change)),
            _ => None,
        })
        .collect();
    let mut seen = HashSet::new();
    touched
        .iter()
        .filter(|(path, _)| seen.insert(*path))
        .map(|&(path, _)| OutputFile {
            path: path.to_path_buf(),
            // A file the turn made and then changed is still new.
            change: if touched.contains(&(path, OutputChange::Created)) {
                OutputChange::Created
            } else {
                OutputChange::Changed
            },
            revision: revisions.get(path).copied().unwrap_or_default(),
            open: fold.open_lines.contains(&(start, path.to_path_buf())),
            source: fold.source_lines.contains(&(start, path.to_path_buf())),
            gone: fold.gone.contains(path),
        })
        .collect()
}

/// How many times the Task created or changed each file.
fn revisions(items: &[Item]) -> HashMap<&Path, usize> {
    items
        .iter()
        .filter_map(|item| match item {
            Item::Output { path, .. } => Some(path.as_path()),
            _ => None,
        })
        .fold(HashMap::new(), |mut revisions, path| {
            *revisions.entry(path).or_default() += 1;
            revisions
        })
}

#[cfg(test)]
mod tests;
