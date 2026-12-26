//! What the CLI prints of an issue pickup (ADR 0275): its scope before it is
//! turned on, and the record of a run.

use std::fmt::Write as _;

use ensemblr_client::{
    ForgeInfo, LeftOutReason, PickedUp, PickedUpState, PickupNotice, PickupReport, StartProblem,
    WorkspaceSummary,
};
use ensemblr_core::WorkspaceId;
use ensemblr_core::automation::pickup::PickupScope;
use ensemblr_core::integrations::IssueSource;

use crate::render::visible;

/// The containers `scope` names and the repository `forge` is, on one line;
/// `None` when there is neither.
pub(super) fn scope_line(scope: &PickupScope, forge: Option<&ForgeInfo>) -> Option<String> {
    let lists = [
        ("Linear teams", &scope.linear_teams),
        ("Linear projects", &scope.linear_projects),
        ("Kaneo projects", &scope.kaneo_projects),
    ];
    let parts: Vec<String> = lists
        .into_iter()
        .filter(|(_, names)| !names.is_empty())
        .map(|(label, names)| format!("{label} {}", visible(&names.join(", "))))
        .chain(forge.map(|forge| visible(&format!("{}/{}", forge.host, forge.path))))
        .collect();
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// A run's record: a line per issue started or left out, and per tracker that
/// couldn't be asked. `workspaces` names the Workspaces that are still there.
pub(super) fn record(report: &PickupReport, workspaces: &[WorkspaceSummary]) -> String {
    let name = |id: WorkspaceId| {
        workspaces
            .iter()
            .find(|workspace| workspace.id == id)
            .map_or_else(|| "(gone)".to_owned(), |found| found.name.to_string())
    };
    let mut text = String::new();
    for picked in &report.started {
        let _infallible = writeln!(
            text,
            "started   {}  {}{}",
            visible(&picked.issue.identifier),
            name(picked.workspace),
            ending(picked)
        );
    }
    for left in &report.left_out {
        let why = match &left.reason {
            LeftOutReason::Taken { .. } => "taken".to_owned(),
            LeftOutReason::OverLimit => "over the limit".to_owned(),
            LeftOutReason::NotCreated { failure } => {
                format!(
                    "its Workspace wasn't made: {}",
                    visible(&failure.to_string())
                )
            }
            LeftOutReason::Interrupted => "stopped before it was started".to_owned(),
        };
        let _infallible = writeln!(text, "left out  {}  {why}", visible(&left.issue.identifier));
    }
    if report.more_left_out > 0 {
        let _infallible = writeln!(text, "left out  {} more", report.more_left_out);
    }
    for notice in &report.notices {
        let _infallible = writeln!(text, "skipped   {}", skipped(notice));
    }
    if text.is_empty() {
        text.push_str("No issue was ready.\n");
    }
    text
}

/// What follows a started issue's Workspace when its agent isn't at work.
fn ending(picked: &PickedUp) -> String {
    match &picked.state {
        PickedUpState::Started => String::new(),
        PickedUpState::Starting => "  starting".to_owned(),
        PickedUpState::NotStarted { why } => match why {
            StartProblem::Failed { failure } => format!(
                "  its agent didn't start: {}",
                visible(&failure.to_string())
            ),
            StartProblem::Interrupted => "  stopped before it was started".to_owned(),
        },
    }
}

/// A tracker and why `notice` says it wasn't read whole.
fn skipped(notice: &PickupNotice) -> String {
    let (tracker, why) = match notice {
        PickupNotice::NoScope { tracker } => (tracker, "no scope".to_owned()),
        PickupNotice::NotConnected { tracker } => (tracker, "not connected".to_owned()),
        PickupNotice::Ambiguous { tracker, key } => (
            tracker,
            format!("{} is in more than one organization", visible(key)),
        ),
        PickupNotice::Unread { tracker, .. } => (tracker, "couldn't be read".to_owned()),
        PickupNotice::Truncated { tracker } => (tracker, "the list was cut".to_owned()),
    };
    let tracker = match tracker {
        IssueSource::Kaneo => "Kaneo",
        IssueSource::Linear => "Linear",
        IssueSource::Github => "GitHub",
        IssueSource::Gitlab => "GitLab",
    };
    format!("{tracker:<7}{why}")
}
