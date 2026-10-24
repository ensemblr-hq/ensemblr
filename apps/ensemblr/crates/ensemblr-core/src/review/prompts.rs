//! The prompts the review actions send an agent: commit and push, create or
//! update the pull request, resolve conflicts, fix failing checks, and the
//! Review brief (Builder B). Each is worded fresh (ADR 0103), steered by
//! the repository's `[prompts]` text, and, when `coAuthorEnsemblr` is on,
//! asks for [`CO_AUTHOR_TRAILER`] on every commit. Phase 12's
//! `ensemblr_start_review` sends the same Review brief: the prompt is a
//! contract between processes (Ensemblr 0.2 ADR 0061).
#![expect(
    clippy::unimplemented,
    reason = "step 0: Builder B writes this; delete this with the stub"
)]

use serde::{Deserialize, Serialize};

use super::pr::{Check, PrRef};
use crate::settings::Prompts;
use crate::{BaseBranch, BranchName, RepoPath};

/// The trailer that credits Ensemblr as a commit's co-author.
pub const CO_AUTHOR_TRAILER: &str = "Co-authored-by: Ensemblr <howdy@ensemblr.dev>";

/// What to ask an agent to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PromptAction {
    /// Stage everything, commit as the repository does, push, and set the
    /// upstream if there is none.
    CommitAndPush,
    /// Commit what is outstanding, push, and `gh pr create` onto the base.
    CreatePr {
        /// A draft.
        draft: bool,
        /// The title the user wrote; empty: the agent writes one.
        title: String,
        /// The description the user wrote; empty: the agent writes one.
        body: String,
    },
    /// Push new work, then `gh pr edit` the title and description.
    UpdatePr {
        /// The title in the editor.
        title: String,
        /// The description in the editor.
        body: String,
        /// The user changed the title: it is authoritative.
        title_touched: bool,
        /// The user changed the description: it is authoritative.
        body_touched: bool,
        /// The branch was rebased: push with `--force-with-lease`.
        force_with_lease: bool,
    },
    /// Rebase onto the remote base, resolve each conflict keeping both
    /// intents, explain each, and push with `--force-with-lease`.
    ResolveConflicts {
        /// The files that conflict.
        files: Vec<RepoPath>,
    },
    /// Fix what made these checks fail.
    FixErrors {
        /// The failing checks, with their links.
        failing: Vec<Check>,
    },
    /// Review the Workspace's changes, deferring to the repository's own
    /// review skill.
    Review,
}

/// What a prompt is written for.
#[derive(Debug, Clone, Copy)]
pub struct BriefContext<'a> {
    /// The repository's `[prompts]`.
    pub prompts: &'a Prompts,
    /// `coAuthorEnsemblr` is on.
    pub co_author: bool,
    /// The Workspace's Owned branch.
    pub branch: &'a BranchName,
    /// Its Base branch.
    pub base: Option<&'a BaseBranch>,
    /// The remote it pushes to.
    pub remote: &'a str,
    /// Its pull request, if it has one.
    pub pr: Option<&'a PrRef>,
}

/// The prompt for `action`.
#[must_use]
pub fn compose(action: &PromptAction, context: &BriefContext<'_>) -> String {
    unimplemented!("{action:?} {context:?}")
}
