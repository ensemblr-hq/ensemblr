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
/// then `repositoryDefaults`'; `None` when no layer sets it. Blank text at
/// any layer says nothing, so clearing yours falls back to the shared one.
#[must_use]
pub fn effective(layers: &Layers<'_>, key: PromptKey) -> Option<(String, Provenance)> {
    let said = |prompts: &Prompts| {
        key.of(prompts)
            .filter(|text| !text.trim().is_empty())
            .map(str::to_owned)
    };
    said(&layers.personal.prompts)
        .map(|text| (text, Provenance::Personal))
        .or_else(|| said(&layers.committed.prompts).map(|text| (text, Provenance::Committed)))
        .or_else(|| layers.user(|layer| said(&layer.action_preferences)))
}

/// Every key's [`effective`] text, as the `[prompts]` phase 10's action
/// prompts compose.
#[must_use]
pub fn resolved(layers: &Layers<'_>) -> Prompts {
    let text = |key| effective(layers, key).map(|(text, _)| text);
    Prompts {
        code_review: text(PromptKey::CodeReview),
        create_pr: text(PromptKey::CreatePr),
        fix_errors: text(PromptKey::FixErrors),
        resolve_conflicts: text(PromptKey::ResolveConflicts),
        branch_rename: text(PromptKey::BranchRename),
        general: text(PromptKey::General),
    }
}
