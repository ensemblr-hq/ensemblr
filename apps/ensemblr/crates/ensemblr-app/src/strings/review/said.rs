//! What a review action says once it is done, in a quiet toast; a refusal
//! says its failure code's words instead (`strings::review::failure`).

use ensemblr_core::review::prompts::PromptAction;

/// The branch was pushed.
pub(crate) const fn pushed(set_upstream: bool) -> &'static str {
    if set_upstream {
        "Pushed the branch and set its upstream."
    } else {
        "Pushed the branch."
    }
}

/// What the agent was asked.
pub(crate) const fn asked(action: &PromptAction) -> &'static str {
    match action {
        PromptAction::CommitAndPush => "Asked the agent to commit and push.",
        PromptAction::CreatePr { draft: true, .. } => {
            "Asked the agent to open a draft pull request."
        }
        PromptAction::CreatePr { .. } => "Asked the agent to open the pull request.",
        PromptAction::UpdatePr { .. } => "Asked the agent to update the pull request.",
        PromptAction::ResolveConflicts { .. } => "Asked the agent to resolve the conflicts.",
        PromptAction::FixErrors { .. } => "Asked the agent to fix the failing checks.",
        PromptAction::Review => "Started a review of the changes.",
    }
}

/// The Session was busy and the Workspace holds follow-ups back.
pub(crate) const REFUSED_WHILE_BUSY: &str =
    "The agent is busy, and this Workspace holds follow-ups until its turn ends.";

/// Add all to chat took ten of `of` threads.
pub(crate) fn capped(of: u32) -> String {
    format!("Attached the first 10 of {of} unresolved threads.")
}

/// Nothing was unresolved to attach.
pub(crate) const NOTHING_TO_ATTACH: &str = "There's nothing unresolved to attach.";

/// Nothing conflicts, so there was nothing to resolve.
pub(crate) const NOTHING_CONFLICTS: &str = "Nothing conflicts.";

/// A discard was done.
pub(crate) fn discarded(tracked: u32, untracked: u32) -> String {
    match (tracked, untracked) {
        (0, 0) => "There was nothing to discard.".to_owned(),
        (tracked, 0) => format!("Reverted {}.", files(tracked)),
        (0, untracked) => format!("Deleted {}.", files(untracked)),
        (tracked, untracked) => {
            format!(
                "Reverted {} and deleted {}.",
                files(tracked),
                files(untracked)
            )
        }
    }
}

/// `count` files.
pub(crate) fn files(count: u32) -> String {
    if count == 1 {
        "1 file".to_owned()
    } else {
        format!("{count} files")
    }
}

#[cfg(test)]
mod tests {
    use super::discarded;

    #[test]
    fn a_discard_names_what_it_did() {
        assert_eq!(discarded(1, 0), "Reverted 1 file.");
        assert_eq!(discarded(3, 2), "Reverted 3 files and deleted 2 files.");
        assert_eq!(discarded(0, 0), "There was nothing to discard.");
    }
}
