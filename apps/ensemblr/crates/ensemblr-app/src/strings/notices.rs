//! What each daemon notice code says (phase 7, Builder B): what went
//! differently from what was asked, without failing. One arm per code.

use ensemblr_client::{ForkedBecause, KeptBecause, Notice, RefreshSkip};

use crate::strings::{tr, tr_with};

/// What `notice` says, in a toast.
pub(crate) fn of(notice: &Notice) -> String {
    match notice {
        Notice::BaseRefreshSkipped { reason } => tr_with(
            "notices-base-refresh-skipped",
            &[("reason", refresh_skip(*reason).into())],
        ),
        Notice::ForkedFromLocalBase => tr("notices-forked-from-local-base").to_owned(),
        Notice::NoBaseBranch => tr("notices-no-base-branch").to_owned(),
        Notice::BranchKept {
            reason: KeptBecause::Adopted,
        } => tr("notices-branch-kept-adopted").to_owned(),
        Notice::SetupSkipped => tr("notices-setup-skipped").to_owned(),
        Notice::ArchiveScriptFailed { status } => match status {
            Some(status) => tr_with(
                "notices-archive-script-failed",
                &[("status", (*status).into())],
            ),
            None => tr("notices-archive-script-unfinished").to_owned(),
        },
        Notice::ArchivedChangesNotApplied => tr("notices-archived-changes-not-applied").to_owned(),
        Notice::NameKept => tr("notices-name-kept").to_owned(),
        Notice::ForkedFromHead { reason } => tr_with(
            "notices-forked-from-head",
            &[("reason", forked_because(*reason).into())],
        ),
        Notice::Settings(notice) => super::settings::notice(notice),
    }
}

/// Why Continue kept the previous base.
fn forked_because(reason: ForkedBecause) -> &'static str {
    match reason {
        ForkedBecause::BaseUnresolved => tr("notices-forked-because-base-unresolved"),
        ForkedBecause::Diverged => tr("notices-forked-because-diverged"),
        ForkedBecause::ReplayConflicted => tr("notices-forked-because-replay-conflicted"),
    }
}

/// Why the base branch wasn't refreshed.
fn refresh_skip(reason: RefreshSkip) -> &'static str {
    match reason {
        RefreshSkip::Offline => tr("notices-refresh-skip-offline"),
        RefreshSkip::NoUpstream => tr("notices-refresh-skip-no-upstream"),
        RefreshSkip::Diverged => tr("notices-refresh-skip-diverged"),
        RefreshSkip::Dirty => tr("notices-refresh-skip-dirty"),
        RefreshSkip::CheckedOut => tr("notices-refresh-skip-checked-out"),
        RefreshSkip::FetchFailed => tr("notices-refresh-skip-fetch-failed"),
    }
}
