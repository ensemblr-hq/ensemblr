//! A diff as patch text: what an agent reads through phase 12's
//! `ensemblr_get_workspace_diff`, and what "Attach diff to chat" stores
//! (Builder A). Every read is capped at [`AGENT_BUDGET`] characters: a
//! whole-workspace read cuts on whole-file boundaries only and names the
//! files it left out, a one-file read cuts at a hunk boundary (Ensemblr 0.2
//! `agent-control.md` §Reviewing the diff).
#![expect(
    clippy::unimplemented,
    reason = "step 0: Builder A writes these; delete this with the last stub"
)]

use super::ChangeStatus;
use super::hunks::HunkSpan;
use crate::RepoPath;

/// The most characters one read gives an agent.
pub const AGENT_BUDGET: usize = 32_000;

/// One file's patch text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePatch {
    /// `diff --git` headers, then its hunks.
    pub text: String,
    /// Whether hunks were left off to fit the budget.
    pub cut: bool,
}

/// `path`'s patch from its `old` and `new` texts and their `hunks`, with
/// [`super::rows::CONTEXT`] lines of context, cut at a hunk boundary to fit
/// in `budget` characters.
#[must_use]
pub fn file_patch(
    path: &RepoPath,
    status: &ChangeStatus,
    hunks: &[HunkSpan],
    (old, new): (&str, &str),
    budget: usize,
) -> FilePatch {
    unimplemented!("{path} {status:?} {hunks:?} {old} {new} {budget}")
}
