//! Builder A's words (phase 11): the Plan and AFK toggles and their
//! tooltips, the review bar, the Plan card, and the compute queue's
//! panel.

use crate::strings::{msg, tr, tr_with};
use ensemblr_core::plan::PlanDecision;
use ensemblr_lang::Msg;

/// The Plan Mode toggle.
pub(crate) const PLAN: Msg = msg("agent-modes-plan");
/// The AFK toggle.
pub(crate) const AFK: Msg = msg("agent-modes-afk");
/// What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060:
/// name the behaviour).
pub(crate) const PLAN_DOES: Msg = msg("agent-modes-plan-does");
/// What AFK does.
pub(crate) const AFK_DOES: Msg = msg("agent-modes-afk-does");

/// A mode toggle's tooltip: its name and state, then what it does.
pub(crate) fn toggle_tip(name: &str, on: bool, does: &str) -> String {
    let args = [("name", name.into()), ("does", does.into())];
    if on {
        tr_with("agent-modes-toggle-tip-on", &args)
    } else {
        tr_with("agent-modes-toggle-tip-off", &args)
    }
}

/// The review bar while a plan waits.
pub(crate) fn plan_ready(title: &str) -> String {
    if title.trim().is_empty() {
        tr("agent-modes-plan-ready-untitled").to_owned()
    } else {
        tr_with("agent-modes-plan-ready-titled", &[("title", title.into())])
    }
}
/// Why the draft can't be sent while a plan waits, and what happens to it.
pub(crate) const LOCKED: Msg = msg("agent-modes-locked");
/// The review bar while the user refines the plan.
pub(crate) const REFINING: Msg = msg("agent-modes-refining");
/// Opens the plan.
pub(crate) const OPEN_PLAN: Msg = msg("agent-modes-open-plan");
/// Open plan's tooltip.
pub(crate) const OPEN_PLAN_DOES: Msg = msg("agent-modes-open-plan-does");
/// Approves the plan.
pub(crate) const APPROVE: Msg = msg("agent-modes-approve");
/// Approve's tooltip.
pub(crate) const APPROVE_DOES: Msg = msg("agent-modes-approve-does");
/// Asks for changes.
pub(crate) const REFINE: Msg = msg("agent-modes-refine");
/// Refine's tooltip.
pub(crate) const REFINE_DOES: Msg = msg("agent-modes-refine-does");
/// Hands the plan to a new chat.
pub(crate) const HAND_OFF: Msg = msg("agent-modes-hand-off");
/// Hand off's tooltip.
pub(crate) const HAND_OFF_DOES: Msg = msg("agent-modes-hand-off-does");
/// Hand off on this chat's model.
pub(crate) const SAME_MODEL: Msg = msg("agent-modes-same-model");

/// The Plan card's revision.
pub(crate) fn revision(revision: u32) -> String {
    tr_with("agent-modes-revision", &[("revision", revision.into())])
}
/// Under a cut plan.
pub(crate) const SHOW_MORE: Msg = msg("agent-modes-show-more");
/// Under an opened plan.
pub(crate) const SHOW_LESS: Msg = msg("agent-modes-show-less");

/// The timeline's line for a decision on the plan.
pub(crate) fn decided(decision: PlanDecision) -> &'static str {
    match decision {
        PlanDecision::Approved => tr("agent-modes-decided-approved"),
        PlanDecision::Refining => tr("agent-modes-decided-refining"),
        PlanDecision::HandedOff { .. } => tr("agent-modes-decided-handed-off"),
        PlanDecision::Dismissed => tr("agent-modes-decided-dismissed"),
    }
}

/// The compute queue's panel.
pub(crate) const QUEUE: Msg = msg("agent-modes-queue");
/// The panel's count badge, as the screen reader says it.
pub(crate) fn jobs(count: usize) -> String {
    tr_with("agent-modes-jobs", &[("count", count.into())])
}
/// A job that waits for a slot.
pub(crate) fn queued(position: u32) -> String {
    tr_with("agent-modes-queued", &[("position", position.into())])
}
/// How long a job has run, `seconds`, as `m:ss` or `h:mm:ss`: all its row
/// says of a running job, since the spinner mark says that it runs.
pub(crate) fn running(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}
/// Runs a queued job now, past the slots.
pub(crate) const START_NOW: Msg = msg("agent-modes-start-now");
/// Cancels a job.
pub(crate) const CANCEL: Msg = msg("agent-modes-cancel");
/// Opens a job's log.
pub(crate) const OPEN_LOG: Msg = msg("agent-modes-open-log");
/// A job's Workspace, `place`, on the Machine `machine` whose queue it is
/// in, while the app has several Environments.
pub(crate) fn on_machine(place: &str, machine: &str) -> String {
    if place.is_empty() {
        machine.to_owned()
    } else {
        tr_with(
            "agent-modes-on-machine",
            &[("place", place.into()), ("machine", machine.into())],
        )
    }
}
/// Show Compute Queue with nothing in it.
pub(crate) const QUEUE_EMPTY: Msg = msg("agent-modes-queue-empty");
/// Where a file the app can't open yet is: `path` in the Workspace
/// `place`.
pub(crate) fn file_at(path: &str, place: &str) -> String {
    if place.is_empty() {
        tr_with("agent-modes-file-at-in-workspace", &[("path", path.into())])
    } else {
        tr_with(
            "agent-modes-file-at-in-place",
            &[("path", path.into()), ("place", place.into())],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{plan_ready, running};

    #[test]
    fn a_running_job_counts_minutes_then_hours() {
        assert_eq!(running(0), "0:00");
        assert_eq!(running(102), "1:42");
        assert_eq!(running(3_725), "1:02:05");
        assert_eq!(running(-4), "0:00");
    }

    #[test]
    fn the_bar_names_the_plan_once_it_has_a_title() {
        assert_eq!(plan_ready(""), "Plan ready for review");
        assert_eq!(plan_ready("Parser"), "Plan ready for review \u{b7} Parser");
    }
}

#[cfg(test)]
mod toggle_tests {
    #[test]
    fn a_mode_toggles_tooltip_names_it_and_its_state() {
        assert_eq!(
            super::toggle_tip(super::PLAN.get(), true, super::PLAN_DOES.get()),
            "Plan Mode: on. Reads and plans. Nothing is written until you approve."
        );
        assert!(
            super::toggle_tip(super::AFK.get(), false, super::AFK_DOES.get())
                .starts_with("AFK: off.")
        );
    }
}
