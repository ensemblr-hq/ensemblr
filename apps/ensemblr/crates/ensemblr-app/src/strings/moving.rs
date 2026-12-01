//! Words for moving a Workspace to another Environment (phase 19, part C4):
//! the dialog, the progress on a row or card, History's moved-away row, the
//! banner of a Move that waits, and what each refusal says.

use ensemblr_client::{MoveBusy, MoveFailure, Readiness};
use ensemblr_core::HarnessId;

use super::setup::{bytes, harness_name};
use crate::strings::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// The menu's and palette's label.
pub(crate) const MOVE_TO: Msg = msg("moving-move-to");

/// The dialog's title.
pub(crate) fn title(workspace: &str) -> String {
    tr_with("moving-title", &[("workspace", workspace.into())])
}
/// What a Move does, under the title.
pub(crate) const BODY: Msg = msg("moving-body");
/// Above the list of Environments.
pub(crate) const MOVE_TARGET: Msg = msg("moving-move-target");
/// A greyed row's second line.
pub(crate) const UNREACHABLE: Msg = msg("moving-unreachable");
/// While the check runs.
pub(crate) fn checking(machine: &str) -> String {
    tr_with("moving-checking", &[("machine", machine.into())])
}
/// The check itself failed.
pub(crate) const CHECK_FAILED: Msg = msg("moving-check-failed");
/// What stays behind.
pub(crate) const STAYS: Msg = msg("moving-stays");
/// The Cancel button.
pub(crate) const CANCEL: Msg = msg("moving-cancel");
/// The confirm button.
pub(crate) fn confirm(machine: &str) -> String {
    tr_with("moving-confirm", &[("machine", machine.into())])
}
/// The confirm button before a target is checked.
pub(crate) const CONFIRM_PLAIN: Msg = msg("moving-confirm-plain");

/// Over a list of what is running.
pub(crate) const BUSY_TITLE: Msg = msg("moving-busy-title");

/// One thing that refuses the Move, in a line. `session` is the Session's
/// name, when the app knows it.
pub(crate) fn busy(item: &MoveBusy, session: Option<&str>) -> String {
    let session = session.unwrap_or_else(|| tr("moving-busy-a-session"));
    match item {
        MoveBusy::Turn { .. } => tr_with("moving-busy-turn", &[("session", session.into())]),
        MoveBusy::Queued { count, .. } => tr_with(
            "moving-busy-queued",
            &[("count", (*count).into()), ("session", session.into())],
        ),
        MoveBusy::RunScript { name } => tr_with("moving-busy-run-script", &[("name", name.into())]),
        MoveBusy::Setup => tr("moving-busy-setup").to_owned(),
        MoveBusy::Job { label } => tr_with("moving-busy-job", &[("label", label.into())]),
    }
}

/// A Harness a Session uses that `machine` can't run yet.
pub(crate) fn harness_problem(
    harness: HarnessId,
    readiness: Option<&Readiness>,
    machine: &str,
) -> Option<String> {
    let name = harness_name(harness);
    let args = [("name", name.into()), ("machine", machine.into())];
    match readiness {
        Some(Readiness::Ready { .. } | Readiness::Unprobed) => None,
        Some(Readiness::NotSignedIn) => {
            Some(tr_with("moving-harness-problem-not-signed-in", &args))
        }
        Some(Readiness::NotInstalled) | None => {
            Some(tr_with("moving-harness-problem-not-installed", &args))
        }
        Some(Readiness::NoModels) => Some(tr_with("moving-harness-problem-no-models", &args)),
        Some(_) => Some(tr_with("moving-harness-problem-unsupported", &args)),
    }
}

/// How much moves.
pub(crate) fn size(estimate: u64) -> String {
    tr_with("moving-size", &[("size", bytes(estimate).into())])
}
/// The Move is over what one carries, and what is largest.
pub(crate) fn too_large(size: u64, limit: u64, largest: &[(String, u64)]) -> String {
    let parts = largest
        .iter()
        .take(3)
        .map(|(name, size)| {
            tr_with(
                "moving-too-large-part",
                &[("name", name.into()), ("size", bytes(*size).into())],
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    if parts.is_empty() {
        tr_with(
            "moving-too-large",
            &[("size", bytes(size).into()), ("limit", bytes(limit).into())],
        )
    } else {
        tr_with(
            "moving-too-large-parts",
            &[
                ("size", bytes(size).into()),
                ("limit", bytes(limit).into()),
                ("parts", parts.into()),
            ],
        )
    }
}
pub(crate) fn no_remote(machine: &str) -> String {
    tr_with("moving-no-remote", &[("machine", machine.into())])
}

/// A Move's step, on a row or card, after "Moving to {machine}".
pub(crate) const CHECKING_STEP: Msg = msg("moving-checking-step");
/// Cloning the Project there.
pub(crate) const CLONING_STEP: Msg = msg("moving-cloning-step");
/// Writing the package.
pub(crate) const PACKING_STEP: Msg = msg("moving-packing-step");
/// Unpacking on the target.
pub(crate) const UNPACKING_STEP: Msg = msg("moving-unpacking-step");
/// The commit point.
pub(crate) const FINISHING_STEP: Msg = msg("moving-finishing-step");
/// The last step.
pub(crate) const COMMITTING_STEP: Msg = msg("moving-committing-step");
/// Sending, with a percentage.
pub(crate) fn sending_step(percent: u32) -> String {
    tr_with("moving-sending-step", &[("percent", percent.into())])
}
/// A row's and card's progress line.
pub(crate) fn moving_to(machine: &str, step: &str) -> String {
    tr_with(
        "moving-moving-to",
        &[("machine", machine.into()), ("step", step.into())],
    )
}
/// A sidebar row's shorter line: the step is in its tooltip.
pub(crate) fn moving_short(machine: &str) -> String {
    tr_with("moving-moving-short", &[("machine", machine.into())])
}
/// The Cancel icon's tooltip.
pub(crate) const CANCEL_TIP: Msg = msg("moving-cancel-tip");

/// History's line on the copy a Move left.
pub(crate) fn moved_to(machine: &str) -> String {
    tr_with("moving-moved-to", &[("machine", machine.into())])
}
/// What Restore asks of a moved-away copy.
pub(crate) fn restore_ask(workspace: &str, machine: &str) -> String {
    tr_with(
        "moving-restore-ask",
        &[("workspace", workspace.into()), ("machine", machine.into())],
    )
}
/// The question's confirm button.
pub(crate) const RESTORE_ANYWAY: Msg = msg("moving-restore-anyway");

/// A Move that archived here and waits for the target.
pub(crate) fn waiting(machine: &str) -> String {
    tr_with("moving-waiting", &[("machine", machine.into())])
}
/// The banner's button.
pub(crate) const RETRY: Msg = msg("moving-retry");

/// History's short line for a Move that waits on its target; the machine is
/// in its tip.
pub(crate) const WAITING_SHORT: Msg = msg("moving-waiting-short");
/// A finished arrival's toast.
pub(crate) fn finished(workspace: &str, machine: &str) -> String {
    tr_with(
        "moving-finished",
        &[("workspace", workspace.into()), ("machine", machine.into())],
    )
}
/// A Move that came through.
pub(crate) fn moved(workspace: &str, machine: &str) -> String {
    tr_with(
        "moving-moved",
        &[("workspace", workspace.into()), ("machine", machine.into())],
    )
}
/// A Move the user cancelled.
pub(crate) fn cancelled(workspace: &str) -> String {
    tr_with("moving-cancelled", &[("workspace", workspace.into())])
}

/// What a refusal says, for the dialog's alert and the failure toast.
pub(crate) fn refused(failure: &MoveFailure, workspace: &str, machine: &str) -> String {
    match failure {
        MoveFailure::Busy { .. } => BUSY_TITLE.to_string(),
        MoveFailure::Moving { .. } => {
            tr_with("moving-refused-moving", &[("workspace", workspace.into())])
        }
        MoveFailure::NotLive => tr_with(
            "moving-refused-not-live",
            &[("workspace", workspace.into())],
        ),
        MoveFailure::NoRemote => no_remote(machine),
        MoveFailure::SameEnvironment => tr_with(
            "moving-refused-same-environment",
            &[("workspace", workspace.into()), ("machine", machine.into())],
        ),
        MoveFailure::TooLarge {
            size,
            limit,
            largest,
        } => too_large(*size, *limit, largest),
        MoveFailure::DiskFull { needed, free } => tr_with(
            "moving-refused-disk-full",
            &[
                ("machine", machine.into()),
                ("needed", bytes(*needed).into()),
                ("free", bytes(*free).into()),
            ],
        ),
        MoveFailure::AlreadyHere => tr_with(
            "moving-refused-already-here",
            &[("workspace", workspace.into()), ("machine", machine.into())],
        ),
        MoveFailure::BranchDiverged { branch } => tr_with(
            "moving-refused-branch-diverged",
            &[
                ("branch", branch.to_string().into()),
                ("machine", machine.into()),
            ],
        ),
        MoveFailure::BranchCheckedOut { branch, at } => tr_with(
            "moving-refused-branch-checked-out",
            &[
                ("branch", branch.to_string().into()),
                ("display", at.display().to_string().into()),
                ("machine", machine.into()),
            ],
        ),
        // The remote had the commit when the source last fetched, so pushing
        // doesn't help: the target couldn't reach it, or the remote dropped it.
        MoveFailure::BaseMissing { .. } => tr_with(
            "moving-refused-base-missing",
            &[("machine", machine.into())],
        ),
        MoveFailure::Expired => tr("moving-refused-expired").to_owned(),
        MoveFailure::HashMismatch => tr("moving-refused-hash-mismatch").to_owned(),
        MoveFailure::OutOfOrder { .. } | MoveFailure::Unknown | MoveFailure::Committed => {
            tr("moving-refused-out-of-order-unknown-committed").to_owned()
        }
        MoveFailure::HasChildWorktrees => tr_with(
            "moving-refused-has-child-worktrees",
            &[("workspace", workspace.into())],
        ),
        MoveFailure::Failed { reason } => {
            tr_with("moving-refused-failed", &[("reason", reason.into())])
        }
    }
}

/// What a Move says for the destination it doesn't know the name of yet.
pub(crate) const THE_TARGET: Msg = msg("moving-the-target");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_harness_that_runs_has_nothing_to_warn_about() {
        let ready = Readiness::Ready {
            version: "1".to_owned(),
            fit: ensemblr_client::VersionFit::Tested,
        };
        assert_eq!(
            harness_problem(HarnessId::Codex, Some(&ready), "Studio"),
            None
        );
    }

    #[test]
    fn a_signed_out_harness_says_where_and_what_happens() {
        let line = harness_problem(HarnessId::Codex, Some(&Readiness::NotSignedIn), "Studio")
            .unwrap_or_default();
        assert_eq!(
            line,
            "Codex isn't signed in on Studio, so its Sessions can't continue there yet."
        );
    }

    #[test]
    fn a_harness_the_target_lacks_reads_as_not_installed() {
        assert!(
            harness_problem(HarnessId::Pi, None, "Studio")
                .is_some_and(|line| line.contains("isn't installed"))
        );
    }
}
