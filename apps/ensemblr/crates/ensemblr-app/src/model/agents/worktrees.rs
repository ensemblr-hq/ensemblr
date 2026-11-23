//! The Agents tab's groups (phase 21, ADR 0206): a Workspace's rows split by
//! the worktree each Session runs in. The root comes first with its branch,
//! then each live Child worktree in the order it was cut, and a merged or
//! discarded one only while closed Sessions of it are listed. A group's
//! header carries the child's numbers and its state mark; a delegation tree
//! whose members sit in different worktrees shows each member in its own
//! group, indented from that group's top (the hue still ties the tree
//! together). No GPUI.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use ensemblr_client::WorktreeSummary;
use ensemblr_core::worktree::MergeRefusal;
use ensemblr_core::{SessionId, WorkspaceId, WorktreeId, WorktreeState};
use ensemblr_ui::status_mark::{Shape, Tone};

use super::{AgentRow, rows};
use crate::model::chat::ChatTabs;
use crate::model::workspaces::Store;

/// What a group's header marks (ADR 0138's shared set).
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
    /// The mark's shape and tone, from the shared set.
    pub(crate) const fn look(self) -> (Shape, Tone) {
        match self {
            Self::Idle => (Shape::Branch, Tone::Idle),
            Self::Working => (Shape::Working, Tone::Ink),
            Self::Ready => (Shape::PullRequestReady, Tone::Finished),
            Self::Conflicts => (Shape::Conflict, Tone::Failed),
            Self::Merged => (Shape::Merged, Tone::Merged),
            Self::Discarded => (Shape::Stopped, Tone::Idle),
        }
    }
}

/// A group's header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Header {
    /// The child; `None` for the root.
    pub(crate) worktree: Option<WorktreeId>,
    /// The child's name, or the root's.
    pub(crate) name: String,
    /// Its branch.
    pub(crate) branch: String,
    /// Its state, `None` for the root.
    pub(crate) state: Option<WorktreeState>,
    /// What it marks; `None` for the root, which only names a place.
    pub(crate) mark: Option<WorktreeMark>,
    /// Commits it holds that the root lacks.
    pub(crate) ahead: Option<u32>,
    /// Commits the root holds that it lacks.
    pub(crate) behind: Option<u32>,
    /// Its uncommitted files.
    pub(crate) dirty: Option<u32>,
}

impl Header {
    /// Whether the child is live: its actions show.
    pub(crate) fn live(&self) -> bool {
        self.state == Some(WorktreeState::Live)
    }
}

/// One worktree's rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Group {
    /// Its header; `None` while the Workspace has no child, so a plain
    /// Workspace's tab looks as it always did.
    pub(crate) header: Option<Header>,
    /// The last merge back's refusal, shown under the header.
    pub(crate) refusal: Option<MergeRefusal>,
    /// Its Sessions in their trees' order.
    pub(crate) rows: Vec<AgentRow>,
}

/// `workspace`'s groups. `refusals` are the last refused merge backs, by
/// child: a conflict marks its child until another merge back is asked.
pub(crate) fn groups(
    store: &Store,
    tabs: &ChatTabs,
    workspace: WorkspaceId,
    show_closed: bool,
    refusals: &BTreeMap<WorktreeId, MergeRefusal>,
) -> Vec<Group> {
    let everyone = rows(store, tabs, workspace, show_closed);
    let Some(summary) = store.workspace(workspace) else {
        return plain(everyone);
    };
    if summary.children.is_empty() {
        return plain(everyone);
    }
    let known: Vec<WorktreeId> = summary.children.iter().map(|child| child.id).collect();
    let mut per_child: HashMap<WorktreeId, Vec<AgentRow>> = HashMap::new();
    let mut root = Vec::new();
    for row in everyone {
        match row.worktree.filter(|id| known.contains(id)) {
            Some(id) => per_child.entry(id).or_default().push(row),
            None => root.push(row),
        }
    }
    let root_header = Header {
        worktree: None,
        name: crate::strings::child_worktrees::ROOT.to_owned(),
        branch: summary.branch.as_str().to_owned(),
        state: None,
        mark: None,
        ahead: None,
        behind: None,
        dirty: None,
    };
    let mut groups = vec![Group {
        header: Some(root_header),
        refusal: None,
        rows: reindented(root),
    }];
    for child in &summary.children {
        let rows = per_child.remove(&child.id).unwrap_or_default();
        let live = child.state == WorktreeState::Live;
        // A merged or discarded child shows only for the Sessions it closed.
        if !live && rows.is_empty() {
            continue;
        }
        let refusal = refusals.get(&child.id).filter(|_| live).cloned();
        groups.push(Group {
            header: Some(header_of(child, &rows, refusal.as_ref())),
            refusal,
            rows: reindented(rows),
        });
    }
    groups
}

/// Where a child lives, from its Workspace's folder
/// (`<root>/workspaces/<repo-slug>/<workspace-slug>`) and its branch
/// (`<root branch>--<child slug>`): `<root>/worktrees/<repo-slug>/
/// <workspace-slug>/<child-slug>` (ADR 0205). `None` for a folder or a
/// branch that doesn't follow those shapes.
pub(crate) fn folder(workspace: &Path, branch: &str) -> Option<PathBuf> {
    let slug = branch.rsplit_once("--").map(|(_, slug)| slug)?;
    if slug.is_empty() {
        return None;
    }
    let repo = workspace.parent()?;
    let workspaces = repo.parent()?;
    if workspaces.file_name()? != "workspaces" {
        return None;
    }
    Some(
        workspaces
            .parent()?
            .join("worktrees")
            .join(repo.file_name()?)
            .join(workspace.file_name()?)
            .join(slug),
    )
}

/// One group with no header: a Workspace without children.
fn plain(rows: Vec<AgentRow>) -> Vec<Group> {
    if rows.is_empty() {
        return Vec::new();
    }
    vec![Group {
        header: None,
        refusal: None,
        rows,
    }]
}

/// `child`'s header: its numbers, and its mark worked out from its state,
/// its Sessions and the last refusal.
fn header_of(child: &WorktreeSummary, rows: &[AgentRow], refusal: Option<&MergeRefusal>) -> Header {
    let working = child.working > 0
        || rows
            .iter()
            .any(|row| !row.closed && row.mark == ensemblr_core::activity::Mark::Working);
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
    Header {
        worktree: Some(child.id),
        name: child.name.to_string(),
        branch: child.branch.as_str().to_owned(),
        state: Some(child.state.clone()),
        mark: Some(mark),
        ahead: child.ahead,
        behind: child.behind,
        dirty: child.dirty,
    }
}

/// `rows` with each depth worked out again inside the group: a Session
/// whose parent sits in another worktree stands at the group's top, and its
/// own sub-agents indent from it.
fn reindented(mut rows: Vec<AgentRow>) -> Vec<AgentRow> {
    let mut depths: HashMap<SessionId, u8> = HashMap::new();
    for row in &mut rows {
        let depth = row
            .parent
            .and_then(|parent| depths.get(&parent))
            .map_or(0, |parent| parent.saturating_add(1));
        row.depth = depth;
        depths.insert(row.session, depth);
    }
    rows
}

#[cfg(test)]
mod tests;
