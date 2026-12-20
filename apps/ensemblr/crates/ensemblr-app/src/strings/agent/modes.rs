//! Builder A's words (phase 11): the Plan and AFK toggles and their
//! tooltips, the review bar, the Plan card, and the compute queue's
//! panel.

use crate::model::agent::job_card::{Outcome, PastRun, Usage};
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
/// The job card's label for who queued the job.
pub(crate) const CARD_QUEUED_BY: Msg = msg("agent-modes-card-queued-by");
/// Who queued a job the user put in the queue.
pub(crate) const CARD_YOU: Msg = msg("agent-modes-card-you");
/// The job card's label for when the job was queued.
pub(crate) const CARD_QUEUED: Msg = msg("agent-modes-card-queued");
/// The job card's label for the job's Workspace.
pub(crate) const CARD_WORKSPACE: Msg = msg("agent-modes-card-workspace");
/// Who queued a job an automation started.
pub(crate) const CARD_AUTOMATION: Msg = msg("agent-modes-card-automation");
/// The job card's label for what an automation's job belongs to.
pub(crate) const CARD_BELONGS_TO: Msg = msg("agent-modes-card-belongs-to");
/// The job card's label for where the job runs.
pub(crate) const CARD_RUNS_IN: Msg = msg("agent-modes-card-runs-in");
/// The job card's label for the job's log file.
pub(crate) const CARD_LOG: Msg = msg("agent-modes-card-log");
/// The job card's label for the latest earlier run.
pub(crate) const CARD_LAST_RUN: Msg = msg("agent-modes-card-last-run");
/// The job card's label for what the job's processes use.
pub(crate) const CARD_USAGE: Msg = msg("agent-modes-card-usage");

/// A moment as a clock time of day, in milliseconds since the Unix epoch.
pub(crate) fn clock_time(ms: i64) -> String {
    ensemblr_ui::clock::time_of_day(u64::try_from(ms).unwrap_or_default())
}

/// A span of `ms` milliseconds as `m:ss` or `h:mm:ss`, as the row's clock
/// reads one.
pub(crate) fn span(ms: i64) -> String {
    running(ms / 1000)
}

/// A running job's status: how long it has run, `elapsed`, of the typical
/// duration, `typical`, and when it has run past it, by how much, `over`.
pub(crate) fn status_running(elapsed: &str, typical: &str, over: Option<&str>) -> String {
    match over {
        Some(over) => tr_with(
            "agent-modes-card-status-over",
            &[
                ("elapsed", elapsed.into()),
                ("typical", typical.into()),
                ("over", over.into()),
            ],
        ),
        None => tr_with(
            "agent-modes-card-status-progress",
            &[("elapsed", elapsed.into()), ("typical", typical.into())],
        ),
    }
}

/// A running job's status when no earlier run gives a typical duration: how
/// long it has run, `elapsed`.
pub(crate) fn status_running_alone(elapsed: &str) -> String {
    tr_with(
        "agent-modes-card-status-running",
        &[("elapsed", elapsed.into())],
    )
}

/// A queued job's status: its place in line, `position`, how long it has
/// waited, `waited`, and where its command has a typical duration, that,
/// `typical`.
pub(crate) fn status_queued(position: u32, waited: &str, typical: Option<&str>) -> String {
    match typical {
        Some(typical) => tr_with(
            "agent-modes-card-status-queued-usually",
            &[
                ("position", position.into()),
                ("waited", waited.into()),
                ("typical", typical.into()),
            ],
        ),
        None => tr_with(
            "agent-modes-card-status-queued",
            &[("position", position.into()), ("waited", waited.into())],
        ),
    }
}

/// The card's history line for a command that never ran before.
pub(crate) const CARD_NO_HISTORY: Msg = msg("agent-modes-card-no-history");

/// When a job was queued, `time`, and for a job that runs, how long it
/// waited for its slot, `waited`.
pub(crate) fn queued_at(time: &str, waited: Option<&str>) -> String {
    match waited {
        Some(waited) => tr_with(
            "agent-modes-card-queued-waited",
            &[("time", time.into()), ("waited", waited.into())],
        ),
        None => time.to_owned(),
    }
}

/// Where a job runs: the Child worktree `worktree`, the folder `folder`
/// in it, or both. `None` when it runs at the root of the Workspace's own.
pub(crate) fn runs_in(worktree: Option<&str>, folder: Option<&str>) -> Option<String> {
    match (worktree, folder) {
        (Some(worktree), Some(folder)) => Some(tr_with(
            "agent-modes-card-runs-in-both",
            &[("worktree", worktree.into()), ("folder", folder.into())],
        )),
        (Some(only), None) | (None, Some(only)) => Some(only.to_owned()),
        (None, None) => None,
    }
}

/// How the latest earlier run ended, after `duration`, and how long ago
/// that was at `now` (milliseconds since the Unix epoch).
pub(crate) fn last_run(run: &PastRun, now: i64) -> String {
    let args = [
        ("duration", span(run.duration_ms).into()),
        ("ago", crate::strings::review::ago(run.ended_at, now).into()),
    ];
    match run.outcome {
        Outcome::Exited(Some(0)) => tr_with("agent-modes-card-last-passed", &args),
        Outcome::Exited(Some(code)) => {
            let args = [args[0].clone(), args[1].clone(), ("code", code.into())];
            tr_with("agent-modes-card-last-failed", &args)
        }
        Outcome::Exited(None) => tr_with("agent-modes-card-last-signal", &args),
        Outcome::Cancelled => tr_with("agent-modes-card-last-cancelled", &args),
    }
}

/// What a running job's processes use: CPU where the first interval has
/// passed, resident memory and how many processes.
pub(crate) fn usage(usage: &Usage) -> String {
    let memory = crate::strings::setup::bytes(usage.rss_bytes);
    let processes = usage.processes;
    match usage.cpu_percent {
        Some(cpu) => tr_with(
            "agent-modes-card-usage-cpu",
            &[
                ("cpu", percent(cpu).into()),
                ("memory", memory.into()),
                ("processes", processes.into()),
            ],
        ),
        None => tr_with(
            "agent-modes-card-usage-idle",
            &[("memory", memory.into()), ("processes", processes.into())],
        ),
    }
}

/// A CPU share in whole percent of one core: `42%`, `310%` on several.
fn percent(cpu: f32) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a reading rounded to whole percent and kept from 0 to a million"
    )]
    let whole = cpu.round().clamp(0., 1_000_000.) as u32;
    tr_with("agent-modes-card-percent", &[("percent", whole.into())])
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
