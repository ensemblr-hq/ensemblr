//! What went differently from what was asked, without failing: codes, like
//! [`crate::Failure`] (ADR 0115).

use serde::{Deserialize, Serialize};

use crate::settings::SettingsNotice;

/// Why the Base branch wasn't refreshed before a Workspace was created.
/// Creating went on from the local Base branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefreshSkip {
    /// The remote couldn't be reached.
    Offline,
    /// The Base branch has no upstream.
    NoUpstream,
    /// The local Base branch and its upstream have diverged.
    Diverged,
    /// The Project's checkout has uncommitted changes.
    Dirty,
    /// Another worktree has the Base branch checked out.
    CheckedOut,
    /// The fetch failed otherwise.
    FetchFailed,
}

/// Why a branch was kept when the settings said to delete it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeptBecause {
    /// The Workspace adopted it, and never deletes a branch it didn't cut.
    Adopted,
}

/// Why a continued Workspace's successor forked from its `HEAD`, keeping
/// the previous base, instead of from the freshly fetched Base branch
/// (ADR 0156).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForkedBecause {
    /// The Base branch couldn't be known or fetched.
    BaseUnresolved,
    /// The branch holds commits the merged pull request hasn't, besides
    /// the ones after its head.
    Diverged,
    /// Replaying the commits made after the pull request's head conflicted.
    ReplayConflicted,
}

/// Something that went differently.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Notice {
    /// The Base branch wasn't refreshed.
    #[error("the base branch wasn't refreshed ({reason:?})")]
    BaseRefreshSkipped {
        /// Why.
        reason: RefreshSkip,
    },
    /// The local Base branch was ahead of its upstream, so the Workspace
    /// forked from it.
    #[error("forked from the local base branch, which is ahead of its upstream")]
    ForkedFromLocalBase,
    /// No Base branch is known; `ENSEMBLR_DEFAULT_BRANCH` is unset.
    #[error("no base branch is known")]
    NoBaseBranch,
    /// The branch was kept.
    #[error("the branch was kept ({reason:?})")]
    BranchKept {
        /// Why.
        reason: KeptBecause,
    },
    /// The setup script didn't run: its fingerprint is unchanged.
    #[error("setup skipped: nothing it depends on changed")]
    SetupSkipped,
    /// The archive script failed; archiving went on.
    #[error("the archive script failed with status {status:?}")]
    ArchiveScriptFailed {
        /// Its exit status, if it exited.
        status: Option<i32>,
    },
    /// The branch moved since it was archived, so the archived changes
    /// weren't applied; they stay under the archive ref.
    #[error("the branch moved since it was archived; the archived changes weren't applied")]
    ArchivedChangesNotApplied,
    /// The Workspace couldn't be named that way, so it kept its name.
    #[error("the Workspace kept its name")]
    NameKept,
    /// A continued Workspace's successor forked from its `HEAD`, keeping
    /// the previous base.
    #[error("forked from HEAD, keeping the previous base ({reason:?})")]
    ForkedFromHead {
        /// Why.
        reason: ForkedBecause,
    },
    /// Phase 15's.
    #[serde(untagged)]
    #[error(transparent)]
    Settings(SettingsNotice),
}
