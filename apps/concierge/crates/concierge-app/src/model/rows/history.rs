//! History layout and the changes its list must apply.
use super::{Row, rows};
use crate::model::timeline::Timeline;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

/// Something the user opens, keyed by an item index or stable call id.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Fold<'a> {
    Turn(usize),
    Call(Cow<'a, str>),
    ReadDetails(Cow<'a, str>),
    Message(usize),
    Lines(usize, Cow<'a, Path>),
    Source(usize, Cow<'a, Path>),
    AllFiles(usize),
}
/// Inputs borrowed from the Task and its files for one layout.
#[derive(Clone, Copy)]
pub(crate) struct Facts<'a> {
    pub(crate) timeline: &'a Timeline,
    pub(crate) gone: &'a HashSet<PathBuf>,
    pub(crate) elsewhere: &'a HashMap<PathBuf, String>,
    pub(crate) files_revision: u64,
    pub(crate) shared: bool,
    pub(crate) live: bool,
    pub(crate) working: bool,
    pub(crate) language: u64,
}
/// The edit to apply before measuring rows at their new indexes.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Change {
    pub(crate) edit: Option<Edit>,
    pub(crate) measure: Option<Measure>,
    pub(crate) moved: bool,
}
/// A fresh list or a replacement of its differing rows.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Edit {
    Reset(usize),
    Splice(Range<usize>, usize),
}
/// Rows whose cached heights need measuring again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Measure {
    Row(usize),
    All,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Seen {
    revision: u64,
    reads: u64,
    files: u64,
    shared: bool,
    live: bool,
    working: bool,
    language: u64,
}
/// Rows and everything opened in the Task history.
#[derive(Default)]
pub(crate) struct History {
    open: HashSet<Fold<'static>>,
    rows: Vec<Row>,
    partial: Option<usize>,
    newest_answer: Option<usize>,
    seen: Option<Seen>,
}
impl History {
    /// Follows `now`, returning the list change. A reread keeps only call-id folds;
    /// item indexes may name different items after the history is read again.
    pub(crate) fn follow(&mut self, now: &Facts<'_>) -> Change {
        let seen = Seen {
            revision: now.timeline.revision(),
            reads: now.timeline.reads(),
            files: now.files_revision,
            shared: now.shared,
            live: now.live,
            working: now.working,
            language: now.language,
        };
        if self.seen == Some(seen) {
            return Change {
                measure: self.partial.map(Measure::Row),
                ..Change::default()
            };
        }
        let reset = self.seen.is_none_or(|old| old.reads != seen.reads);
        let all = self
            .seen
            .is_some_and(|old| old.shared != seen.shared || old.language != seen.language);
        self.seen = Some(seen);
        if reset {
            self.open
                .retain(|fold| matches!(fold, Fold::Call(_) | Fold::ReadDetails(_)));
        }
        let mut change = self.lay_out(now);
        change.moved = true;
        if reset {
            change.edit = Some(Edit::Reset(self.rows.len()));
            change.measure = None;
        } else if all {
            change.measure = Some(Measure::All);
        }
        change
    }
    /// Flips `fold` using `now`, returning the list change without marking files moved.
    pub(crate) fn toggle(&mut self, fold: Fold<'static>, now: &Facts<'_>) -> Change {
        if !self.open.remove(&fold) {
            self.open.insert(fold);
        }
        self.lay_out(now)
    }
    /// Whether `fold` is open, without allocating an owned key.
    pub(crate) fn is_open(&self, fold: &Fold<'_>) -> bool {
        self.open.contains(fold)
    }
    /// The laid-out rows in reading order.
    pub(crate) fn rows(&self) -> &[Row] {
        &self.rows
    }
    /// The item containing the newest completed answer, if any.
    pub(crate) const fn newest_answer(&self) -> Option<usize> {
        self.newest_answer
    }
    /// Lays out `now` and returns the differing range and streaming row to measure.
    fn lay_out(&mut self, now: &Facts<'_>) -> Change {
        let rows = rows(now, &self.open);
        let edit = changed(&self.rows, &rows).map(|(range, count)| Edit::Splice(range, count));
        self.partial = rows.iter().position(|row| *row == Row::Partial);
        self.newest_answer = rows.iter().rev().find_map(|row| match row {
            Row::Item {
                item, answer: true, ..
            } => Some(*item),
            _ => None,
        });
        self.rows = rows;
        Change {
            edit,
            measure: self.partial.map(Measure::Row),
            moved: false,
        }
    }
}

/// Where `new` differs from `old`: the rows of `old` to replace, and how many
/// rows of `new` replace them. `None` when they're the same.
fn changed(old: &[Row], new: &[Row]) -> Option<(Range<usize>, usize)> {
    let same_start = old
        .iter()
        .zip(new)
        .take_while(|(old, new)| old == new)
        .count();
    if same_start == old.len() && same_start == new.len() {
        return None;
    }
    let same_end = old
        .iter()
        .skip(same_start)
        .rev()
        .zip(new.iter().skip(same_start).rev())
        .take_while(|(old, new)| old == new)
        .count();
    Some((
        same_start..old.len() - same_end,
        new.len() - same_start - same_end,
    ))
}

#[cfg(test)]
mod tests;
