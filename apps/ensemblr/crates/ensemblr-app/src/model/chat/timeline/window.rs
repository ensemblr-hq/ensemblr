//! The bounded window of entries one tab holds (phase 8, Builder A; the
//! plan's §3.3 and Q1): the newest page when it opens, older pages
//! prepended as the view nears the top (`ReadTimeline { before }`), newer
//! ones appended coming back down (`ReadTimeline { after }`), the far side
//! evicted past the cap, and each change's row operations (reset, splice,
//! remeasure) for the list. While the window doesn't hold the newest
//! entry, live appends only count as unseen; Jump to latest opens the
//! newest page again.
//!
//! **The fold** (departure 1): a row stands for one top-level entry; the
//! entries that complete it are its [`EntryRow::followers`], a Subagent's
//! own entries its [`EntryRow::steps`]:
//!
//! - a `ToolResult` follows its `ToolCall`; an `ApprovalAnswered`,
//!   `ApprovalWithdrawn` or `QuestionAnswered` its request; a turn's later
//!   `TaskList`s its first one;
//! - a Subagent's row is its `SubagentStarted`: the `Agent` or `Task` call
//!   that launched it (one entry before it), that call's result and its
//!   `SubagentEnded` follow it, so the card can read the call's input;
//! - a `TodoWrite` call and its result get no row: their `TaskList` shows
//!   them;
//! - an entry whose row the window doesn't hold, because it is older than
//!   the window's first entry, waits (`loose`) until a page brings that row
//!   in. A row evicted from the top leaves its later followers waiting the
//!   same way, so the page that brings it back finds them.
//!
//! Every entry is placed by its `seq`, so an entry read twice (a page that
//! overlaps what the feed sent) is placed once. A Subagent started inside a
//! Subagent is a step of its parent; its own steps aren't shown (Claude Code
//! doesn't nest them).

use std::borrow::Borrow;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use ensemblr_client::TimelinePage;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};

use super::rows::EntryRow;

/// The most top-level rows a window holds (the plan's §3.3).
pub(crate) const CAP: usize = 600;

/// The entries one page reads.
pub(crate) const PAGE: u32 = 100;

/// How near an edge, in rows, the view asks for the next page there.
pub(crate) const NEAR: usize = 20;

/// The rows past the view, each side, that eviction keeps: more than
/// [`NEAR`], so the rows it drops never bring the view near that edge.
const KEEP: usize = 2 * NEAR;

/// The edge of the window a page came in at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    /// An older page, above the first row.
    Top,
    /// A newer page, below the last row.
    Bottom,
}

/// The fewest rows an open or an older page leaves before the window asks
/// for another older page by itself, so a short window fills a tall view
/// without the user scrolling.
pub(crate) const FILL: usize = 150;

/// The calls that launch a Subagent (`ensemblr_harness::starts_subagent`):
/// their row is the Subagent's card.
pub(crate) const SUBAGENT_TOOLS: [&str; 2] = ["Agent", "Task"];

/// The call whose task list is the row (`sessions::normalize`'s).
pub(crate) const TODO_WRITE: &str = "TodoWrite";

/// What a change does to the list's rows, in order, each in the numbering
/// the ones before it left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RowOp {
    /// Every row is new: this many.
    Reset(usize),
    /// The rows in `range` were replaced by `count` new ones.
    Splice {
        /// The rows replaced.
        range: Range<usize>,
        /// How many took their place.
        count: usize,
    },
    /// The rows in the range changed in place.
    Remeasure(Range<usize>),
}

/// What an entry pairs with.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Key {
    /// A tool call, or the Subagent it launched, by call id.
    Call(String),
    /// A permission request or Questions, by request id.
    Request(String),
    /// A turn's task list.
    Tasks(u32),
}

/// Where an entry goes.
enum Place {
    /// A row of its own, which entries with this key complete.
    Lead(Option<Key>),
    /// The row with this key.
    Follow(Key),
    /// The steps of the Subagent launched by this call.
    Step(String),
    /// Nowhere: a `TodoWrite` call or its result.
    Hide,
}

/// An entry waiting for its row.
#[derive(Debug, Clone)]
struct Loose {
    /// It is a Subagent's step, not a follower.
    step: bool,
    entry: TimelineEntry,
}

/// The entries one tab holds, folded into rows.
#[derive(Debug, Clone, Default)]
pub(crate) struct Window {
    /// Ascending by their entry's `seq`.
    rows: Vec<Arc<EntryRow>>,
    /// The row of each key, by its entry's `seq`.
    leaders: HashMap<Key, TimelineSeq>,
    /// Entries whose row the window doesn't hold.
    loose: HashMap<Key, Vec<Loose>>,
    /// `TodoWrite` calls, whose results are hidden too.
    hidden: HashSet<String>,
    /// The oldest entry it holds.
    start: Option<TimelineSeq>,
    /// The newest entry it holds.
    end: Option<TimelineSeq>,
    more_before: bool,
    more_after: bool,
    unseen: u32,
    /// The newest entry the feed told of while it wasn't attached.
    newest: Option<TimelineSeq>,
}

/// Row operations as a change makes them, merged where they touch.
#[derive(Debug, Default)]
struct Ops(Vec<RowOp>);

impl Ops {
    fn insert(&mut self, at: usize) {
        if let Some(RowOp::Splice { range, count }) = self.0.last_mut()
            && range.start == range.end
            && (range.start..=range.start + *count).contains(&at)
        {
            *count += 1;
            return;
        }
        self.0.push(RowOp::Splice {
            range: at..at,
            count: 1,
        });
    }

    fn remove(&mut self, at: usize) {
        self.0.push(RowOp::Splice {
            range: at..at + 1,
            count: 0,
        });
    }

    fn changed(&mut self, at: usize) {
        match self.0.last_mut() {
            Some(RowOp::Splice { range, count })
                if (range.start..range.start + *count).contains(&at) => {}
            Some(RowOp::Remeasure(range)) if range.contains(&at) => {}
            Some(RowOp::Remeasure(range)) if range.end == at => range.end += 1,
            _ => self.0.push(RowOp::Remeasure(at..at + 1)),
        }
    }
}

impl Window {
    /// A window of `entries`, oldest first, and the reset that shows it.
    /// `more_before` and `more_after` say whether entries lie past it.
    pub(crate) fn open(
        entries: Vec<TimelineEntry>,
        more_before: bool,
        more_after: bool,
    ) -> (Self, RowOp) {
        let mut window = Self {
            more_before,
            more_after,
            ..Self::default()
        };
        let mut ops = Ops::default();
        for entry in entries {
            window.put(entry, &mut ops);
        }
        let rows = window.rows.len();
        (window, RowOp::Reset(rows))
    }

    /// The window of a page: the newest when the tab opens or jumps to the
    /// latest, or the one from a prompt the rail jumped to.
    pub(crate) fn of_page(page: TimelinePage) -> (Self, RowOp) {
        Self::open(page.entries, page.more, page.more_after)
    }

    /// The newest entry the feed or the rows put in this window's place
    /// has seen: what a page that replaces it must still reach.
    pub(crate) fn seen(&self) -> Option<TimelineSeq> {
        self.newest.max(self.end)
    }

    /// Takes `seen`, the newest entry a window it replaces saw: past this
    /// one's end, entries lie after it, and it asks for them.
    pub(crate) fn catch_up(&mut self, seen: Option<TimelineSeq>) {
        if seen > self.end {
            self.more_after = true;
            self.newest = seen;
        }
    }

    /// Its rows, oldest first.
    pub(crate) fn rows(&self) -> &[Arc<EntryRow>] {
        &self.rows
    }

    /// Older entries exist than it holds.
    pub(crate) const fn more_before(&self) -> bool {
        self.more_before
    }

    /// It holds the newest entry: live entries go in.
    pub(crate) const fn attached(&self) -> bool {
        !self.more_after
    }

    /// Top-level entries that arrived while it wasn't attached.
    pub(crate) const fn unseen(&self) -> u32 {
        self.unseen
    }

    /// The oldest entry it holds.
    pub(crate) const fn start(&self) -> Option<TimelineSeq> {
        self.start
    }

    /// The newest entry it holds.
    pub(crate) const fn end(&self) -> Option<TimelineSeq> {
        self.end
    }

    /// Whether `entries`, the feed's newest, continue it: they start no
    /// later than the entry after its newest. A window coming back down
    /// takes them as unseen, so it always continues.
    pub(crate) fn continues(&self, entries: &[TimelineEntry], earlier: bool) -> bool {
        if self.more_after {
            return true;
        }
        match (entries.first(), self.end) {
            (Some(first), Some(end)) => first.seq.0 <= end.0 + 1,
            (Some(_), None) => !earlier && !self.more_before,
            (None, _) => !earlier || self.end.is_some(),
        }
    }

    /// An older page, which the view asked for near the top.
    pub(crate) fn prepend(&mut self, page: TimelinePage) -> Vec<RowOp> {
        self.more_before = page.more;
        self.take(page.entries)
    }

    /// A newer page, which the view asked for coming back down: once it
    /// reaches the newest entry the window is attached again.
    pub(crate) fn append(&mut self, page: TimelinePage) -> Vec<RowOp> {
        let ops = self.take(page.entries);
        // The feed may have told of entries the page was read too early
        // to hold: it isn't there yet, and asks again.
        let behind = self.newest.is_some_and(|newest| Some(newest) > self.end);
        self.more_after = page.more_after || behind;
        if !self.more_after {
            self.unseen = 0;
            self.newest = None;
        }
        ops
    }

    /// Entries the feed sent: they go in while it is attached, and are
    /// counted as unseen while it isn't.
    pub(crate) fn live(&mut self, entries: Vec<TimelineEntry>) -> Vec<RowOp> {
        if self.more_after {
            self.newest = entries
                .iter()
                .map(|entry| entry.seq)
                .chain(self.newest)
                .max();
            let leads = entries
                .iter()
                .filter(|entry| matches!(self.place_of(entry), Place::Lead(_)))
                .count();
            self.unseen = self
                .unseen
                .saturating_add(u32::try_from(leads).unwrap_or(u32::MAX));
            return Vec::new();
        }
        self.take(entries)
    }

    /// Past [`CAP`] rows, drops rows from the side away from `arrived`, the
    /// edge a page just came in at; with none, from the side away from
    /// `visible`, the rows in view. The rows in view and [`KEEP`] around
    /// them stay, past the cap if need be: a row folded into a turn's work
    /// line draws nothing, so one view can span the whole window, and rows
    /// dropped from it would be read again at once.
    pub(crate) fn evict(
        &mut self,
        visible: &Range<usize>,
        cap: usize,
        arrived: Option<Edge>,
    ) -> Vec<RowOp> {
        let over = self.rows.len().saturating_sub(cap);
        let bottom = match arrived {
            Some(edge) => edge == Edge::Top,
            None => usize::midpoint(visible.start, visible.end) < self.rows.len() / 2,
        };
        let spare = if bottom {
            self.rows.len().saturating_sub(visible.end + KEEP)
        } else {
            visible.start.saturating_sub(KEEP)
        };
        match over.min(spare) {
            0 => Vec::new(),
            count if bottom => self.evict_bottom(count),
            count => self.evict_top(count),
        }
    }

    /// Whether to read an older page, before [`Self::start`] (the latest
    /// when it holds nothing): the view is near the top, or the window is
    /// short, and there is one.
    pub(crate) fn wants_older(&self, visible: &Range<usize>) -> bool {
        self.more_before && (visible.start <= NEAR || self.rows.len() < FILL)
    }

    /// The point to read a newer page after, when the view is near the
    /// bottom and the window isn't attached.
    pub(crate) fn wants_newer(&self, visible: &Range<usize>) -> Option<TimelineSeq> {
        (self.more_after && visible.end + NEAR >= self.rows.len())
            .then_some(self.end)
            .flatten()
    }

    /// The index of the row of `seq`.
    pub(crate) fn index_of(&self, seq: TimelineSeq) -> Option<usize> {
        self.rows
            .binary_search_by_key(&seq, |row| row.entry.seq)
            .ok()
    }

    /// Takes `entries` in, oldest first, skipping any it holds.
    fn take(&mut self, entries: Vec<TimelineEntry>) -> Vec<RowOp> {
        let mut ops = Ops::default();
        for entry in entries {
            self.put(entry, &mut ops);
        }
        ops.0
    }

    /// Places one entry.
    fn put(&mut self, entry: TimelineEntry, ops: &mut Ops) {
        self.start = Some(self.start.map_or(entry.seq, |start| start.min(entry.seq)));
        self.end = Some(self.end.map_or(entry.seq, |end| end.max(entry.seq)));
        match self.place(&entry) {
            Place::Hide => {}
            Place::Lead(key) => self.lead(entry, key.as_ref(), ops),
            Place::Follow(key) => self.follow(key, Loose { step: false, entry }, ops),
            Place::Step(call) => self.follow(Key::Call(call), Loose { step: true, entry }, ops),
        }
    }

    /// Where `entry` goes, noting a `TodoWrite` call as hidden.
    fn place(&mut self, entry: &TimelineEntry) -> Place {
        if let (None, EntryKind::ToolCall { call, tool, .. }) = (&entry.parent_call, &entry.kind)
            && tool == TODO_WRITE
        {
            self.hidden.insert(call.clone());
            self.loose.remove(&Key::Call(call.clone()));
        }
        self.place_of(entry)
    }

    /// Where `entry` goes.
    fn place_of(&self, entry: &TimelineEntry) -> Place {
        if let Some(call) = &entry.parent_call {
            return Place::Step(call.clone());
        }
        match &entry.kind {
            EntryKind::ToolCall { tool, .. } if tool == TODO_WRITE => Place::Hide,
            EntryKind::ToolCall { call, tool, .. } if SUBAGENT_TOOLS.contains(&tool.as_str()) => {
                Place::Follow(Key::Call(call.clone()))
            }
            EntryKind::ToolCall { call, .. } | EntryKind::SubagentStarted { call, .. } => {
                Place::Lead(Some(Key::Call(call.clone())))
            }
            EntryKind::ToolResult { call, .. } if self.hidden.contains(call) => Place::Hide,
            EntryKind::ToolResult { call, .. } | EntryKind::SubagentEnded { call, .. } => {
                Place::Follow(Key::Call(call.clone()))
            }
            EntryKind::ApprovalRequested { request, .. }
            | EntryKind::QuestionAsked { request, .. } => {
                Place::Lead(Some(Key::Request(request.clone())))
            }
            EntryKind::ApprovalAnswered { request, .. }
            | EntryKind::ApprovalWithdrawn { request }
            | EntryKind::QuestionAnswered { request, .. } => {
                Place::Follow(Key::Request(request.clone()))
            }
            EntryKind::TaskList { .. } => Place::Lead(Some(Key::Tasks(entry.turn))),
            _ => Place::Lead(None),
        }
    }

    /// A row of its own for `entry`, completed by what waited for `key`.
    /// A turn's task list that is older than the one leading its turn
    /// takes that one's place, and that one follows it.
    fn lead(&mut self, entry: TimelineEntry, key: Option<&Key>, ops: &mut Ops) {
        let at = self.rows.partition_point(|row| row.entry.seq < entry.seq);
        if self
            .rows
            .get(at)
            .is_some_and(|row| row.entry.seq == entry.seq)
        {
            return;
        }
        let mut row = EntryRow {
            entry,
            followers: Vec::new(),
            steps: Vec::new(),
        };
        if let Some(key) = key {
            if let Some(&led) = self.leaders.get(key) {
                if matches!(key, Key::Tasks(_)) && led > row.entry.seq {
                    // The later list's row goes; it and its followers
                    // follow this one.
                    if let Some(index) = self.index_of(led) {
                        let old = self.rows.remove(index);
                        ops.remove(index);
                        let old = Arc::unwrap_or_clone(old);
                        insert_sorted(&mut row.followers, old.entry);
                        for follower in old.followers {
                            insert_sorted(&mut row.followers, follower);
                        }
                    }
                } else if matches!(key, Key::Tasks(_)) {
                    let entry = row.entry;
                    self.follow(key.clone(), Loose { step: false, entry }, ops);
                    return;
                }
            }
            for loose in self.loose.remove(key).unwrap_or_default() {
                if loose.step {
                    insert_sorted(&mut row.steps, Arc::new(loose.entry));
                } else {
                    insert_sorted(&mut row.followers, loose.entry);
                }
            }
            self.leaders.insert(key.clone(), row.entry.seq);
        }
        let at = self
            .rows
            .partition_point(|each| each.entry.seq < row.entry.seq);
        self.rows.insert(at, Arc::new(row));
        ops.insert(at);
    }

    /// Puts `loose` in the row with `key`, or keeps it waiting for that row.
    fn follow(&mut self, key: Key, loose: Loose, ops: &mut Ops) {
        let index = self.leaders.get(&key).and_then(|&led| self.index_of(led));
        let Some(index) = index else {
            let waiting = self.loose.entry(key).or_default();
            if !waiting.iter().any(|each| each.entry.seq == loose.entry.seq) {
                waiting.push(loose);
            }
            return;
        };
        let Some(row) = self.rows.get_mut(index) else {
            return;
        };
        let row = Arc::make_mut(row);
        let added = if loose.step {
            insert_sorted(&mut row.steps, Arc::new(loose.entry))
        } else {
            insert_sorted(&mut row.followers, loose.entry)
        };
        if added {
            ops.changed(index);
        }
    }

    /// Drops the `count` newest rows: the window no longer holds the
    /// newest entry. What the kept rows' followers hold past its new end
    /// stays; a page that reads it again places it once.
    fn evict_bottom(&mut self, count: usize) -> Vec<RowOp> {
        let keep = self.rows.len() - count;
        let dropped: Vec<Arc<EntryRow>> = self.rows.drain(keep..).collect();
        let Some(first) = dropped.first() else {
            return Vec::new();
        };
        let end = TimelineSeq(first.entry.seq.0.saturating_sub(1));
        self.forget_leaders(&dropped);
        for waiting in self.loose.values_mut() {
            waiting.retain(|loose| loose.entry.seq <= end);
        }
        self.end = Some(end);
        self.more_after = true;
        vec![RowOp::Splice {
            range: keep..keep + count,
            count: 0,
        }]
    }

    /// Drops the `count` oldest rows. Their followers and steps newer than
    /// the new first row wait for them to come back.
    fn evict_top(&mut self, count: usize) -> Vec<RowOp> {
        let dropped: Vec<Arc<EntryRow>> = self.rows.drain(..count).collect();
        let Some(start) = self.rows.first().map(|row| row.entry.seq) else {
            return Vec::new();
        };
        self.forget_leaders(&dropped);
        for waiting in self.loose.values_mut() {
            waiting.retain(|loose| loose.entry.seq >= start);
        }
        for row in dropped {
            let Some(key) = key_of(&row.entry) else {
                continue;
            };
            let row = Arc::unwrap_or_clone(row);
            let later = row
                .followers
                .into_iter()
                .map(|entry| Loose { step: false, entry })
                .chain(row.steps.into_iter().map(|entry| Loose {
                    step: true,
                    entry: Arc::unwrap_or_clone(entry),
                }))
                .filter(|loose| loose.entry.seq >= start);
            self.loose.entry(key).or_default().extend(later);
        }
        self.loose.retain(|_, waiting| !waiting.is_empty());
        self.start = Some(start);
        self.more_before = true;
        vec![RowOp::Splice {
            range: 0..count,
            count: 0,
        }]
    }

    fn forget_leaders(&mut self, dropped: &[Arc<EntryRow>]) {
        for row in dropped {
            if let Some(key) = key_of(&row.entry)
                && self.leaders.get(&key) == Some(&row.entry.seq)
            {
                self.leaders.remove(&key);
            }
        }
    }
}

/// The key a leading `entry` holds.
fn key_of(entry: &TimelineEntry) -> Option<Key> {
    match &entry.kind {
        EntryKind::ToolCall { call, .. } | EntryKind::SubagentStarted { call, .. } => {
            Some(Key::Call(call.clone()))
        }
        EntryKind::ApprovalRequested { request, .. } | EntryKind::QuestionAsked { request, .. } => {
            Some(Key::Request(request.clone()))
        }
        EntryKind::TaskList { .. } => Some(Key::Tasks(entry.turn)),
        _ => None,
    }
}

/// Puts `entry` in `entries` by its `seq`, unless one with that `seq` is
/// there: whether it went in.
fn insert_sorted<T: Borrow<TimelineEntry>>(entries: &mut Vec<T>, entry: T) -> bool {
    match entries.binary_search_by_key(&entry.borrow().seq, |each| each.borrow().seq) {
        Ok(_) => false,
        Err(at) => {
            entries.insert(at, entry);
            true
        }
    }
}

#[cfg(test)]
mod tests;
