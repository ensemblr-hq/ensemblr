//! The Task view's rows: the timeline grouped into turns.
//!
//! A turn is a message from the user and everything after it, up to the
//! next one. Once a turn is over, the work Claude did on the way, its tool
//! calls and its short notes between them, folds behind one row that sums
//! it up, by the rule both apps' timelines share
//! ([`ensemblr_ui::timeline::fold`]), and what Claude said last stays in
//! view, as does anything longer it said on the way. Each turn's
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
use ensemblr_ui::timeline::{InCard, Part, fold as fold_parts};

use crate::model::subagents::{self, SubagentState, is_subagent_call};
use crate::model::timeline::{
    ASK_USER_QUESTION, Item, PendingMessage, Timeline, ToolCall, ToolResult,
};
use crate::model::tool_words::under_way;
use crate::words::{tr, tr_with};

mod history;
pub(crate) use history::{Change, Edit, Facts, Fold, History, Measure};
mod prompts;
pub(crate) use prompts::rail_prompts;

/// One row of the Task view's history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Row {
    /// The timeline's item at this index, a message, a notice or a failed
    /// turn, as it is.
    Item {
        /// Its index in the timeline.
        item: usize,
        /// What it is a step of.
        step: Step,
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
        /// What it is a step of.
        step: Step,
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
    /// The end of an opened Subagent card: its result, why it failed, or a
    /// word on why there is nothing to show.
    SubagentEnd {
        /// The card's index in the timeline.
        item: usize,
        /// Where the Subagent is.
        state: SubagentState,
        /// Whether the next row is another card of the Subagents started
        /// with it, which its frame joins.
        stacked: bool,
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
        /// Whether the user showed them all, past the grid's first row.
        all: bool,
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

/// The opened row another row is a step of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// None: it stands on its own.
    No,
    /// A finished turn's work.
    Work,
    /// A Subagent's card, whose frame it sits in.
    Card(InCard),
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
        (0, changed) => tr_with("main-window-tally-changed", &[("count", changed.into())]),
        (created, 0) => tr_with("main-window-tally-created", &[("count", created.into())]),
        (created, changed) => tr_with(
            "main-window-tally-created-changed",
            &[("created", created.into()), ("changed", changed.into())],
        ),
    }
}

/// What the work of a finished turn came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WorkSummary {
    /// How many tools Claude called.
    pub(crate) tools: usize,
    /// How long the turn took, in milliseconds, when its times are known.
    pub(crate) took: Option<u64>,
    /// Why the turn came to nothing, in a line, when a failure mattered:
    /// Claude's last tool call failed and it said nothing after. A call that
    /// failed on the way, which Claude got past, or one that was refused,
    /// isn't one; a turn that ended in an error has a row of its own.
    pub(crate) failure: Option<String>,
}

/// The longest reason a work row gives for a failure, in characters.
const REASON_LENGTH: usize = 120;

/// Lays out `now` oldest first, expanding only the folds in `open`.
fn rows(now: &Facts<'_>, open: &HashSet<Fold<'static>>) -> Vec<Row> {
    let timeline = now.timeline;
    let items = timeline.items();
    let starts = turn_starts(items);
    let revisions = revisions(items);
    let partial_after = timeline.is_posting();
    let mut rows = Vec::new();
    let mut asked = 0;
    for (n, &start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(items.len());
        let last = n + 1 == starts.len();
        let opener = items.get(start).is_some_and(is_users);
        let finished = !now.live
            || if opener {
                asked < timeline.answered()
            } else {
                !last
            };
        asked += usize::from(opener);
        rows.extend(turn_rows(start..end, finished, now, open));
        if last && !partial_after && timeline.partial().is_some() {
            rows.push(Row::Partial);
        }
        let files = outputs(items, start..end, &revisions, now, open);
        if !files.is_empty() {
            rows.push(Row::Outputs {
                turn: start,
                files,
                all: open.contains(&Fold::AllFiles(start)),
            });
        }
    }
    if starts.is_empty() && !partial_after && timeline.partial().is_some() {
        rows.push(Row::Partial);
    }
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
    if now.working && !timeline.waits_for_user() {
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
    if !timeline.questions().is_empty() {
        rows.push(Row::Asking);
    }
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
            Self::Sending => tr("main-window-activity-sending").to_owned(),
            Self::Waiting => tr("main-window-activity-waiting").to_owned(),
            Self::Writing => tr("main-window-activity-writing").to_owned(),
            Self::Running { tool, count: 1 } => under_way(tool),
            Self::Running { count, .. } => tr_with(
                "main-window-activity-running-tools",
                &[("count", (*count).into())],
            ),
            Self::Subagents { count } => subagents::running_label(*count),
            Self::Thinking => tr("main-window-activity-thinking").to_owned(),
        }
    }
}

/// What Claude is doing, from the history: `live` as in [`Facts::live`].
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
    let running = running_calls(timeline);
    let subagents = timeline.running().len();
    match running.last() {
        Some((_, tool)) => Activity::Running {
            tool: tool.tool.clone(),
            count: running.len(),
        },
        None if subagents > 0 => Activity::Subagents { count: subagents },
        None => Activity::Thinking,
    }
}

/// The calls of the turn Claude is on that haven't finished, in the order it
/// made them, each with its place in `timeline`. Subagents don't count, nor do
/// the calls they make.
fn running_calls(timeline: &Timeline) -> Vec<(usize, &ToolCall)> {
    let items = timeline.items();
    let start = live_turn(timeline).unwrap_or_default();
    (start..items.len())
        .filter(|&index| timeline.owner(index).is_none())
        .filter_map(|index| match items.get(index) {
            Some(Item::Tool(tool)) if tool.result.is_none() && !tool.is_subagent() => {
                Some((index, tool))
            }
            _ => None,
        })
        .collect()
}

/// When what `activity` says began, in milliseconds since the Unix epoch: the
/// first of the tools that run while it names them, else the turn Claude is on
/// in `timeline`. `None` when that isn't known.
pub(crate) fn activity_began(timeline: &Timeline, activity: &Activity) -> Option<u64> {
    let first = matches!(activity, Activity::Running { .. })
        .then(|| {
            running_calls(timeline)
                .first()
                .map(|(index, _)| timeline.stamp(*index))
        })
        .flatten()
        .filter(|began| *began > 0);
    first.or_else(|| turn_began(timeline))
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

/// Where each turn begins: at every message from the user, and at the first
/// item when something came before the user's first message.
fn turn_starts(items: &[Item]) -> Vec<usize> {
    (0..items.len())
        .filter(|&index| index == 0 || items.get(index).is_some_and(is_users))
        .collect()
}

/// Whether `item` is a message from the user.
pub(crate) fn is_users(item: &Item) -> bool {
    matches!(
        item,
        Item::Message {
            author: Author::User,
            ..
        }
    )
}

/// The rows of the turn at `turn`, but for its Outputs. A finished turn that
/// called tools folds by the shared timeline's rule
/// ([`ensemblr_ui::timeline::fold`]): its work up to its last tool call goes
/// behind a work row, but for what Claude said last, its long messages, its
/// answered Questions and its Subagents' cards, which stay in view.
/// `now` supplies the timeline and `open` selects expanded work and calls;
/// `finished` controls whether this turn folds.
fn turn_rows(
    turn: Range<usize>,
    finished: bool,
    now: &Facts<'_>,
    open: &HashSet<Fold<'static>>,
) -> Vec<Row> {
    let timeline = now.timeline;
    let items = timeline.items();
    let opener = items.get(turn.start).is_some_and(is_users);
    let visible: Vec<usize> = turn
        .clone()
        .skip(usize::from(opener))
        .filter(|&index| timeline.owner(index).is_none())
        .filter(|&index| match items.get(index) {
            Some(Item::Output { .. }) => false,
            Some(Item::Tool(tool)) => tool.tool != ASK_USER_QUESTION || tool.result.is_some(),
            _ => true,
        })
        .collect();
    let parts: Vec<Part> = visible
        .iter()
        .map(|&index| items.get(index).map_or(Part::Other, part))
        .collect();
    let folded = fold_parts(&parts);
    let at = |positions: &[usize]| -> Vec<usize> {
        positions
            .iter()
            .filter_map(|&at| visible.get(at).copied())
            .collect()
    };
    let answer = folded
        .answer
        .and_then(|at| visible.get(at).copied())
        .filter(|_| finished);
    let row = |index: usize, step: Step| {
        let over = step == Step::Work;
        item_row(items, index, open, step, answer == Some(index), over)
    };
    let head = opener.then_some(Row::Item {
        item: turn.start,
        step: Step::No,
        answer: false,
    });
    if !finished || folded.work.is_empty() {
        return head
            .into_iter()
            .chain(slot_rows(&visible, now, open, &row))
            .collect();
    }
    let work = at(&folded.work);
    let failed_last = folded.failed_last.and_then(|at| visible.get(at).copied());
    let failure = failure(timeline, turn.clone(), failed_last);
    let shown = at(&folded.shown);
    let expanded = open.contains(&Fold::Turn(turn.start));
    let steps = work
        .iter()
        .filter(|_| expanded)
        .map(|&index| row(index, Step::Work));
    head.into_iter()
        .chain([Row::Work {
            turn: turn.start,
            summary: summary(timeline, turn, &work, failure),
            open: expanded,
        }])
        .chain(steps)
        .chain(slot_rows(&shown, now, open, &row))
        .collect()
}

/// What the shared fold needs to know of `item`: Claude's words and whether
/// they run long, a call and whether it failed, or a Subagent's card,
/// answered Questions or the turn's failure, which stay in view.
fn part(item: &Item) -> Part {
    match item {
        Item::Message {
            author: Author::Claude,
            text,
            ..
        } => Part::said(text),
        Item::Tool(_) if is_subagent_call(item) => Part::Kept,
        Item::Tool(tool) => Part::Call {
            failed: tool.result.as_ref().is_some_and(ToolResult::is_failure),
        },
        Item::Questions(_) | Item::Failure(_) => Part::Kept,
        _ => Part::Other,
    }
}

/// The rows of the items at `slots`, each by `row` but for Subagent cards,
/// which come with their opened steps. Cards next to each other stack.
/// `now` supplies the timeline and `open` selects expanded cards and calls.
fn slot_rows(
    slots: &[usize],
    now: &Facts<'_>,
    open: &HashSet<Fold<'static>>,
    row: &impl Fn(usize, Step) -> Row,
) -> Vec<Row> {
    let timeline = now.timeline;
    let is_card = |index: usize| timeline.items().get(index).is_some_and(is_subagent_call);
    slots
        .iter()
        .enumerate()
        .flat_map(|(n, &index)| {
            if is_card(index) {
                let followed = slots.get(n + 1).is_some_and(|&next| is_card(next));
                card_rows(index, now, open, followed)
            } else {
                vec![row(index, Step::No)]
            }
        })
        .collect()
}

/// The row of the item at `index` of `items`: a tool call's, open when
/// `open` holds its fold, or any other item's. `step` says what it is a step
/// of, `answer` that it is the turn's answer, and `interrupted`
/// that a call with no result yet will never get one.
fn item_row(
    items: &[Item],
    index: usize,
    open: &HashSet<Fold<'static>>,
    step: Step,
    answer: bool,
    interrupted: bool,
) -> Row {
    match items.get(index) {
        Some(Item::Tool(tool)) => Row::Tool {
            item: index,
            done: tool.result.is_some(),
            open: open.contains(&Fold::Call(tool.call.as_str().into())),
            step,
            cut_off: interrupted && tool.result.is_none(),
        },
        _ => Row::Item {
            item: index,
            step,
            answer,
        },
    }
}

/// The Subagent card at `card`, and once the user opened it, its steps and
/// its end; `followed` when another card comes right after it.
/// Reads the timeline from `now` and expanded calls from `open`.
fn card_rows(
    card: usize,
    now: &Facts<'_>,
    open: &HashSet<Fold<'static>>,
    followed: bool,
) -> Vec<Row> {
    let timeline = now.timeline;
    let items = timeline.items();
    let Some(Item::Tool(call)) = items.get(card) else {
        return Vec::new();
    };
    let state = subagents::state(timeline, card);
    let opened = open.contains(&Fold::Call(call.call.as_str().into()));
    let head = Row::Subagent {
        item: card,
        state,
        tools: subagents::tool_calls(timeline, card),
        open: opened,
        stacked: followed && !opened,
    };
    if !opened {
        return vec![head];
    }
    let steps = subagents::shown_steps(timeline, card);
    let interrupted = state != SubagentState::Running;
    let ends = call.result.is_some() || steps.is_empty();
    let step_rows = steps.iter().enumerate().map(|(n, &index)| {
        let place = if ends || n + 1 < steps.len() {
            InCard::Inside
        } else {
            InCard::Last { stacked: followed }
        };
        item_row(items, index, open, Step::Card(place), false, interrupted)
    });
    let end = ends.then_some(Row::SubagentEnd {
        item: card,
        state,
        stacked: followed,
    });
    std::iter::once(head).chain(step_rows).chain(end).collect()
}

/// Why the finished turn at `turn` came to nothing, in a line, when a failure
/// mattered: the call at `failed_last`, Claude's last, failed with nothing said
/// after it. A turn the user stopped didn't fail, and one that ended in an
/// error says so in its own row, once.
fn failure(timeline: &Timeline, turn: Range<usize>, failed_last: Option<usize>) -> Option<String> {
    let said = timeline
        .items()
        .get(turn.clone())
        .is_some_and(|items| items.iter().any(|item| matches!(item, Item::Failure(_))));
    if said || timeline.was_interrupted(turn.start) {
        return None;
    }
    let Some(Item::Tool(tool)) = timeline.items().get(failed_last?) else {
        return None;
    };
    let result = tool.result.as_ref()?;
    let name = if tool.tool.is_empty() {
        tr("main-window-failed-last-tool")
    } else {
        tool.tool.as_str()
    };
    let why = one_line(&result.output);
    Some(if why.is_empty() {
        tr_with("main-window-tool-failed", &[("name", name.into())])
    } else {
        one_line(&tr_with(
            "main-window-tool-failed-why",
            &[("name", name.into()), ("why", why.as_str().into())],
        ))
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
    let worked: Vec<u64> = turn
        .filter(|&index| timeline.owner(index).is_none())
        .filter(|&index| {
            !matches!(
                timeline.items().get(index),
                Some(Item::Notice { .. } | Item::Failure(_))
            )
        })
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
/// files, using `now` for file presence and `open` for expanded previews.
fn outputs(
    items: &[Item],
    turn: Range<usize>,
    revisions: &HashMap<&Path, usize>,
    now: &Facts<'_>,
    open: &HashSet<Fold<'static>>,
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
            change: if touched.contains(&(path, OutputChange::Created)) {
                OutputChange::Created
            } else {
                OutputChange::Changed
            },
            revision: revisions.get(path).copied().unwrap_or_default(),
            open: open.contains(&Fold::Lines(start, path.into())),
            source: open.contains(&Fold::Source(start, path.into())),
            gone: crate::model::outputs::is_gone(path, now.gone, now.elsewhere),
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
pub(crate) mod tests;
