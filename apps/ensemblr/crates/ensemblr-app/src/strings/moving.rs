//! Words for moving a Workspace to another Environment (phase 19, part C4):
//! the dialog, the progress on a row or card, History's moved-away row, the
//! banner of a Move that waits, and what each refusal says.

use ensemblr_client::{MoveBusy, MoveFailure, Readiness};
use ensemblr_core::HarnessId;

use super::setup::{bytes, harness_name};

/// The menu's and palette's label.
pub(crate) const MOVE_TO: &str = "Move to…";

/// The dialog's title.
pub(crate) fn title(workspace: &str) -> String {
    format!("Move {workspace}")
}
/// What a Move does, under the title.
pub(crate) const BODY: &str =
    "Files, unpushed commits and Sessions go with it. This copy is archived here once they arrive.";
/// Above the list of Environments.
pub(crate) const MOVE_TARGET: &str = "Move to";
/// A greyed row's second line.
pub(crate) const UNREACHABLE: &str = "Can't be reached right now";
/// While the check runs.
pub(crate) fn checking(machine: &str) -> String {
    format!("Asking {machine} and this computer what can move…")
}
/// The check itself failed.
pub(crate) const CHECK_FAILED: &str = "Couldn't check this Workspace.";
/// What stays behind.
pub(crate) const STAYS: &str = "Terminals, running processes and gitignored files stay here.";
/// The Cancel button.
pub(crate) const CANCEL: &str = "Cancel";
/// The confirm button.
pub(crate) fn confirm(machine: &str) -> String {
    format!("Move to {machine}")
}
/// The confirm button before a target is checked.
pub(crate) const CONFIRM_PLAIN: &str = "Move";

/// Over a list of what is running.
pub(crate) const BUSY_TITLE: &str = "Wait for these to finish first:";

/// One thing that refuses the Move, in a line. `session` is the Session's
/// name, when the app knows it.
pub(crate) fn busy(item: &MoveBusy, session: Option<&str>) -> String {
    let session = session.unwrap_or("a Session");
    match item {
        MoveBusy::Turn { .. } => format!("A turn runs in {session}."),
        MoveBusy::Queued { count: 1, .. } => format!("1 message waits in {session}."),
        MoveBusy::Queued { count, .. } => format!("{count} messages wait in {session}."),
        MoveBusy::RunScript { name } => format!("The {name} script is running."),
        MoveBusy::Setup => "The Setup script is running.".to_owned(),
        MoveBusy::Job { label } => format!("{label} is waiting in the Compute queue."),
    }
}

/// A Harness a Session uses that `machine` can't run yet.
pub(crate) fn harness_problem(
    harness: HarnessId,
    readiness: Option<&Readiness>,
    machine: &str,
) -> Option<String> {
    let name = harness_name(harness);
    let stuck = "so its Sessions can't continue there yet";
    match readiness {
        Some(Readiness::Ready { .. } | Readiness::Unprobed) => None,
        Some(Readiness::NotSignedIn) => {
            Some(format!("{name} isn't signed in on {machine}, {stuck}."))
        }
        Some(Readiness::NotInstalled) | None => {
            Some(format!("{name} isn't installed on {machine}, {stuck}."))
        }
        Some(Readiness::NoModels) => Some(format!(
            "{name} has no model you can use on {machine}, {stuck}."
        )),
        Some(_) => Some(format!("{name} doesn't run on {machine}, {stuck}.")),
    }
}

/// How much moves.
pub(crate) fn size(estimate: u64) -> String {
    format!("About {} moves.", bytes(estimate))
}
/// The Move is over what one carries, and what is largest.
pub(crate) fn too_large(size: u64, limit: u64, largest: &[(String, u64)]) -> String {
    let parts = largest
        .iter()
        .take(3)
        .map(|(name, size)| format!("{name} ({})", bytes(*size)))
        .collect::<Vec<_>>()
        .join(", ");
    let head = format!(
        "This Workspace is {}, over the {} a Move carries.",
        bytes(size),
        bytes(limit)
    );
    if parts.is_empty() {
        head
    } else {
        format!("{head} Largest: {parts}. Clean those up and try again.")
    }
}
/// The Project has no remote.
pub(crate) fn no_remote(machine: &str) -> String {
    format!("This Project has no remote, so it can't be cloned on {machine}.")
}

/// A Move's step, on a row or card, after "Moving to {machine}".
pub(crate) const CHECKING_STEP: &str = "Checking";
/// Cloning the Project there.
pub(crate) const CLONING_STEP: &str = "Cloning the Project";
/// Writing the package.
pub(crate) const PACKING_STEP: &str = "Packing";
/// Unpacking on the target.
pub(crate) const UNPACKING_STEP: &str = "Unpacking";
/// The commit point.
pub(crate) const FINISHING_STEP: &str = "Archiving here";
/// The last step.
pub(crate) const COMMITTING_STEP: &str = "Going live";
/// Sending, with a percentage.
pub(crate) fn sending_step(percent: u32) -> String {
    format!("Sending {percent}%")
}
/// A row's and card's progress line.
pub(crate) fn moving_to(machine: &str, step: &str) -> String {
    format!("Moving to {machine} · {step}")
}
/// A sidebar row's shorter line: the step is in its tooltip.
pub(crate) fn moving_short(machine: &str) -> String {
    format!("Moving to {machine}…")
}
/// The Cancel icon's tooltip.
pub(crate) const CANCEL_TIP: &str = "Cancel the Move";

/// History's line on the copy a Move left.
pub(crate) fn moved_to(machine: &str) -> String {
    format!("Moved to {machine}")
}
/// What Restore asks of a moved-away copy.
pub(crate) fn restore_ask(workspace: &str, machine: &str) -> String {
    format!("{workspace} lives on {machine} now. Restore this copy too?")
}
/// The question's confirm button.
pub(crate) const RESTORE_ANYWAY: &str = "Restore this copy";

/// A Move that archived here and waits for the target.
pub(crate) fn waiting(machine: &str) -> String {
    format!("Waiting for {machine} to finish the Move")
}
/// The banner's button.
pub(crate) const RETRY: &str = "Retry";

/// History's short line for a Move that waits on its target; the machine is
/// in its tip.
pub(crate) const WAITING_SHORT: &str = "Move waiting";
/// A finished arrival's toast.
pub(crate) fn finished(workspace: &str, machine: &str) -> String {
    format!("{workspace} finished moving to {machine}")
}
/// A Move that came through.
pub(crate) fn moved(workspace: &str, machine: &str) -> String {
    format!("{workspace} moved to {machine}")
}
/// A Move the user cancelled.
pub(crate) fn cancelled(workspace: &str) -> String {
    format!("Stopped moving {workspace}. It is still here, as it was.")
}

/// What a refusal says, for the dialog's alert and the failure toast.
pub(crate) fn refused(failure: &MoveFailure, workspace: &str, machine: &str) -> String {
    match failure {
        MoveFailure::Busy { .. } => BUSY_TITLE.to_owned(),
        MoveFailure::Moving { .. } => format!("{workspace} is already being moved."),
        MoveFailure::NotLive => format!("{workspace} isn't live, so it can't move."),
        MoveFailure::NoRemote => no_remote(machine),
        MoveFailure::SameEnvironment => format!("{workspace} is on {machine} already."),
        MoveFailure::TooLarge {
            size,
            limit,
            largest,
        } => too_large(*size, *limit, largest),
        MoveFailure::DiskFull { needed, free } => format!(
            "{machine} needs {} free for this Move and has {}.",
            bytes(*needed),
            bytes(*free)
        ),
        MoveFailure::AlreadyHere => format!("{workspace} is already live on {machine}."),
        MoveFailure::BranchDiverged { branch } => {
            format!("{branch} on {machine} has commits this Workspace doesn't. Nothing moved.")
        }
        MoveFailure::BranchCheckedOut { branch, at } => format!(
            "{branch} is checked out at {} on {machine}. Nothing moved.",
            at.display()
        ),
        // The remote had the commit when the source last fetched, so pushing
        // doesn't help: the target couldn't reach it, or the remote dropped it.
        MoveFailure::BaseMissing { .. } => format!(
            "{machine} couldn't fetch a commit this Workspace builds on. Nothing moved. Check that {machine} can reach the Project's remote and that the commit is still on it, then try again."
        ),
        MoveFailure::Expired => {
            "The Move took too long and was given up. Nothing moved.".to_owned()
        }
        MoveFailure::HashMismatch => {
            "The files changed in transit. Nothing moved; try again.".to_owned()
        }
        MoveFailure::OutOfOrder { .. } | MoveFailure::Unknown | MoveFailure::Committed => {
            "The two computers disagreed about the Move. Nothing moved; try again.".to_owned()
        }
        MoveFailure::HasChildWorktrees => format!(
            "{workspace} has child worktrees. Merge them back or discard them, then move it."
        ),
        MoveFailure::Failed { reason } => format!("The Move failed: {reason}. Nothing moved."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_harness_that_runs_has_nothing_to_warn_about() {
        let ready = Readiness::Ready {
            version: "1".to_owned(),
            untested: false,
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
