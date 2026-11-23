//! Where a child worktree shows outside the Agents panel (phase 21, ADR
//! 0205, 0206): which child a Session runs in, what a title band's branch
//! chip says, and the live children a sidebar row or Board card counts.
//! Plain data and no GPUI; the views in `ui::worktree_marks` draw it.

use ensemblr_client::{SessionSummary, WorkspaceSummary, WorktreeSummary};
use ensemblr_core::WorktreeState;

use crate::strings::worktree_marks as words;

/// The most of one branch the title band's chip shows before it loses its
/// middle.
pub(crate) const CHIP_BRANCH: usize = 24;

/// `workspace`'s live children, as the Workspace lists them.
pub(crate) fn live(workspace: &WorkspaceSummary) -> Vec<&WorktreeSummary> {
    workspace
        .children
        .iter()
        .filter(|child| child.state == WorktreeState::Live)
        .collect()
}

/// What a sidebar row or Board card counts: its live children, and
/// whether a Session in one of them works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Count {
    /// How many children are live.
    pub(crate) live: usize,
    /// Any Session in them works.
    pub(crate) working: bool,
}

/// `workspace`'s count; `None` at zero, so the glyph stays hidden.
pub(crate) fn count(workspace: &WorkspaceSummary) -> Option<Count> {
    let live = live(workspace);
    (!live.is_empty()).then(|| Count {
        live: live.len(),
        working: live.iter().any(|child| child.working > 0),
    })
}

/// The child `session` runs in, among `workspace`'s; `None` for a root
/// Session, or a child the list doesn't hold.
pub(crate) fn of_session<'a>(
    workspace: &'a WorkspaceSummary,
    session: &SessionSummary,
) -> Option<&'a WorktreeSummary> {
    let id = session.worktree?;
    workspace.children.iter().find(|child| child.id == id)
}

/// What the title band's branch chip says for a child: its branch, an
/// arrow, the root's branch, each cut in the middle past [`CHIP_BRANCH`].
pub(crate) fn chip(child: &WorktreeSummary, workspace: &WorkspaceSummary) -> String {
    format!(
        "{} {} {}",
        cut_middle(child.branch.as_str(), CHIP_BRANCH),
        words::INTO,
        cut_middle(workspace.branch.as_str(), CHIP_BRANCH)
    )
}

/// `text` cut to `max` characters by an ellipsis in the middle, so both
/// its start and its end show.
pub(crate) fn cut_middle(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_owned();
    }
    let head = max.saturating_sub(1) / 2;
    let tail = max.saturating_sub(1) - head;
    let start: String = chars.iter().take(head).collect();
    let end: String = chars
        .iter()
        .skip(chars.len().saturating_sub(tail))
        .collect();
    format!("{start}\u{2026}{end}")
}

#[cfg(test)]
mod tests;
