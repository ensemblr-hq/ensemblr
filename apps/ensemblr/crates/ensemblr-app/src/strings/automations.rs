//! A Project's automations in words (ADR 0250): the rows of Repository →
//! Automations, the refusals the daemon gives for them,
//! and what the app says of an automation elsewhere (a job in the queue, a
//! Session an automation started). One function or constant per thing
//! named; `backticked` parts are paths and commands, which the section sets
//! in the code font.

use ensemblr_client::{AutomationFailure, Failure, RunOutcome};
use ensemblr_core::fleet::automations::{Held, TakesFrom};
use ensemblr_lang::Msg;

use crate::strings::{msg, tr, tr_with};

/// The automations are on their way.
pub(crate) const LOADING: Msg = msg("automations-loading");

/// An automation's row has no run to show yet.
pub(crate) const NEVER_RAN: Msg = msg("automations-never-ran");
pub(crate) const BUSY_TIP: Msg = msg("automations-run-now-busy");

/// Why a command is shown again: it changed while the section was open.
///
/// Takes the automation's `name`; returns the sentence.
pub(crate) fn command_changed_notice(name: &str) -> String {
    tr_with("automations-notice-changed", &[("name", name.into())])
}

/// The Project's automation checkout couldn't be brought up to date.
///
/// Takes the daemon's `reason`; returns the sentence.
pub(crate) fn fetch_error(reason: &str) -> String {
    tr_with("automations-fetch-error", &[("reason", reason.into())])
}

/// How often an automation fires: `every` is a span such as `15m`.
pub(crate) fn every(every: &str) -> String {
    tr_with("automations-every", &[("every", every.into())])
}

/// How long a run may take before it is stopped: `timeout` is a span.
pub(crate) fn timeout(timeout: &str) -> String {
    tr_with("automations-timeout", &[("timeout", timeout.into())])
}

/// A run's outcome.
pub(crate) fn outcome(outcome: RunOutcome) -> &'static str {
    match outcome {
        RunOutcome::Queued => tr("automations-outcome-queued"),
        RunOutcome::Running => tr("automations-outcome-running"),
        RunOutcome::Succeeded => tr("automations-outcome-succeeded"),
        RunOutcome::Failed => tr("automations-outcome-failed"),
        RunOutcome::TimedOut => tr("automations-outcome-timed-out"),
        RunOutcome::Cancelled => tr("automations-outcome-cancelled"),
        RunOutcome::FetchFailed => tr("automations-outcome-fetch-failed"),
    }
}

/// The latest run: its `outcome` and how long ago it ended or began, as a
/// span such as `3h`, with the process's `code` when it exited with one.
pub(crate) fn latest_run(outcome: &str, span: &str, code: Option<i32>) -> String {
    match code {
        Some(code) => tr_with(
            "automations-last-run-exit",
            &[
                ("outcome", outcome.into()),
                ("span", span.into()),
                ("code", code.into()),
            ],
        ),
        None => tr_with(
            "automations-last-run",
            &[("outcome", outcome.into()), ("span", span.into())],
        ),
    }
}

/// The switch's label for `name`, for screen readers and its tooltip.
pub(crate) fn switch_label(name: &str) -> String {
    tr_with("automations-switch", &[("name", name.into())])
}

/// The button that runs an automation now.
pub(crate) const RUN_NOW: Msg = msg("automations-run-now");

/// Why the Machine `machine` starts nothing while the members `by` don't let it
/// in, and what to do.
pub(crate) fn turned_away(machine: &str, by: &[String]) -> String {
    tr_with(
        "automations-held-turned-away",
        &[
            ("machine", machine.into()),
            ("machines", by.join(", ").into()),
        ],
    )
}

/// The kind of `from` and the name it goes by, as a sentence picks its words.
pub(crate) fn shared_source(from: &TakesFrom) -> (&'static str, &str) {
    match from {
        TakesFrom::LinearTeam { name, .. } => ("linear-team", name),
        TakesFrom::LinearProject { name, .. } => ("linear-project", name),
        TakesFrom::KaneoProject { name, .. } => ("kaneo", name),
        TakesFrom::Forge { repository } => ("forge", repository),
    }
}

/// Why `machine` cannot identify this repository, and where to repair its clone.
pub(crate) fn repository_unreadable(machine: &str) -> String {
    let machine = if machine.is_empty() {
        tr("fleet-member-you")
    } else {
        machine
    };
    tr_with(
        "automations-held-repository-unreadable",
        &[("machine", machine.into())],
    )
}

/// Why `machine`'s old pickup work in `workspace` holds starts, and how to
/// identify or retire it.
pub(crate) fn unknown_work(machine: &str, workspace: &str) -> String {
    tr_with(
        "automations-held-unknown-work",
        &[("machine", machine.into()), ("workspace", workspace.into())],
    )
}

/// Why nothing may start: Run now's tooltip and its refusal share it.
/// `machine` is the selected one, `named` the ones the reason names: those that
/// haven't stopped, those that don't let it in, the one that runs it, or the
/// one with the repository that takes the same issues.
pub(crate) fn held(held: &Held, machine: &str, named: &[String]) -> String {
    let first = named.first().map_or(machine, String::as_str);
    match held {
        Held::Elsewhere { .. } => {
            tr_with("automations-held-elsewhere", &[("machine", first.into())])
        }
        Held::NoSelection => tr("automations-held-none").to_owned(),
        Held::TurnedAway { .. } => turned_away(machine, named),
        Held::WaitingFor { .. } => tr_with(
            "automations-held-waiting",
            &[("stopping", named.join(", ").into())],
        ),
        Held::Unasked => tr("automations-held-asking").to_owned(),
        Held::Leaving => tr("automations-held-leaving").to_owned(),
        Held::RepositoryUnreadable => repository_unreadable(first),
        Held::SharedIssues {
            repository: workspace,
            from,
            ..
        } if from.is_unknown() => unknown_work(first, workspace),
        Held::SharedIssues {
            repository, from, ..
        } => {
            let (source, name) = shared_source(from);
            let repository = repository.rsplit('/').next().unwrap_or(repository);
            tr_with(
                "automations-held-shared",
                &[
                    ("repository", repository.into()),
                    ("machine", first.into()),
                    ("source", source.into()),
                    ("name", name.into()),
                ],
            )
        }
    }
}

/// The log is on its way.
pub(crate) const LOG_LOADING: Msg = msg("automations-log-loading");

/// The run wrote nothing.
pub(crate) const LOG_EMPTY: Msg = msg("automations-log-empty");

/// Only the end of the log is shown.
pub(crate) const LOG_TRUNCATED: Msg = msg("automations-log-truncated");

/// The log panel's way out.
pub(crate) const LOG_CLOSE: Msg = msg("automations-log-close");

/// What a Session an automation's run started says of its start.
pub(crate) fn started_by(name: &str) -> String {
    tr_with("automations-started-by", &[("name", name.into())])
}

/// What a compute-queue job of an automation is for, in place of a
/// Workspace's name: `automation <Project>/<name>`.
pub(crate) fn job_place(project: &str, automation: &str) -> String {
    tr_with(
        "automations-job-place",
        &[
            ("project", project.into()),
            ("automation", automation.into()),
        ],
    )
}

/// The title of a compute-queue job of the automation `automation`.
pub(crate) fn job_title(automation: &str) -> String {
    tr_with(
        "automations-job-title",
        &[("automation", automation.into())],
    )
}

/// Why the daemon refused an automation request, in words.
pub(crate) fn failure(failure: &AutomationFailure) -> String {
    match failure {
        AutomationFailure::Unknown { automation } => tr_with(
            "automations-failure-unknown",
            &[("name", automation.as_str().into())],
        ),
        AutomationFailure::NoCheckout { reason } => tr_with(
            "automations-failure-no-checkout",
            &[("reason", reason.as_str().into())],
        ),
        AutomationFailure::CommandChanged { automation } => tr_with(
            "automations-failure-command-changed",
            &[("name", automation.as_str().into())],
        ),
        AutomationFailure::Off { automation } => tr_with(
            "automations-failure-off",
            &[("name", automation.as_str().into())],
        ),
        AutomationFailure::Changed { automation } => tr_with(
            "automations-failure-changed",
            &[("name", automation.as_str().into())],
        ),
        AutomationFailure::Busy { running } => tr_with(
            "automations-failure-busy",
            &[("running", running.as_str().into())],
        ),
        AutomationFailure::UnknownRun => tr("automations-failure-unknown-run").to_owned(),
        AutomationFailure::StoreFailed => tr("automations-failure-store-failed").to_owned(),
        AutomationFailure::RepositoryUnknown { automation, why } => tr_with(
            "automations-failure-repository-unknown",
            &[
                ("name", automation.as_str().into()),
                ("reason", crate::strings::pickup::run_notice(why).into()),
            ],
        ),
        AutomationFailure::Updating => {
            crate::strings::failures::refused(&Failure::UpdateInProgress)
        }
        AutomationFailure::Held {
            held: why,
            selected,
            machines,
        } => {
            let selected = selected.as_ref().map(|machine| machine.name.as_str());
            let named: Vec<String> = machines
                .iter()
                .map(|machine| machine.name.clone())
                .collect();
            held(why, selected.unwrap_or_default(), &named)
        }
        AutomationFailure::SelectionChanged => {
            tr("automations-failure-selection-changed").to_owned()
        }
        AutomationFailure::NotAMember => tr("automations-failure-not-a-member").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unknown work names its holder rather than an empty repository in held explanations.
    #[test]
    fn unknown_pickup_work_names_its_holder_and_recovery() {
        let _language = ensemblr_lang::serial();
        ensemblr_lang::set(ensemblr_lang::Language::English);
        let reason = Held::SharedIssues {
            repository: "Fix the login".into(),
            machine: ensemblr_core::fleet::MachineKey([3; 32]),
            from: Box::new(TakesFrom::Forge {
                repository: String::new(),
            }),
        };
        assert_eq!(
            held(&reason, "studio", &["build-box".to_owned()]),
            "A pickup's Workspace on build-box, Fix the login, is still open, and which issues it holds can't be read there. Archive that Workspace, or clone its repository again if it is missing."
        );
    }

    /// Unreadable clones have the same recovery text in status and held tooltips.
    #[test]
    fn unreadable_repository_status_and_tooltip_share_the_recovery() {
        let _language = ensemblr_lang::serial();
        ensemblr_lang::set(ensemblr_lang::Language::English);
        let text = held(&Held::RepositoryUnreadable, "studio", &[]);
        assert_eq!(
            text,
            "studio can't read this repository's git remote. Check the clone there."
        );
        assert_eq!(
            held(&Held::RepositoryUnreadable, "default", &["studio".into()]),
            text
        );
        assert_eq!(
            text,
            crate::strings::automations_page::status(
                &crate::model::automations::status::Cause::Held(
                    crate::model::automations::status::Hold::RepositoryUnreadable {
                        machine: "studio".into()
                    }
                )
            )
        );
    }
}
