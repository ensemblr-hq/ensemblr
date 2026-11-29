//! One turn's lines: as they come while it runs; once it ended, folded by
//! the shared rule (`ensemblr_ui::timeline::fold`), with its diff summary
//! and its Checkpoint after its answer.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_ui::timeline::{
    CallState, Changes, Checkpoint, Entry, FileDiff, Line, Part, ToolCall, WorkLine, fold,
};

use super::connectors::DownConnectors;
use super::entries::{self, Asks};
use super::{Facts, Row, Source};
use crate::model::chat::timeline::rows::EntryRow;
use crate::strings::chat::timeline as words;

/// When each entry was recorded, by its seq: what a thought's time runs
/// from, and a turn's.
#[derive(Debug, Default)]
pub(super) struct Times(BTreeMap<TimelineSeq, i64>);

impl Times {
    /// The times of every entry `rows` hold, their followers' and steps'
    /// too.
    pub(super) fn of(rows: &[Row]) -> Self {
        Self(
            rows.iter()
                .filter_map(|row| match row {
                    Row::Entry(entry) => Some(entry),
                    _ => None,
                })
                .flat_map(|entry| std::iter::once(&entry.entry).chain(&entry.followers))
                .map(|entry| (entry.seq, entry.at))
                .collect(),
        )
    }

    /// When the entry just before `seq` was recorded.
    pub(super) fn before(&self, seq: TimelineSeq) -> Option<i64> {
        self.0.range(..seq).next_back().map(|(_, at)| *at)
    }

    /// When the last entry from `first` to `last` was recorded.
    fn last_in(&self, first: TimelineSeq, last: TimelineSeq) -> Option<i64> {
        self.0.range(first..=last).map(|(_, at)| *at).max()
    }
}

/// How long, in ms, the turn `group` waited for the user: from each
/// approval request or Questions to its answer, overlaps counted once.
pub(super) fn waited(group: &[(usize, &EntryRow)]) -> i64 {
    let mut spans: Vec<(i64, i64)> = group
        .iter()
        .filter(|(_, row)| {
            matches!(
                row.entry.kind,
                EntryKind::ApprovalRequested { .. } | EntryKind::QuestionAsked { .. }
            )
        })
        .filter_map(|(_, row)| {
            let end = row.followers.iter().find(|follower| {
                matches!(
                    follower.kind,
                    EntryKind::ApprovalAnswered { .. }
                        | EntryKind::ApprovalWithdrawn { .. }
                        | EntryKind::QuestionAnswered { .. }
                )
            })?;
            Some((row.entry.at, end.at.max(row.entry.at)))
        })
        .collect();
    spans.sort_unstable();
    let mut total = 0;
    let mut reach = i64::MIN;
    for (start, end) in spans {
        let start = start.max(reach);
        if end > start {
            total += end - start;
        }
        reach = reach.max(end);
    }
    total
}

/// The lines of one turn's rows, `group`, each with the row it goes in.
/// Its Connector notices show only when it is `connectors_turn`, the
/// first turn of the timeline with any.
pub(super) fn place(
    group: &[(usize, &EntryRow)],
    facts: &Facts<'_>,
    times: &Times,
    connectors_turn: Option<u32>,
) -> Vec<(usize, Line)> {
    let Some(&(_, first)) = group.first() else {
        return Vec::new();
    };
    let turn = first.entry.turn;
    let running = facts.running == Some(turn);
    let asks = Asks::of(group, facts);
    let connectors = DownConnectors::of(group, connectors_turn == Some(turn));
    let mut sent: Option<&str> = None;
    let rows: Vec<(usize, Vec<Line>)> = group
        .iter()
        .map(|(at, row)| {
            if let EntryKind::UserPrompt { text, .. } = &row.entry.kind {
                sent = Some(text.as_str());
            }
            let lines = connectors
                .lines(row, facts)
                .unwrap_or_else(|| entries::lines(row, facts, times, (&asks, sent), running));
            (*at, lines)
        })
        .collect();
    if running {
        return rows
            .into_iter()
            .flat_map(|(at, lines)| lines.into_iter().map(move |line| (at, line)))
            .collect();
    }
    settled(&rows, group, facts, times)
}

/// A settled turn: its prompt, its work line, the ledger when opened, what
/// stays in view, its diff summary and its Checkpoint.
fn settled(
    rows: &[(usize, Vec<Line>)],
    group: &[(usize, &EntryRow)],
    facts: &Facts<'_>,
    times: &Times,
) -> Vec<(usize, Line)> {
    let Some(&(first_at, first)) = group.first() else {
        return Vec::new();
    };
    let turn = first.entry.turn;
    let prompt = matches!(first.entry.kind, EntryKind::UserPrompt { .. });
    let (head, body) = rows.split_at(usize::from(prompt).min(rows.len()));
    // Only the rows that draw something take part in the fold.
    let body: Vec<&(usize, Vec<Line>)> =
        body.iter().filter(|(_, lines)| !lines.is_empty()).collect();
    let parts: Vec<Part> = body
        .iter()
        .map(|(_, lines)| {
            lines
                .first()
                .map_or(Part::Other, |line| Part::of(&line.entry))
        })
        .collect();
    let folded = fold(&parts);
    let mut out: Vec<(usize, Line)> = head
        .iter()
        .flat_map(|(at, lines)| lines.iter().cloned().map(move |line| (*at, line)))
        .collect();
    let row_of = |index: usize| body.get(index).map(|(at, lines)| (*at, lines));
    if !folded.work.is_empty() {
        let open = facts.calls_open != facts.turns_flipped.contains(&turn);
        let at = body.first().map_or(first_at, |(at, _)| *at);
        let last = group
            .last()
            .map_or(first.entry.seq, |(_, row)| row.entry.seq);
        // The time the turn spent waiting for the user isn't work.
        let worked = times
            .last_in(first.entry.seq, last)
            .map(|end| millis(end - first.entry.at - waited(group)));
        let failure = folded
            .failed_last
            .and_then(row_of)
            .and_then(|(_, lines)| lines.first())
            .and_then(failure_of);
        out.push((
            at,
            Line::new(
                Source::Turn(turn).id(format!("t{turn}")),
                Entry::Work(WorkLine {
                    worked,
                    calls: folded.calls,
                    failed_calls: folded.failed_calls,
                    failure,
                    open,
                }),
            ),
        ));
        if open {
            for (at, lines) in folded.work.iter().filter_map(|index| row_of(*index)) {
                out.extend(lines.iter().cloned().map(|line| (at, line.as_step())));
            }
        }
    }
    for index in &folded.shown {
        let Some((at, lines)) = row_of(*index) else {
            continue;
        };
        let answer = folded.answer == Some(*index);
        out.extend(lines.iter().cloned().map(|mut line| {
            if let (true, Entry::Answer(said)) = (answer, &mut line.entry) {
                said.last = true;
            }
            (at, line)
        }));
    }
    let end = group.last().map_or(first_at, |(at, _)| *at);
    out.extend(changes(group, facts, turn).map(|line| (end, line)));
    out.extend(checkpoint(first, turn, out.iter().any(is_changes)).map(|line| (end, line)));
    keep_order(out)
}

/// `lines`, each moved down to a row no earlier than the line before it's,
/// so the column reads in the fold's order.
fn keep_order(lines: Vec<(usize, Line)>) -> Vec<(usize, Line)> {
    let mut row = 0;
    lines
        .into_iter()
        .map(|(at, line)| {
            row = row.max(at);
            (row, line)
        })
        .collect()
}

/// Why the failed call on `line` failed, for the work line.
fn failure_of(line: &Line) -> Option<gpui::SharedString> {
    let Entry::Tool(ToolCall {
        state: CallState::Failed { reason },
        verb,
        ..
    }) = &line.entry
    else {
        return None;
    };
    Some(
        reason
            .clone()
            .unwrap_or_else(|| crate::strings::chat::timeline::verb_failed(verb).into()),
    )
}

/// The files the calls of `rows` edit or write, as they name them: what
/// a diff summary may list, before what git leaves out is taken away.
pub(crate) fn edited(rows: &[Row]) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = rows
        .iter()
        .filter_map(|row| match row {
            Row::Entry(entry) => match &entry.entry.kind {
                EntryKind::ToolCall { tool, input, .. } => super::calls::edited_file(tool, input),
                _ => None,
            },
            _ => None,
        })
        .collect();
    files.sort();
    files.dedup();
    files
}

/// The file `row` edited or wrote, as shown, and its +/−; `None` for
/// another call, or one that failed.
fn edit(row: &EntryRow, facts: &Facts<'_>) -> Option<(PathBuf, String, usize, usize)> {
    let EntryKind::ToolCall { tool, input, .. } = &row.entry.kind else {
        return None;
    };
    let call = super::calls::said(tool, input, facts.root);
    let failed = super::calls::result(&row.followers).is_some_and(|(_, out)| out.is_error);
    let (Some(diff), Some(file), Some(shown), false) =
        (call.diff, call.call.file, call.call.target, failed)
    else {
        return None;
    };
    let (added, removed) = super::edits::counts(&diff);
    Some((file, shown.to_string(), added, removed))
}

/// The files a settled turn edited or wrote, each with its +/−, as its
/// diff summary, but those git leaves out (`.context/` and the rest it
/// ignores); `None` when it changed nothing else.
fn changes(group: &[(usize, &EntryRow)], facts: &Facts<'_>, turn: u32) -> Option<Line> {
    let mut files: Vec<(PathBuf, String, usize, usize)> = Vec::new();
    for (_, row) in group {
        let Some((file, shown, added, removed)) = edit(row, facts) else {
            continue;
        };
        if facts.ignored.contains(&file) {
            continue;
        }
        match files.iter_mut().find(|(path, ..)| *path == file) {
            Some(known) => {
                known.2 += added;
                known.3 += removed;
            }
            None => files.push((file, shown, added, removed)),
        }
    }
    (!files.is_empty()).then(|| {
        Line::new(
            Source::Turn(turn).id(format!("t{turn}")),
            Entry::Changes(Changes::Diff(
                files
                    .into_iter()
                    .map(|(_, path, added, removed)| FileDiff {
                        path: path.into(),
                        added,
                        removed,
                    })
                    .collect(),
            )),
        )
    })
}

/// The Checkpoint the turn started with, under what it changed: Restore
/// puts the Workspace's files back to before it.
fn checkpoint(first: &EntryRow, turn: u32, changed: bool) -> Option<Line> {
    let EntryKind::UserPrompt {
        checkpoint: Some(_),
        ..
    } = &first.entry.kind
    else {
        return None;
    };
    changed.then(|| {
        Line::new(
            Source::Turn(turn).id(format!("t{turn}")),
            Entry::Checkpoint(Checkpoint {
                label: words::CHECKPOINT.into(),
                can_restore: true,
            }),
        )
    })
}

fn is_changes((_, line): &(usize, Line)) -> bool {
    matches!(line.entry, Entry::Changes(_))
}

/// `ms` milliseconds, none below zero.
pub(super) fn millis(ms: i64) -> Duration {
    Duration::from_millis(u64::try_from(ms).unwrap_or(0))
}
