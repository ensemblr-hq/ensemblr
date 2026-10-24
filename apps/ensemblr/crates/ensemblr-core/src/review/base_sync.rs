//! What the close-out does to the local Base branch: only ever a
//! fast-forward (Builder B; Ensemblr 0.2 ADR 0086). This decides; the
//! daemon's git CLI acts.
#![expect(
    clippy::unimplemented,
    reason = "step 0: Builder B writes this; delete this with the stub"
)]

use super::CommitId;

/// Where the local Base branch is checked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckedOut {
    /// Nowhere.
    Nowhere,
    /// In the Project's own clone.
    RootClone,
    /// In another worktree.
    OtherWorktree,
    /// `git worktree list` failed.
    Unknown,
}

/// What is known once the remote's branch was fetched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BaseFacts {
    /// `update_base_after_merge` is on.
    pub enabled: bool,
    /// The branch has an upstream (or `origin/<branch>` exists).
    pub upstream: bool,
    /// The local branch's tip.
    pub local: Option<CommitId>,
    /// The remote's tip after the fetch; `None` when the fetch failed.
    pub fetched: Option<CommitId>,
    /// The local branch has commits the remote's hasn't.
    pub local_has_own: bool,
    /// Where it is checked out.
    pub checked_out: CheckedOut,
}

/// What to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseStep {
    /// Nothing: it is the remote's.
    UpToDate,
    /// Nothing: it has commits of its own.
    Diverged,
    /// `git update-ref refs/heads/<branch> <new> <old>`: checked out
    /// nowhere.
    UpdateRef {
        /// Its tip now.
        old: CommitId,
        /// The remote's.
        new: CommitId,
    },
    /// `git -C <root> merge --ff-only <new>`: checked out in the root clone.
    MergeFfOnlyInRoot {
        /// The remote's tip.
        new: CommitId,
    },
    /// Nothing: another worktree has it.
    CheckedOutElsewhere,
    /// Nothing: the facts couldn't be read.
    Unavailable,
    /// Nothing: the setting is off.
    Disabled,
    /// Nothing: there is no upstream.
    NoUpstream,
}

/// The step `facts` call for.
#[must_use]
pub fn plan(facts: &BaseFacts) -> BaseStep {
    unimplemented!("{facts:?}")
}
