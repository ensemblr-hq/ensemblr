//! What a review action says once it is done, in a quiet toast; a refusal
//! says its failure code's words instead (`strings::review::failure`).

use ensemblr_core::forge::Forge;
use ensemblr_core::review::prompts::PromptAction;
use ensemblr_lang::Msg;

use crate::strings::forge::forge_arg;
use crate::strings::{msg, tr, tr_with};

/// The branch was pushed.
pub(crate) fn pushed(set_upstream: bool) -> &'static str {
    if set_upstream {
        tr("review-said-pushed-with-upstream")
    } else {
        tr("review-said-pushed")
    }
}

/// What the agent was asked, in the words of `forge`.
pub(crate) fn asked(action: &PromptAction, forge: Option<Forge>) -> String {
    let on = &[forge_arg(forge)];
    match action {
        PromptAction::CommitAndPush => tr("review-said-asked-commit-and-push").to_owned(),
        PromptAction::CreatePr { draft: true, .. } => {
            tr_with("review-said-asked-create-draft-pr", on)
        }
        PromptAction::CreatePr { .. } => tr_with("review-said-asked-create-pr", on),
        PromptAction::UpdatePr { .. } => tr_with("review-said-asked-update-pr", on),
        PromptAction::ResolveConflicts { .. } => {
            tr("review-said-asked-resolve-conflicts").to_owned()
        }
        PromptAction::FixErrors { .. } => tr("review-said-asked-fix-errors").to_owned(),
        PromptAction::Review => tr("review-said-asked-review").to_owned(),
    }
}

/// The Session was busy and the Workspace holds follow-ups back.
pub(crate) const REFUSED_WHILE_BUSY: Msg = msg("review-said-refused-while-busy");

/// Add all to chat took ten of `of` threads.
pub(crate) fn capped(of: u32) -> String {
    tr_with("review-said-capped", &[("of", of.into())])
}

/// Nothing was unresolved to attach.
pub(crate) const NOTHING_TO_ATTACH: Msg = msg("review-said-nothing-to-attach");

/// Nothing conflicts, so there was nothing to resolve.
pub(crate) const NOTHING_CONFLICTS: Msg = msg("review-said-nothing-conflicts");

/// A discard was done.
pub(crate) fn discarded(tracked: u32, untracked: u32) -> String {
    match (tracked, untracked) {
        (0, 0) => tr("review-said-discarded-nothing").to_owned(),
        (tracked, 0) => tr_with(
            "review-said-discarded-reverted",
            &[("count", tracked.into())],
        ),
        (0, untracked) => tr_with(
            "review-said-discarded-deleted",
            &[("count", untracked.into())],
        ),
        (tracked, untracked) => tr_with(
            "review-said-discarded-both",
            &[("tracked", tracked.into()), ("untracked", untracked.into())],
        ),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::forge::Forge;
    use ensemblr_core::review::prompts::PromptAction;

    use super::{asked, discarded};

    #[test]
    fn the_toast_says_merge_request_on_gitlab() {
        let action = PromptAction::UpdatePr {
            title: String::new(),
            body: String::new(),
            title_touched: false,
            body_touched: false,
            force_with_lease: false,
        };
        assert_eq!(
            asked(&action, Some(Forge::Gitlab)),
            "Asked the agent to update the merge request."
        );
        assert_eq!(
            asked(&action, Some(Forge::Github)),
            "Asked the agent to update the pull request."
        );
    }

    #[test]
    fn a_discard_names_what_it_did() {
        assert_eq!(discarded(1, 0), "Reverted 1 file.");
        assert_eq!(discarded(3, 2), "Reverted 3 files and deleted 2 files.");
        assert_eq!(discarded(0, 0), "There was nothing to discard.");
    }
}
