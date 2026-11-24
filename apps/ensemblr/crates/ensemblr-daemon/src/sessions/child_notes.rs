//! What a turn's brief says about Child worktrees (ADR 0206): the block of
//! a Session that works in a child, and for a root Session one line when
//! its live children changed since its last turn and a note after a child
//! merged back. What each root was told is kept in memory: after a restart
//! a root hears its live children once more and no old merge.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Mutex;

use ensemblr_core::worktree::WorktreeState;
use ensemblr_core::{SessionId, WorktreeId};
use ensemblr_policy::brief::{ChildBrief, MergedBrief, WorktreeBrief};

use crate::shared::Shared;
use crate::state::lock;
use crate::workspaces::children;

/// What each root Session was last told, and the files each merge changed.
#[derive(Debug, Default)]
pub(crate) struct ChildNotes {
    told: Mutex<HashMap<SessionId, Told>>,
    files: Mutex<HashMap<WorktreeId, Vec<String>>>,
}

/// The children a root Session's brief already named.
#[derive(Debug, Default)]
struct Told {
    live: BTreeSet<WorktreeId>,
    merged: BTreeSet<WorktreeId>,
}

/// What [`gather`] reads, which the brief borrows.
#[derive(Debug, Default)]
pub(crate) struct Gathered {
    child: Option<OwnedChild>,
    live_children: Option<Vec<String>>,
    merged: Vec<(String, Vec<String>)>,
}

#[derive(Debug)]
struct OwnedChild {
    name: String,
    folder: PathBuf,
    branch: String,
    root_branch: String,
}

impl Gathered {
    /// The brief's facts, borrowing `self` and `merged`, which
    /// [`Gathered::merged_briefs`] makes.
    pub(crate) fn brief<'a>(&'a self, merged: &'a [MergedBrief<'a>]) -> WorktreeBrief<'a> {
        WorktreeBrief {
            child: self.child.as_ref().map(|child| ChildBrief {
                name: &child.name,
                folder: &child.folder,
                branch: &child.branch,
                root_branch: &child.root_branch,
            }),
            live_children: self.live_children.as_deref(),
            merged,
        }
    }

    /// The merge notes, as the brief borrows them.
    pub(crate) fn merged_briefs(&self) -> Vec<MergedBrief<'_>> {
        self.merged
            .iter()
            .map(|(name, files)| MergedBrief { name, files })
            .collect()
    }
}

/// Remembers the files a merge changed, for the notes roots get next.
pub(crate) fn merged_files(shared: &Shared, worktree: WorktreeId, files: Vec<String>) {
    lock(&shared.sessions.child_notes.files).insert(worktree, files);
}

/// What `session`'s next turn says about worktrees. A root's notes are
/// spent here: each is told once.
pub(crate) fn gather(shared: &Shared, session: SessionId) -> Gathered {
    let Ok((workspace, record)) = super::recorded(shared, session) else {
        return Gathered::default();
    };
    let (own, live, merged, root_branch) = {
        let records = shared.state.records();
        let Some(entry) = records.workspaces.get(&workspace) else {
            return Gathered::default();
        };
        let children = &entry.workspace.children;
        let own = record
            .worktree
            .and_then(|id| children.get(&id))
            .map(|child| {
                (
                    child.id,
                    child.name.as_str().to_owned(),
                    child.branch.as_str().to_owned(),
                )
            });
        let live: Vec<(WorktreeId, String)> = entry
            .workspace
            .live_children()
            .map(|child| (child.id, child.name.as_str().to_owned()))
            .collect();
        let merged: Vec<(WorktreeId, String)> = children
            .values()
            .filter(|child| matches!(child.state, WorktreeState::Merged { .. }))
            .map(|child| (child.id, child.name.as_str().to_owned()))
            .collect();
        (
            own,
            live,
            merged,
            entry.workspace.branch.as_str().to_owned(),
        )
    };
    if record.worktree.is_some() {
        return child_of(shared, workspace, own, root_branch);
    }
    if super::modes::role_of(&record.lineage) != ensemblr_policy::Role::Root {
        return Gathered::default();
    }
    roots_notes(shared, session, &live, &merged)
}

/// The block of a Session in a child; empty when its child is gone.
fn child_of(
    shared: &Shared,
    workspace: ensemblr_core::WorkspaceId,
    own: Option<(WorktreeId, String, String)>,
    root_branch: String,
) -> Gathered {
    let Some((id, name, branch)) = own else {
        return Gathered::default();
    };
    let Some(folder) = children::path(shared, workspace, id) else {
        return Gathered::default();
    };
    Gathered {
        child: Some(OwnedChild {
            name,
            folder,
            branch,
            root_branch,
        }),
        ..Gathered::default()
    }
}

/// A root's line about its live children, when they changed since it was
/// last told, and its notes about the merges it hasn't heard of.
fn roots_notes(
    shared: &Shared,
    session: SessionId,
    live: &[(WorktreeId, String)],
    merged: &[(WorktreeId, String)],
) -> Gathered {
    let notes = &shared.sessions.child_notes;
    let mut told = lock(&notes.told);
    let first = !told.contains_key(&session);
    let entry = told.entry(session).or_default();
    let now: BTreeSet<WorktreeId> = live.iter().map(|(id, _)| *id).collect();
    let changed = if first {
        !now.is_empty()
    } else {
        entry.live != now
    };
    entry.live = now;
    let live_children = changed.then(|| live.iter().map(|(_, name)| name.clone()).collect());
    let mut notes_out = Vec::new();
    for (id, name) in merged {
        // A session's first turn sets the baseline: old merges aren't news.
        if entry.merged.insert(*id) && !first {
            let files = lock(&notes.files).get(id).cloned().unwrap_or_default();
            notes_out.push((name.clone(), files));
        }
    }
    Gathered {
        child: None,
        live_children,
        merged: notes_out,
    }
}

#[cfg(test)]
mod tests;
