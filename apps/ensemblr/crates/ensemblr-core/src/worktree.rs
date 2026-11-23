//! Child worktrees: a Workspace is the root worktree, and may hold more
//! worktrees cut from its HEAD, each on its own branch, that merge back into
//! it (ADR 0205, 0206). This module holds what the log records about them
//! ([`WorktreeEvent`], [`fold`]), how they are named, and what has to hold
//! before one merges back ([`precheck`]). Running git is the daemon's.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::branch::{BranchName, InvalidBranchName};
use crate::bundle::GitOid;
use crate::id::{SessionId, WorktreeId};
use crate::name::NameProblem;
use crate::naming;
use crate::workspace::check_name;

/// The slug a name with nothing usable in it gets, as in `ws--worktree`.
const FALLBACK_SLUG: &str = "worktree";

/// A Child worktree's display name: the rule of a
/// [`crate::WorkspaceName`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct WorktreeName(String);

impl WorktreeName {
    /// `name`, if it follows the rule of a Workspace's name.
    ///
    /// # Errors
    ///
    /// The [`NameProblem`] it breaks.
    pub fn new(name: impl Into<String>) -> Result<Self, NameProblem> {
        let name = name.into();
        check_name(&name)?;
        Ok(Self(name))
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for WorktreeName {
    type Error = NameProblem;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name)
    }
}

impl From<WorktreeName> for String {
    fn from(name: WorktreeName) -> Self {
        name.0
    }
}

impl fmt::Display for WorktreeName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where a Child worktree stands. A Merged or Discarded one has no folder
/// and no branch any more; its record stays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorktreeState {
    /// It has a folder and a branch.
    Live,
    /// It was merged back into the root worktree's branch.
    Merged {
        /// The merge commit, or the child's own HEAD when it fast-forwarded.
        commit: GitOid,
    },
    /// It was thrown away; its work stays under a snapshot ref.
    Discarded,
}

/// A Child worktree as every Machine knows it. Its folder is this Machine's
/// own and never in the log (ADR 0113).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChildWorktree {
    /// Its id.
    pub id: WorktreeId,
    /// Its display name.
    pub name: WorktreeName,
    /// The folder name and branch suffix, unique among its Workspace's
    /// children ([`child_slug`]).
    pub slug: String,
    /// Its branch, `<root branch>--<slug>` ([`child_branch`]).
    pub branch: BranchName,
    /// The root's HEAD commit it was cut from.
    pub fork: GitOid,
    /// The Session that cut it; `None` when the user did.
    pub cut_by: Option<SessionId>,
    /// Where it stands.
    pub state: WorktreeState,
}

/// Something that happened to a Child worktree, recorded in its Workspace's
/// events as [`crate::events::WorkspaceEvent::Worktree`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
// Not `type`, which the `WorkspaceEvent` around it is tagged with, nor
// `worktree`, which its variants have as a field.
#[serde(tag = "change", rename_all = "snake_case")]
pub enum WorktreeEvent {
    /// A Child worktree was cut.
    Cut {
        /// Its id.
        worktree: WorktreeId,
        /// Its display name.
        name: WorktreeName,
        /// Its folder name and branch suffix.
        slug: String,
        /// Its branch.
        branch: BranchName,
        /// The root's HEAD it was cut from.
        fork: GitOid,
        /// The Session that cut it; `None` when the user did.
        #[serde(default)]
        cut_by: Option<SessionId>,
    },
    /// It was merged back into the root worktree's branch.
    Merged {
        /// Which one.
        worktree: WorktreeId,
        /// The commit the root's branch points at now.
        commit: GitOid,
    },
    /// It was discarded.
    Discarded {
        /// Which one.
        worktree: WorktreeId,
    },
}

/// `children` after `event`. A second `Cut` of the same id keeps the first,
/// and `Merged` or `Discarded` of an id nothing cut, or of a child that
/// already ended, changes nothing: the first ending wins. Ended children
/// stay in the map with their state.
#[must_use]
pub fn fold(
    mut children: BTreeMap<WorktreeId, ChildWorktree>,
    event: &WorktreeEvent,
) -> BTreeMap<WorktreeId, ChildWorktree> {
    match event {
        WorktreeEvent::Cut {
            worktree,
            name,
            slug,
            branch,
            fork,
            cut_by,
        } => {
            children.entry(*worktree).or_insert_with(|| ChildWorktree {
                id: *worktree,
                name: name.clone(),
                slug: slug.clone(),
                branch: branch.clone(),
                fork: fork.clone(),
                cut_by: *cut_by,
                state: WorktreeState::Live,
            });
        }
        WorktreeEvent::Merged { worktree, commit } => end(
            &mut children,
            *worktree,
            WorktreeState::Merged {
                commit: commit.clone(),
            },
        ),
        WorktreeEvent::Discarded { worktree } => {
            end(&mut children, *worktree, WorktreeState::Discarded);
        }
    }
    children
}

/// Moves a live child to the state that ended it.
fn end(children: &mut BTreeMap<WorktreeId, ChildWorktree>, id: WorktreeId, state: WorktreeState) {
    if let Some(child) = children.get_mut(&id)
        && child.state == WorktreeState::Live
    {
        child.state = state;
    }
}

/// The slug of `name` for a folder and a branch suffix: `naming::slug`'s,
/// made unique against `taken` with `-2`, `-3` and so on. A name with no
/// letter or digit in it is `worktree`.
#[must_use]
pub fn child_slug(name: &WorktreeName, taken: &[&str]) -> String {
    let base = naming::slug(name.as_str()).unwrap_or_else(|| FALLBACK_SLUG.to_owned());
    std::iter::once(base.clone())
        .chain((2..=u32::MAX).map(|n| format!("{base}-{n}")))
        .find(|candidate| !taken.contains(&candidate.as_str()))
        .unwrap_or(base)
}

/// A Child worktree's branch: `<root>--<slug>`.
///
/// # Errors
///
/// [`InvalidBranchName`] when git wouldn't take the result.
pub fn child_branch(root: &BranchName, slug: &str) -> Result<BranchName, InvalidBranchName> {
    BranchName::new(format!("{}--{slug}", root.as_str()))
}

/// The oldest git with `git merge-tree --write-tree`, which merge back
/// needs: a merge that writes no file and refuses on conflicts.
pub const MIN_GIT_MERGE_TREE: (u32, u32) = (2, 38);

/// Whether the git that printed `version` (`2.47.1`, `git version
/// 2.39.3 (Apple Git-146)`) is at least [`MIN_GIT_MERGE_TREE`]. A version
/// that can't be read doesn't support it.
#[must_use]
pub fn supports_merge_tree(version: &str) -> bool {
    let number = version
        .trim()
        .trim_start_matches("git version")
        .split_whitespace()
        .next()
        .unwrap_or_default();
    let mut parts = number.split('.').map(|part| part.parse::<u32>().ok());
    match (parts.next().flatten(), parts.next().flatten()) {
        (Some(major), Some(minor)) => (major, minor) >= MIN_GIT_MERGE_TREE,
        _ => false,
    }
}

/// What the daemon reads before it merges a child back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeFacts {
    /// The child's Sessions that are working or waiting on an answer.
    pub busy: Vec<SessionId>,
    /// The child's folder's uncommitted paths.
    pub child_dirty: Vec<String>,
    /// Whether git is new enough ([`supports_merge_tree`]).
    pub merge_tree_supported: bool,
    /// Whether the root worktree's HEAD is detached, so there is no branch
    /// for the merge to move.
    pub root_detached: bool,
    /// How many commits the child's branch holds that the root's doesn't.
    pub child_ahead: u32,
}

/// Why a merge back was refused. Nothing changed when one comes back. The
/// wire carries it as a code and its data, never as English (ADR 0115).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum MergeRefusal {
    /// git is older than [`MIN_GIT_MERGE_TREE`].
    GitTooOld,
    /// The root worktree's HEAD is detached: no branch to merge into.
    RootDetached,
    /// A Session of the child is still working.
    ChildBusy {
        /// Those Sessions.
        sessions: Vec<SessionId>,
    },
    /// The child's folder has uncommitted changes.
    ChildDirty {
        /// Their paths.
        files: Vec<String>,
    },
    /// The child holds nothing the root's branch doesn't.
    NothingToMerge,
    /// The merge conflicts.
    Conflicts {
        /// The conflicted paths.
        files: Vec<String>,
    },
    /// The root worktree has uncommitted changes the merge would touch.
    RootDirty {
        /// Their paths.
        files: Vec<String>,
    },
    /// The child was merged or discarded already.
    NotLive,
}

/// Whether `facts` allow a merge back to go on, in the order the user would
/// fix them: [`MergeRefusal::GitTooOld`], `RootDetached`, `ChildBusy`, `ChildDirty`, then
/// `NothingToMerge`. The conflict and root checks need git and come after.
///
/// # Errors
///
/// The first [`MergeRefusal`] that applies.
pub fn precheck(facts: &MergeFacts) -> Result<(), MergeRefusal> {
    if !facts.merge_tree_supported {
        return Err(MergeRefusal::GitTooOld);
    }
    if facts.root_detached {
        return Err(MergeRefusal::RootDetached);
    }
    if !facts.busy.is_empty() {
        return Err(MergeRefusal::ChildBusy {
            sessions: facts.busy.clone(),
        });
    }
    if !facts.child_dirty.is_empty() {
        return Err(MergeRefusal::ChildDirty {
            files: facts.child_dirty.clone(),
        });
    }
    if facts.child_ahead == 0 {
        return Err(MergeRefusal::NothingToMerge);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
