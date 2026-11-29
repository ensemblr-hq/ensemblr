//! The worktree mark of an Agents row (phase 21, ADR 0206, 0208): a Session
//! that works in a Child worktree carries what the worktree says, in its own
//! row, where the Agents tab once drew a header per worktree. The mark's
//! tooltip holds what the header showed: the child's state, its branch, how
//! far it is from the root, its uncommitted files and the last merge back's
//! refusal. The row's menu offers a live child's Merge, Discard, Open terminal
//! here and Reveal. A Session in the root carries nothing. No GPUI.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use ensemblr_client::WorktreeSummary;
use ensemblr_core::activity::Mark;
use ensemblr_core::worktree::MergeRefusal;
use ensemblr_core::{WorkspaceId, WorktreeId, WorktreeState};

use super::AgentRow;
use crate::model::chat::ChatTabs;
use crate::model::workspaces::Store;
use crate::strings::child_worktrees as words;

/// What a child's mark says it is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WorktreeMark {
    /// Nothing runs and nothing waits to merge.
    Idle,
    /// A Session works in it.
    Working,
    /// It has commits ahead of the root and nothing runs.
    Ready,
    /// The last merge back was refused for conflicts.
    Conflicts,
    /// It was merged into the root.
    Merged,
    /// It was discarded.
    Discarded,
}

impl WorktreeMark {
    /// The tooltip's first line.
    fn said(self) -> &'static str {
        match self {
            Self::Idle => words::MARK_IDLE.get(),
            Self::Working => words::MARK_WORKING.get(),
            Self::Ready => words::MARK_READY.get(),
            Self::Conflicts => words::MARK_CONFLICTS.get(),
            Self::Merged => words::MARK_MERGED.get(),
            Self::Discarded => words::MARK_DISCARDED.get(),
        }
    }
}

/// What a row's menu can do to its child's worktree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Act {
    /// Merge it back into the root.
    Merge,
    /// Discard it, after asking.
    Discard,
    /// Open a terminal in its folder.
    Terminal,
    /// Show its folder.
    Reveal,
}

impl Act {
    /// The menu item's label.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Merge => words::ROW_MERGE.get(),
            Self::Discard => words::ROW_DISCARD.get(),
            Self::Terminal => words::ROW_TERMINAL.get(),
            Self::Reveal => words::ROW_REVEAL.get(),
        }
    }
}

/// The child worktree a row's Session runs in, as the row's mark and menu
/// need it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Child {
    /// Its id.
    pub(crate) id: WorktreeId,
    /// Its name.
    pub(crate) name: String,
    /// Its branch.
    pub(crate) branch: String,
    /// Its state.
    pub(crate) state: WorktreeState,
    /// What it is doing.
    pub(crate) mark: WorktreeMark,
    /// Commits it holds that the root lacks.
    pub(crate) ahead: Option<u32>,
    /// Commits the root holds that it lacks.
    pub(crate) behind: Option<u32>,
    /// Its uncommitted files.
    pub(crate) dirty: Option<u32>,
    /// The last merge back's refusal, while it is live.
    pub(crate) refusal: Option<MergeRefusal>,
}

impl Child {
    /// Whether it is live: its menu has items.
    pub(crate) fn live(&self) -> bool {
        self.state == WorktreeState::Live
    }

    /// What the row's menu offers, Discard last: all four for a live child,
    /// none for one merged or discarded.
    pub(crate) fn acts(&self) -> &'static [Act] {
        if self.live() {
            &[Act::Merge, Act::Terminal, Act::Reveal, Act::Discard]
        } else {
            &[]
        }
    }

    /// What the mark's tooltip says: the name and state, the branch, the
    /// distance from the root, the uncommitted files, and a refused merge
    /// back with its first files.
    pub(crate) fn tip(&self) -> String {
        let mut lines = vec![format!("{} \u{b7} {}", self.name, self.mark.said())];
        lines.push(self.branch.clone());
        let numbers: Vec<String> = words::drift(self.ahead, self.behind)
            .into_iter()
            .chain(
                self.dirty
                    .filter(|files| *files > 0)
                    .map(words::uncommitted),
            )
            .collect();
        if !numbers.is_empty() {
            lines.push(numbers.join(" \u{b7} "));
        }
        if let Some(refusal) = &self.refusal {
            let text = words::refusal(refusal);
            lines.push(text.headline.clone());
            // One line for the files keeps the worst case at six lines, under
            // the tooltip's eight.
            if !text.files.is_empty() {
                let more = text.more_line().map(|more| format!(" {more}"));
                lines.push(format!(
                    "{}{}",
                    text.files.join(", "),
                    more.unwrap_or_default()
                ));
            }
        }
        lines.join("\n")
    }
}

/// Why `act` can't run now, given the child's folder as the app knows it
/// (its path, and whether it is on this computer): a terminal and a reveal
/// need the folder, a reveal needs it local. One rule for the row's menu and
/// the palette's pickers.
pub(crate) fn unavailable(act: Act, folder: Option<&(PathBuf, bool)>) -> Option<&'static str> {
    match (act, folder) {
        (Act::Terminal | Act::Reveal, None) => Some(words::NO_FOLDER.get()),
        (Act::Reveal, Some((_, false))) => Some(words::FOLDER_ELSEWHERE.get()),
        _ => None,
    }
}

/// `workspace`'s rows with each Session's child worktree mark worked out.
/// `refusals` are the last refused merge backs, by child: a conflict marks
/// its child until another merge back is asked.
pub(crate) fn rows(
    store: &Store,
    tabs: &ChatTabs,
    workspace: WorkspaceId,
    show_closed: bool,
    refusals: &BTreeMap<WorktreeId, MergeRefusal>,
) -> Vec<AgentRow> {
    let mut rows = super::rows(store, tabs, workspace, show_closed);
    let Some(summary) = store
        .workspace(workspace)
        .filter(|s| !s.children.is_empty())
    else {
        return rows;
    };
    // A child with a Session at work shows it before its count arrives.
    let busy: HashSet<WorktreeId> = rows
        .iter()
        .filter(|row| !row.closed && row.mark == Mark::Working)
        .filter_map(|row| row.worktree)
        .collect();
    for row in &mut rows {
        row.child = row
            .worktree
            .and_then(|id| summary.children.iter().find(|child| child.id == id))
            .map(|child| child_of(child, busy.contains(&child.id), refusals.get(&child.id)));
    }
    rows
}

/// `child`'s mark data, from its state, whether a Session works in it and
/// the last refusal.
fn child_of(child: &WorktreeSummary, busy: bool, refusal: Option<&MergeRefusal>) -> Child {
    let live = child.state == WorktreeState::Live;
    let refusal = refusal.filter(|_| live).cloned();
    let working = child.working > 0 || busy;
    let mark = match &child.state {
        WorktreeState::Merged { .. } => WorktreeMark::Merged,
        WorktreeState::Discarded => WorktreeMark::Discarded,
        WorktreeState::Live if matches!(refusal, Some(MergeRefusal::Conflicts { .. })) => {
            WorktreeMark::Conflicts
        }
        WorktreeState::Live if working => WorktreeMark::Working,
        WorktreeState::Live if child.ahead.is_some_and(|ahead| ahead > 0) => WorktreeMark::Ready,
        WorktreeState::Live => WorktreeMark::Idle,
    };
    Child {
        id: child.id,
        name: child.name.to_string(),
        branch: child.branch.as_str().to_owned(),
        state: child.state.clone(),
        mark,
        ahead: child.ahead,
        behind: child.behind,
        dirty: child.dirty,
        refusal,
    }
}

#[cfg(test)]
mod tests;
