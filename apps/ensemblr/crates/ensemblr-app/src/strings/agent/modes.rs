//! Builder A's words (phase 11): the Plan and AFK toggles and their
//! tooltips, the review bar, the Plan card, and the compute queue's
//! panel.

use ensemblr_core::plan::PlanDecision;

/// The Plan Mode toggle.
pub(crate) const PLAN: &str = "Plan Mode";
/// The AFK toggle.
pub(crate) const AFK: &str = "AFK";
/// What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060:
/// name the behaviour).
pub(crate) const PLAN_DOES: &str = "Reads and plans. Nothing is written until you approve.";
/// What AFK does.
pub(crate) const AFK_DOES: &str = "Works without asking you. Opens a pull request, never merges.";

/// A mode toggle's tooltip: its name and state, then what it does.
pub(crate) fn toggle_tip(name: &str, on: bool, does: &str) -> String {
    let state = if on { "on" } else { "off" };
    format!("{name}: {state}. {does}")
}

/// The review bar while a plan waits.
pub(crate) fn plan_ready(title: &str) -> String {
    if title.trim().is_empty() {
        "Plan ready for review".to_owned()
    } else {
        format!("Plan ready for review \u{b7} {title}")
    }
}
/// Why the draft can't be sent while a plan waits, and what happens to it.
pub(crate) const LOCKED: &str =
    "Sending waits for your decision. What you write goes with Approve.";
/// The review bar while the user refines the plan.
pub(crate) const REFINING: &str = "Refining the plan; send your changes";
/// Opens the plan.
pub(crate) const OPEN_PLAN: &str = "Open plan";
/// Open plan's tooltip.
pub(crate) const OPEN_PLAN_DOES: &str = "Show the whole plan";
/// Approves the plan.
pub(crate) const APPROVE: &str = "Approve";
/// Approve's tooltip.
pub(crate) const APPROVE_DOES: &str = "Plan Mode goes off and the agent implements the plan";
/// Asks for changes.
pub(crate) const REFINE: &str = "Refine";
/// Refine's tooltip.
pub(crate) const REFINE_DOES: &str = "Write what to change; the agent revises the whole plan";
/// Hands the plan to a new chat.
pub(crate) const HAND_OFF: &str = "Hand off";
/// Hand off's tooltip.
pub(crate) const HAND_OFF_DOES: &str = "A new chat in this Workspace implements the plan";
/// Hand off on this chat's model.
pub(crate) const SAME_MODEL: &str = "Same Model";

/// The Plan card's revision.
pub(crate) fn revision(revision: u32) -> String {
    format!("Revision {revision}")
}
/// Under a cut plan.
pub(crate) const SHOW_MORE: &str = "Show more";
/// Under an opened plan.
pub(crate) const SHOW_LESS: &str = "Show less";

/// The timeline's line for a decision on the plan.
pub(crate) const fn decided(decision: PlanDecision) -> &'static str {
    match decision {
        PlanDecision::Approved => "You approved the plan",
        PlanDecision::Refining => "You asked for changes to the plan",
        PlanDecision::HandedOff { .. } => "You handed the plan to a new chat",
        PlanDecision::Dismissed => "Plan Mode went off; the plan was set aside",
    }
}

/// The compute queue's panel.
pub(crate) const QUEUE: &str = "Compute queue";
/// The panel's count badge, as the screen reader says it.
pub(crate) fn jobs(count: usize) -> String {
    match count {
        1 => "1 job".to_owned(),
        count => format!("{count} jobs"),
    }
}
/// A job that waits for a slot.
pub(crate) fn queued(position: u32) -> String {
    format!("Queued #{position}")
}
/// A job that runs, for `seconds`.
pub(crate) fn running(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("Running {hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("Running {minutes}:{seconds:02}")
    }
}
/// Runs a queued job now, past the slots.
pub(crate) const START_NOW: &str = "Start now";
/// Cancels a job.
pub(crate) const CANCEL: &str = "Cancel";
/// Opens a job's log.
pub(crate) const OPEN_LOG: &str = "Open log";
/// A job's Workspace, `place`, on the Machine `machine` whose queue it is
/// in, while the app has several Environments.
pub(crate) fn on_machine(place: &str, machine: &str) -> String {
    if place.is_empty() {
        machine.to_owned()
    } else {
        format!("{place} · {machine}")
    }
}
/// Show Compute Queue with nothing in it.
pub(crate) const QUEUE_EMPTY: &str = "Nothing is in the Compute queue.";
/// Where a file the app can't open yet is: `path` in the Workspace
/// `place`.
pub(crate) fn file_at(path: &str, place: &str) -> String {
    if place.is_empty() {
        format!("It's {path} in its Workspace.")
    } else {
        format!("It's {path} in {place}.")
    }
}

#[cfg(test)]
mod tests {
    use super::{plan_ready, running};

    #[test]
    fn a_running_job_counts_minutes_then_hours() {
        assert_eq!(running(0), "Running 0:00");
        assert_eq!(running(102), "Running 1:42");
        assert_eq!(running(3_725), "Running 1:02:05");
        assert_eq!(running(-4), "Running 0:00");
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
            super::toggle_tip(super::PLAN, true, super::PLAN_DOES),
            "Plan Mode: on. Reads and plans. Nothing is written until you approve."
        );
        assert!(super::toggle_tip(super::AFK, false, super::AFK_DOES).starts_with("AFK: off."));
    }
}
