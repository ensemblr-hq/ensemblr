//! User folds for tool calls, work lines and Turn diff summaries.

use std::collections::HashSet;

use ensemblr_core::timeline::TimelineSeq;
use gpui::Context;

use super::{SessionTimeline, ToolCalls};

impl SessionTimeline {
    /// Whether the row of `seq` shows expanded: the default, unless the
    /// user toggled it.
    pub(crate) fn is_expanded(&self, seq: TimelineSeq) -> bool {
        (self.tool_calls == ToolCalls::Expanded) != self.toggled.contains(&seq)
    }

    /// The entries toggled from how they show by default.
    pub(crate) const fn toggled(&self) -> &HashSet<TimelineSeq> {
        &self.toggled
    }

    /// The settled turns whose work line was toggled.
    pub(crate) const fn toggled_turns(&self) -> &HashSet<u32> {
        &self.toggled_turns
    }

    /// Returns the Turns whose full diff summaries are shown.
    pub(crate) const fn shown_changes(&self) -> &HashSet<u32> {
        &self.shown_changes
    }

    /// Whether tool calls show open until toggled.
    pub(crate) fn calls_open(&self) -> bool {
        self.tool_calls == ToolCalls::Expanded
    }

    /// Opens or folds the work line of the settled turn `turn`.
    pub(crate) fn toggle_turn(&mut self, turn: u32, cx: &mut Context<'_, Self>) {
        flip_turn(&mut self.toggled_turns, turn);
        self.row_toggled(None, cx);
    }

    /// Toggles the diff summary of `turn` and notifies `cx` so the view
    /// rebuilds and remeasures the changed row.
    pub(crate) fn toggle_changes(&mut self, turn: u32, cx: &mut Context<'_, Self>) {
        flip_turn(&mut self.shown_changes, turn);
        self.row_toggled(None, cx);
    }

    /// Expands or collapses the row of `seq` and notifies `cx`.
    pub(crate) fn toggle(&mut self, seq: TimelineSeq, cx: &mut Context<'_, Self>) {
        if !self.toggled.remove(&seq) {
            self.toggled.insert(seq);
        }
        self.row_toggled(self.row_index(seq), cx);
    }

    /// Revises the timeline, remeasures the toggled row at `index` if loaded,
    /// and notifies the observers in `cx`.
    fn row_toggled(&mut self, index: Option<usize>, cx: &mut Context<'_, Self>) {
        self.revision += 1;
        if let Some(index) = index {
            self.list.remeasure_items(index..index + 1);
        }
        cx.notify();
    }

    /// Collapse all (⌃O): flips how every tool call shows and forgets the
    /// rows toggled; rows are measured again as they come into view.
    pub(crate) fn collapse_all(&mut self, cx: &mut Context<'_, Self>) {
        self.tool_calls = match self.tool_calls {
            ToolCalls::Collapsed => ToolCalls::Expanded,
            ToolCalls::Expanded => ToolCalls::Collapsed,
        };
        self.toggled.clear();
        self.toggled_turns.clear();
        self.revision += 1;
        self.list.remeasure();
        cx.notify();
    }
}

/// Flips whether `turn` belongs to the set of toggled `turns`.
fn flip_turn(turns: &mut HashSet<u32>, turn: u32) {
    if !turns.remove(&turn) {
        turns.insert(turn);
    }
}
