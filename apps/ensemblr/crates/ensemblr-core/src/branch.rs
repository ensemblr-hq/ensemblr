//! Branches: the one a Workspace owns, the one it merges into, and the
//! rules of Ensemblr 0.2 ADR 0043 that govern them.
//!
//! - R1: the Base branch is the merge target only; the fork point is never
//!   stored.
//! - R2: a branch another worktree holds is refused before git runs, and
//!   the holder is named ([`holder`]).
//! - R3: a Workspace never deletes or renames a branch it didn't cut
//!   ([`may_delete_branch`], [`rename_branch`]).
//! - R4: base resolution skips the adopted branch, comparing bare names
//!   ([`resolve_base`]).
//! - R5: the default branch always cuts, any other branch or pull request
//!   adopts, an issue cuts ([`plan_for`]).
//! - R6: name allocation asks git only when cutting
//!   ([`crate::naming::allocate`]).

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::id::WorkspaceId;
use crate::workspace::{Ownership, Source, Workspace};

/// A name git takes as a branch, by the rules of
/// `git check-ref-format --branch`. Git has the last word when it runs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct BranchName(String);

/// A string git wouldn't take as a branch name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a valid branch name")]
pub struct InvalidBranchName;

impl BranchName {
    /// `name`, if git would take it as a branch.
    ///
    /// # Errors
    ///
    /// [`InvalidBranchName`] when it wouldn't.
    pub fn new(name: impl Into<String>) -> Result<Self, InvalidBranchName> {
        let name = name.into();
        if is_branch_name(&name) {
            Ok(Self(name))
        } else {
            Err(InvalidBranchName)
        }
    }

    /// The name, as git spells it under `refs/heads/`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether git takes `name` as a branch name.
fn is_branch_name(name: &str) -> bool {
    let forbidden = |c: char| c.is_ascii_control() || " ~^:?*[\\".contains(c);
    !name.is_empty()
        && name != "@"
        && !name.starts_with(['-', '/'])
        && !name.ends_with(['/', '.'])
        && !name.contains("..")
        && !name.contains("//")
        && !name.contains("@{")
        && !name.chars().any(forbidden)
        && name
            .split('/')
            .all(|part| !part.starts_with('.') && !part.as_bytes().ends_with(b".lock"))
}

impl TryFrom<String> for BranchName {
    type Error = InvalidBranchName;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name)
    }
}

impl From<BranchName> for String {
    fn from(name: BranchName) -> Self {
        name.0
    }
}

impl fmt::Display for BranchName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The branch a Workspace merges into, as it was given: `main`, or
/// `origin/main`. It means the merge target and nothing else (R1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct BaseBranch(String);

impl BaseBranch {
    /// `name`, if git would take it as a branch.
    ///
    /// # Errors
    ///
    /// [`InvalidBranchName`] when it wouldn't.
    pub fn new(name: impl Into<String>) -> Result<Self, InvalidBranchName> {
        let name = name.into();
        if is_branch_name(&name) {
            Ok(Self(name))
        } else {
            Err(InvalidBranchName)
        }
    }

    /// The name as it was given.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name without `<remote>/`: `develop` for `origin/develop`.
    #[must_use]
    pub fn bare(&self, remote: &str) -> &str {
        bare(&self.0, remote)
    }
}

impl TryFrom<String> for BaseBranch {
    type Error = InvalidBranchName;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name)
    }
}

impl From<BaseBranch> for String {
    fn from(name: BaseBranch) -> Self {
        name.0
    }
}

impl fmt::Display for BaseBranch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// `name` without `<remote>/`, so `develop` and `origin/develop` compare
/// as the same branch (R4).
#[must_use]
pub fn bare<'a>(name: &'a str, remote: &str) -> &'a str {
    name.strip_prefix(remote)
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(name)
}

/// Whether a new Workspace adopts a branch or cuts one (R5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchPlan {
    /// Check out this existing branch.
    Adopt {
        /// The branch.
        branch: BranchName,
    },
    /// Cut a new branch. Its name is allocated later
    /// ([`crate::naming::allocate`]).
    Cut {
        /// The branch to fork from, when the source names one (a
        /// duplicated branch). `None` forks from the Project's
        /// `branch_from` or its default branch.
        fork_from: Option<String>,
    },
}

/// What creating a Workspace from `source` does, given the Project's
/// default branch (R5).
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn plan_for(source: &Source, default_branch: Option<&str>) -> BranchPlan {
    let _ = (source, default_branch);
    unimplemented!()
}

/// What git knows about the branch a plan adopts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BranchFacts {
    /// Whether `refs/heads/<branch>` exists.
    pub local: bool,
    /// `<remote>/<branch>`, when that remote-tracking ref exists.
    pub remote_ref: Option<String>,
}

/// How `git worktree add` places the Owned branch (ADR 0043 §3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placement {
    /// Create the branch at `fork_ref`, with `--no-track`.
    Create {
        /// The commit-ish it starts at.
        fork_ref: String,
    },
    /// Check out the existing local branch.
    Checkout,
    /// Create the local branch from `remote_ref`, tracking it.
    Track {
        /// The remote-tracking ref.
        remote_ref: String,
    },
}

/// How to place a plan's branch: a cut creates it at `fork_ref`, an adopted
/// branch is checked out if it exists locally, tracked if only the remote
/// has it, and refused otherwise.
///
/// # Errors
///
/// [`Refusal::BranchNotFound`] when an adopted branch exists nowhere.
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn placement(
    plan: &BranchPlan,
    facts: &BranchFacts,
    fork_ref: &str,
) -> Result<Placement, Refusal> {
    let _ = (plan, facts, fork_ref);
    unimplemented!()
}

/// One entry of `git worktree list --porcelain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeEntry {
    /// The worktree's path, canonicalised by the caller.
    pub path: PathBuf,
    /// The branch it has checked out, without `refs/heads/`, if any.
    pub branch: Option<String>,
}

/// Who holds a branch that another worktree has checked out (R2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Holder {
    /// One of Ensemblr's Workspaces.
    Workspace {
        /// Which.
        workspace: WorkspaceId,
    },
    /// The Project's own checkout.
    ProjectRoot,
    /// A worktree Ensemblr didn't create.
    Elsewhere {
        /// Where it is.
        path: PathBuf,
    },
}

/// Who holds `branch`, if any worktree has it checked out. `ours` says
/// which Workspace a worktree path belongs to; `root` is the Project's
/// checkout. Every path is canonicalised by the caller (R2).
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn holder(
    branch: &BranchName,
    worktrees: &[WorktreeEntry],
    ours: &dyn Fn(&Path) -> Option<WorkspaceId>,
    root: &Path,
) -> Option<Holder> {
    let _ = (branch, worktrees, ours, root);
    unimplemented!()
}

/// The first of `candidates` that is a branch name and isn't the adopted
/// branch, compared bare, so `origin/develop` is skipped when `develop` was
/// adopted (R4).
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn resolve_base<'a>(
    candidates: impl IntoIterator<Item = &'a str>,
    adopted: Option<&BranchName>,
    remote: &str,
) -> Option<BaseBranch> {
    let _ = (candidates.into_iter(), adopted, remote);
    unimplemented!()
}

/// Whether a Workspace may delete its Owned branch: only one it cut (R3).
#[must_use]
pub const fn may_delete_branch(ownership: Ownership) -> bool {
    matches!(ownership, Ownership::Cut)
}

/// A new name asked for a Workspace's branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchRename {
    /// The user named this branch.
    Explicit(BranchName),
    /// Derived from a new Workspace name or a prompt.
    Derived(BranchName),
}

/// What renaming `workspace`'s branch does (ADR 0043 §6): a cut branch is
/// renamed to the new name (`Some`); for an adopted branch a derived name
/// is dropped (`None`) and an explicit one refused.
///
/// # Errors
///
/// [`Refusal::BranchPinned`] for an explicit rename of an adopted branch.
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn rename_branch(
    workspace: &Workspace,
    rename: BranchRename,
) -> Result<Option<BranchName>, Refusal> {
    let _ = (workspace, rename);
    unimplemented!()
}

/// Why a branch rule refused. The daemon sends each as its own code
/// (ADR 0115); the text is the English fallback for logs.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// Another worktree has the branch checked out (R2).
    #[error("{branch} is checked out in another worktree")]
    BranchCheckedOut {
        /// The branch.
        branch: BranchName,
        /// Who has it.
        holder: Holder,
    },
    /// The branch exists neither locally nor on the remote.
    #[error("there is no branch {branch}")]
    BranchNotFound {
        /// The branch.
        branch: BranchName,
    },
    /// The Workspace adopted the branch, so it can't rename it (R3).
    #[error("{branch} was adopted, so it can't be renamed")]
    BranchPinned {
        /// The branch.
        branch: BranchName,
    },
}
