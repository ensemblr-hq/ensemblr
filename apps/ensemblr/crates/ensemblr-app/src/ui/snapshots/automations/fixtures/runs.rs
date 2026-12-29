//! The runs the automations scenes list: the latest of each row, and the
//! kept ones of the runs dialog.

use ensemblr_client::{
    AutomationRunView, AutomationView, Failure, LeftOut, LeftOutReason, PickedUp, PickedUpState,
    PickupIssue, PickupReport, RunOutcome, StartProblem,
};
use ensemblr_core::automation::interval::Cause;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::{AutomationRunId, HarnessId, SessionId};

use super::super::super::chat::fixtures::NOW;
use super::{ARCHIVED, MINUTE, STARTED, audit, implement};
use crate::model::workspaces::testing::workspace_id;

/// `shown` after a run that ended four minutes ago with `outcome` and, for a
/// pickup, `report`.
pub(in crate::ui::snapshots::automations) fn ran(
    shown: AutomationView,
    outcome: RunOutcome,
    report: Option<PickupReport>,
) -> AutomationView {
    let ended = NOW - 4 * MINUTE;
    let run = AutomationRunView {
        id: AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
        automation: shown.name,
        cause: Cause::Interval,
        outcome,
        queued_at: ended - 3 * MINUTE - 1_000,
        started_at: Some(ended - 3 * MINUTE),
        ended_at: outcome.ended().then_some(ended),
        exit_code: (outcome == RunOutcome::Failed).then_some(1),
        reason: None,
        pickup: report,
    };
    AutomationView {
        last_fired_at: Some(ended),
        next_due_at: Some(NOW + 11 * MINUTE),
        latest: Some(run),
        ..shown
    }
}

/// Run `n` of `shown`, begun `ago` ms before now.
fn run_at(
    shown: &AutomationView,
    n: u128,
    ago: i64,
    outcome: RunOutcome,
    report: Option<PickupReport>,
) -> AutomationRunView {
    let began = NOW - ago;
    AutomationRunView {
        id: AutomationRunId::from_uuid(uuid::Uuid::from_u128(n)),
        automation: shown.name,
        cause: Cause::Interval,
        outcome,
        queued_at: began,
        started_at: Some(began),
        ended_at: outcome.ended().then_some(began + MINUTE),
        exit_code: (outcome == RunOutcome::Failed).then_some(1),
        reason: None,
        pickup: report,
    }
}

/// The runs `implement` keeps: one that started issues, a night that found
/// nothing, and yesterday's failed one.
pub(in crate::ui::snapshots::automations) fn history() -> Vec<AutomationRunView> {
    let shown = implement();
    let day = 24 * 60 * MINUTE;
    let started = run_at(&shown, 1, 4 * MINUTE, RunOutcome::Succeeded, Some(full()));
    let empty = (0..27_u8).map(|at| {
        run_at(
            &shown,
            100 + u128::from(at),
            (20 + 15 * i64::from(at)) * MINUTE,
            RunOutcome::Succeeded,
            Some(nothing()),
        )
    });
    let failed = AutomationRunView {
        reason: Some("Linear couldn't be read".to_owned()),
        ..run_at(&shown, 2, day, RunOutcome::Failed, Some(nothing()))
    };
    std::iter::once(started)
        .chain(empty)
        .chain([failed])
        .collect()
}

/// The runs the command `audit` keeps.
pub(in crate::ui::snapshots::automations) fn checks() -> Vec<AutomationRunView> {
    let shown = audit(AutomationState::Failing);
    let day = 24 * 60 * MINUTE;
    vec![
        run_at(&shown, 1, 4 * MINUTE, RunOutcome::Failed, None),
        run_at(&shown, 2, day, RunOutcome::Succeeded, None),
        run_at(&shown, 3, 2 * day, RunOutcome::Succeeded, None),
    ]
}

/// The issue `WEB-<number>`.
fn issue(number: u32) -> PickupIssue {
    PickupIssue {
        source: IssueSource::Linear,
        identifier: format!("WEB-{number}"),
        url: format!("https://linear.app/acme/issue/WEB-{number}"),
    }
}

/// The issue `number` in Workspace `n`, which fared as `state`.
fn taken(number: u32, n: u128, state: PickedUpState) -> PickedUp {
    PickedUp {
        issue: issue(number),
        workspace: workspace_id(n),
        session: SessionId::from_uuid(uuid::Uuid::from_u128(u128::from(number))),
        state,
    }
}

/// The report of a run that found nothing.
pub(in crate::ui::snapshots::automations) fn nothing() -> PickupReport {
    PickupReport {
        marker: "Ready for agent".to_owned(),
        started: Vec::new(),
        left_out: Vec::new(),
        more_left_out: 0,
        notices: Vec::new(),
    }
}

/// The report of a run that started two issues, one of whose agents didn't
/// start, and left out thirteen.
pub(super) fn full() -> PickupReport {
    let failure = Failure::HarnessUnavailable {
        harness: HarnessId::ClaudeCode,
    };
    let held = |number, n| LeftOut {
        issue: issue(number),
        reason: LeftOutReason::Taken {
            workspace: workspace_id(n),
        },
    };
    let over = |number| LeftOut {
        issue: issue(number),
        reason: LeftOutReason::OverLimit,
    };
    PickupReport {
        started: vec![
            taken(142, STARTED, PickedUpState::Started),
            taken(
                140,
                ARCHIVED,
                PickedUpState::NotStarted {
                    why: StartProblem::Failed { failure },
                },
            ),
        ],
        left_out: vec![
            held(131, STARTED),
            held(133, ARCHIVED),
            over(151),
            over(152),
        ],
        more_left_out: 9,
        ..nothing()
    }
}
