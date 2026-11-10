//! What each daemon notice code says (phase 7, Builder B): what went
//! differently from what was asked, without failing. One arm per code.

use ensemblr_client::{ForkedBecause, KeptBecause, Notice, RefreshSkip};

/// What `notice` says, in a toast.
pub(crate) fn of(notice: &Notice) -> String {
    match notice {
        Notice::BaseRefreshSkipped { reason } => format!(
            "The base branch wasn't refreshed first: {}.",
            refresh_skip(*reason)
        ),
        Notice::ForkedFromLocalBase => {
            "Started from your local base branch, which is ahead of its upstream.".to_owned()
        }
        Notice::NoBaseBranch => {
            "No base branch is known, so changes can't be compared yet.".to_owned()
        }
        Notice::BranchKept {
            reason: KeptBecause::Adopted,
        } => "The branch stays: the Workspace adopted it.".to_owned(),
        Notice::SetupSkipped => "Setup didn't run again: nothing it depends on changed.".to_owned(),
        Notice::ArchiveScriptFailed { status } => match status {
            Some(status) => format!("The archive script failed with status {status}."),
            None => "The archive script didn't finish.".to_owned(),
        },
        Notice::ArchivedChangesNotApplied => {
            "The branch moved since it was archived, so the archived changes weren't put back."
                .to_owned()
        }
        Notice::NameKept => "The Workspace kept its name.".to_owned(),
        Notice::ForkedFromHead { reason } => format!(
            "The new branch starts from this one and keeps the previous base: {}.",
            forked_because(*reason)
        ),
        Notice::Settings(notice) => super::settings::notice(notice),
    }
}

/// Why Continue kept the previous base.
const fn forked_because(reason: ForkedBecause) -> &'static str {
    match reason {
        ForkedBecause::BaseUnresolved => "the base branch couldn't be fetched",
        ForkedBecause::Diverged => "the branch holds commits the merged PR doesn't",
        ForkedBecause::ReplayConflicted => {
            "the commits made after the PR's head conflicted with the new base"
        }
    }
}

/// Why the base branch wasn't refreshed.
const fn refresh_skip(reason: RefreshSkip) -> &'static str {
    match reason {
        RefreshSkip::Offline => "you're offline",
        RefreshSkip::NoUpstream => "it has no upstream",
        RefreshSkip::Diverged => "it has diverged from its upstream",
        RefreshSkip::Dirty => "its checkout has changes",
        RefreshSkip::CheckedOut => "it's checked out elsewhere",
        RefreshSkip::FetchFailed => "fetching failed",
    }
}
