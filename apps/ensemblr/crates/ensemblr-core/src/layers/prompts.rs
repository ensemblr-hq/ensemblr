//! `[prompts]`' layers (phase 15 Q8; the guide's chapter 12, `[prompts]`):
//! the user's own text for a Project outranks the committed text, for them
//! only, and clearing theirs falls back to it; then `config.json`'s
//! repository rules' and defaults' `actionPreferences`; then nothing.
//! Aliases are read into their canonical key as the file is parsed
//! (`settings::parse`), so a layer here only ever sees canonical keys.
//!
//! Phase 10's action prompts compose the text this returns; they don't
//! layer it again.

use serde::{Deserialize, Serialize};

use super::{Layers, Provenance};
use crate::settings::Prompts;

/// One of `[prompts]`' canonical keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptKey {
    /// `code_review`.
    CodeReview,
    /// `create_pr`.
    CreatePr,
    /// `fix_errors`.
    FixErrors,
    /// `resolve_conflicts`.
    ResolveConflicts,
    /// `branch_rename`.
    BranchRename,
    /// `general`.
    General,
}

impl PromptKey {
    /// Every key, in the Actions pane's order.
    pub const ALL: [Self; 6] = [
        Self::CodeReview,
        Self::CreatePr,
        Self::FixErrors,
        Self::ResolveConflicts,
        Self::BranchRename,
        Self::General,
    ];

    /// Its text in `prompts`, if it has any.
    #[must_use]
    pub fn of(self, prompts: &Prompts) -> Option<&str> {
        match self {
            Self::CodeReview => prompts.code_review.as_deref(),
            Self::CreatePr => prompts.create_pr.as_deref(),
            Self::FixErrors => prompts.fix_errors.as_deref(),
            Self::ResolveConflicts => prompts.resolve_conflicts.as_deref(),
            Self::BranchRename => prompts.branch_rename.as_deref(),
            Self::General => prompts.general.as_deref(),
        }
    }
}

/// The text `key` steers its action with, and the layer it came from:
/// personal, then committed, then a matching rule's `actionPreferences`,
/// then `repositoryDefaults`'; `None` when no layer sets it.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 15 step 0: Builder A writes the layering"
)]
pub fn effective(layers: &Layers<'_>, key: PromptKey) -> Option<(String, Provenance)> {
    let _ = (layers, key);
    unimplemented!("phase 15, Builder A")
}
