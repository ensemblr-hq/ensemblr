//! A tab's rows as the shared timeline's lines (ADR 0131,
//! `docs/timeline.md`): the one view-model both apps draw, with
//! `Preset::ensemblr()`. Each row of the list keeps its place and draws
//! the lines [`build`] gives it, none for a row a settled turn folded away,
//! so the list still splices only what changed.
//!
//! A settled turn folds by the shared rule (`ensemblr_ui::timeline::fold`):
//! its work up to its last call becomes one line at its first row, which
//! opens the ledger in place; its answer, its long messages, Subagents and
//! what still needs the user stay in view; its diff summary follows the
//! answer. A line keeps the row it came from when it can, and moves down
//! only to keep the fold's order.

mod background;
mod calls;
mod command_output;
mod connectors;
pub(crate) use command_output::hidden_lines;
mod control;
mod edits;
mod entries;
mod live;
pub(crate) mod paths;
mod questions;
mod test_runs;
mod turns;

use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

use ensemblr_client::SessionDetail;
use ensemblr_core::HarnessId;
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_ui::timeline::{Entry, Id, InCard, Line};
use gpui::SharedString;

pub(crate) use self::calls::input_text;
pub(crate) use self::entries::{attachment as prompt_file, inline as token_ranges};
pub(crate) use self::live::{LiveBlock, RunningCall, UnderWay, live_lines};
pub(crate) use self::turns::edited;

use super::Row;
use super::rows::EntryRow;
use crate::model::workspaces::Store;

/// What a line stands for, packed into its `Id::source` so a press finds
/// it again whatever moved meanwhile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// An entry: a row's own, or one of a Subagent's steps.
    Entry(TimelineSeq),
    /// A settled turn: its work line or its diff summary.
    Turn(u32),
    /// A prompt sent and not yet recorded.
    Pending(u64),
    /// A block still being written, by its place in the live tail.
    Live(usize),
    /// Older entries loading, or the working row.
    Other,
}

/// Where a [`Source`]'s kind sits in its packed form.
const TAG: u32 = 56;

impl Source {
    /// A line's id: keyed `key`, standing for this.
    pub(crate) fn id(self, key: impl Into<SharedString>) -> Id {
        Id::new(key, self.pack())
    }

    /// What the line `id` stands for.
    pub(crate) fn of(id: &Id) -> Option<Self> {
        let packed = u64::try_from(id.source).ok()?;
        let value = packed & ((1 << TAG) - 1);
        Some(match packed >> TAG {
            1 => Self::Entry(TimelineSeq(value)),
            2 => Self::Turn(u32::try_from(value).ok()?),
            3 => Self::Pending(value),
            4 => Self::Live(usize::try_from(value).ok()?),
            5 => Self::Other,
            _ => return None,
        })
    }

    fn pack(self) -> usize {
        let (tag, value): (u64, u64) = match self {
            Self::Entry(seq) => (1, seq.0),
            Self::Turn(turn) => (2, u64::from(turn)),
            Self::Pending(id) => (3, id),
            Self::Live(index) => (4, u64::try_from(index).unwrap_or(0)),
            Self::Other => (5, 0),
        };
        usize::try_from(tag << TAG | value & ((1 << TAG) - 1)).unwrap_or(0)
    }
}

/// What the lines read beyond the rows.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Facts<'a> {
    /// Session titles and availability from the app, when supplied.
    pub(crate) store: Option<&'a Store>,
    /// The turn that runs now, if one does.
    pub(crate) running: Option<u32>,
    /// What the Session waits on and offers, once known: until then every
    /// request counts as waiting.
    pub(crate) detail: Option<&'a SessionDetail>,
    /// The Session's Harness, when known.
    pub(crate) agent: Option<HarnessId>,
    /// The Workspace's worktree, which paths show under.
    pub(crate) root: Option<&'a Path>,
    /// Now, in milliseconds since the epoch.
    pub(crate) now: i64,
    /// Whether tool calls show open until toggled (`toolCallCollapse`).
    pub(crate) calls_open: bool,
    /// The entries the user toggled from how they show by default.
    pub(crate) flipped: &'a HashSet<TimelineSeq>,
    /// The settled turns whose work line the user toggled.
    pub(crate) turns_flipped: &'a HashSet<u32>,
    /// The settled Turns whose full diff summaries are shown.
    pub(crate) shown_changes: &'a HashSet<u32>,
    /// The prompt a Session branch was last asked from, and where it is.
    pub(crate) branch: Option<(TimelineSeq, &'a ensemblr_ui::timeline::BranchState)>,
    /// The edited files git leaves out of the worktree, as the calls name
    /// them: no diff summary lists them.
    pub(crate) ignored: &'a HashSet<PathBuf>,
    /// The calls whose move to the background waits for the daemon's answer.
    pub(crate) moves: &'a HashSet<String>,
    /// The Session's armed Continue at reset, and why the daemon last
    /// refused the switch.
    pub(crate) resets: ResetFacts<'a>,
}

/// What a rate-limit row reads about Continue at reset and signing in.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ResetFacts<'a> {
    /// The newest failure when it ended the newest turn: the only row with
    /// a primary button, a live countdown or switch, and the Sign-in run.
    pub(crate) latest_failure: Option<TimelineSeq>,
    /// The Session's modes, once known: a Turn off row shows only while its
    /// mode is on.
    pub(crate) modes: Option<ensemblr_core::modes::SessionModes>,
    /// The Harness's Sign-in as Setup offers it, when it offers one.
    pub(crate) sign_in: Option<SignInFacts>,
    /// The Session's armed continue.
    pub(crate) armed: Option<ensemblr_client::ContinueAt>,
    /// Why the daemon refused the last press of the switch.
    pub(crate) refused: Option<&'a str>,
    /// A start block shows the Session's cause: a prompt that wasn't sent
    /// carries one muted line, not a second error.
    pub(crate) start_blocked: bool,
}

/// Where the Harness's Sign-in stands, for a signed-out row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SignInFacts {
    /// Whether a sign-in runs now: Retry waits for it.
    pub(crate) running: bool,
    /// Whether Setup's check of the Harness passes now.
    pub(crate) signed_in: bool,
}

impl Facts<'_> {
    /// Whether the entry `seq` shows open, `default` unless toggled.
    pub(crate) fn open(&self, seq: TimelineSeq, default: bool) -> bool {
        default != self.flipped.contains(&seq)
    }
}

/// The lines of a tab's rows.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Built {
    /// Every line, in the column's order.
    pub(crate) lines: Vec<Line>,
    /// Each row's lines, by the row's index.
    pub(crate) rows: Vec<Range<usize>>,
    /// Whether a line reads the clock: a Subagent at work, or a call
    /// waiting for the user.
    pub(crate) timed: bool,
    /// Session destinations whose current labels can affect these lines.
    control_tabs: std::collections::BTreeSet<ensemblr_core::SessionId>,
}

impl Built {
    /// Hashes the current labels and open state of the Sessions referenced by these lines.
    pub(crate) fn control_tabs_revision(&self, store: Option<&Store>) -> Option<u64> {
        use std::hash::{DefaultHasher, Hash, Hasher};

        if self.control_tabs.is_empty() {
            return None;
        }
        let mut revision = DefaultHasher::new();
        for &id in &self.control_tabs {
            (id, control::tab_state(id, store)).hash(&mut revision);
        }
        Some(revision.finish())
    }

    /// The lines of row `row`.
    pub(crate) fn of_row(&self, row: usize) -> Range<usize> {
        self.rows.get(row).cloned().unwrap_or(0..0)
    }

    /// The last line before row `row`'s, for the room above what follows.
    pub(crate) fn before(&self, row: usize) -> Option<&Line> {
        let start = self.of_row(row).start;
        start.checked_sub(1).and_then(|at| self.lines.get(at))
    }
}

/// The lines of `rows`.
pub(crate) fn build(rows: &[Row], facts: &Facts<'_>) -> Built {
    let times = turns::Times::of(rows);
    let newest_failed = entries::newest_failed_echo(rows);
    let connectors_turn = connectors::first_turn(rows);
    let mut placed: Vec<(usize, Line)> = Vec::new();
    let mut at = 0;
    while let Some(row) = rows.get(at) {
        match row {
            Row::LoadingOlder => {
                placed.push((at, Line::new(Source::Other.id("older"), Entry::Loading)));
                at += 1;
            }
            Row::Pending { id, message, state } => {
                placed.push((
                    at,
                    entries::pending(
                        *id,
                        message,
                        state,
                        facts.resets.start_blocked && newest_failed == Some(at),
                    ),
                ));
                at += 1;
            }
            Row::Live => at += 1,
            Row::Entry(first) => {
                let turn = first.entry.turn;
                let group: Vec<(usize, &EntryRow)> = rows
                    .get(at..)
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .map_while(|(offset, row)| match row {
                        Row::Entry(entry) if entry.entry.turn == turn => {
                            Some((at + offset, &**entry))
                        }
                        _ => None,
                    })
                    .collect();
                at += group.len();
                placed.extend(turns::place(&group, facts, &times, connectors_turn));
            }
        }
    }
    let mut built = Built {
        timed: placed.iter().any(|(_, line)| is_timed(&line.entry)),
        ..Built::default()
    };
    lay_out(&mut built, placed, rows.len());
    built.control_tabs = control::complete(&mut built.lines, rows, facts.store);
    mark_latest(&mut built.lines);
    stack_subagents(&mut built.lines);
    built
}

/// `placed`, each with the row it goes in, as the column's lines and each
/// row's range of them.
fn lay_out(built: &mut Built, placed: Vec<(usize, Line)>, rows: usize) {
    built.rows = vec![0..0; rows];
    let mut placed = placed.into_iter().peekable();
    for row in 0..rows {
        let start = built.lines.len();
        while let Some((_, line)) = placed.next_if(|(at, _)| *at == row) {
            built.lines.push(line);
        }
        if let Some(range) = built.rows.get_mut(row) {
            *range = start..built.lines.len();
        }
    }
}

/// The newest final answer always shows its actions; earlier ones on
/// hover.
fn mark_latest(lines: &mut [Line]) {
    let latest = lines
        .iter_mut()
        .rev()
        .find_map(|line| match &mut line.entry {
            Entry::Answer(answer) if answer.last => Some(answer),
            _ => None,
        });
    if let Some(answer) = latest {
        answer.latest = true;
    }
}

/// Subagents started together share a frame: a card followed at once by
/// another is stacked on it, and so is the last line of an opened one.
fn stack_subagents(lines: &mut [Line]) {
    for at in 1..lines.len() {
        let next_is_card = lines
            .get(at)
            .is_some_and(|line| matches!(line.entry, Entry::SubAgent(_)) && !line.step);
        let Some(before) = lines.get_mut(at - 1) else {
            continue;
        };
        if let InCard::Last { stacked } = &mut before.in_card {
            *stacked = next_is_card;
        }
        if let Entry::SubAgent(card) = &mut before.entry {
            card.stacked = next_is_card;
        }
    }
}

/// Whether `entry` reads the clock.
fn is_timed(entry: &Entry) -> bool {
    use ensemblr_ui::timeline::CallState;
    match entry {
        Entry::SubAgent(card) => card.state == CallState::Running,
        Entry::Tool(call) => call.state == CallState::AwaitingApproval,
        _ => false,
    }
}

#[cfg(test)]
mod connectors_tests;
#[cfg(test)]
mod failure_tests;
#[cfg(test)]
mod tests;
