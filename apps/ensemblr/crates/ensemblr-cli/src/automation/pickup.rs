//! What the CLI prints of an issue pickup (ADR 0275): its scope before it is
//! turned on, and the record of a run.

use std::fmt::Write as _;

use ensemblr_client::{
    ForgeInfo, LeftOutReason, PickedUp, PickedUpState, PickupNotice, PickupReport, PickupStatus,
    StartProblem, WorkspaceSummary,
};
use ensemblr_core::WorkspaceId;
use ensemblr_core::integrations::{LinkTracker, PickedLinks};

use crate::render::visible;

/// The containers `status` takes issues from and the repository `forge` is, on
/// one line; `None` when there is neither. For a tracker the user `picked` links
/// for in the app, those stand in place of the file's names.
pub(super) fn scope_line(
    status: &PickupStatus,
    picked: &[PickedLinks],
    forge: Option<&ForgeInfo>,
) -> Option<String> {
    let scope = &status.scope;
    let lists = [
        (LinkTracker::Linear, "Linear teams", &scope.linear_teams),
        (
            LinkTracker::Linear,
            "Linear projects",
            &scope.linear_projects,
        ),
        (LinkTracker::Kaneo, "Kaneo projects", &scope.kaneo_projects),
    ];
    let counts = |tracker| picked.iter().any(|picked| picked.tracker == tracker);
    let links = picked.iter().map(|picked| {
        let name = match picked.tracker {
            LinkTracker::Linear => "Linear",
            LinkTracker::Kaneo => "Kaneo",
        };
        let links = picked.links.as_deref().map(|links| {
            let names = links.iter().map(|link| match link.name.as_str() {
                "" => link.id.as_str(),
                name => name,
            });
            names.collect::<Vec<_>>().join(", ")
        });
        let links = match links.as_deref() {
            None => "that can't be read".to_owned(),
            Some("") => "none".to_owned(),
            Some(names) => visible(names),
        };
        format!("{name} links picked in the app: {links}")
    });
    let parts: Vec<String> = lists
        .into_iter()
        .filter(|(tracker, _, names)| !names.is_empty() && !counts(*tracker))
        .map(|(_, label, names)| format!("{label} {}", visible(&names.join(", "))))
        .chain(links)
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

/// What `notice` says wasn't read whole, and why.
fn skipped(notice: &PickupNotice) -> String {
    let (tracker, why) = match notice {
        PickupNotice::ForgeUnknown => {
            return "Couldn't identify the repository's forge. If you only use Linear or Kaneo, \
                    set git.forge = \"none\"."
                .to_owned();
        }
        PickupNotice::NoScope { tracker } => (tracker, "no scope".to_owned()),
        PickupNotice::LinksUnreadable { tracker } => (
            tracker,
            "the links picked in the app can't be read".to_owned(),
        ),
        PickupNotice::NotConnected { tracker } => (tracker, "not connected".to_owned()),
        PickupNotice::Ambiguous { tracker, key } => (
            tracker,
            format!("{} is in more than one organization", visible(key)),
        ),
        PickupNotice::Unread { tracker, .. } => (tracker, "couldn't be read".to_owned()),
        PickupNotice::Truncated { tracker } => (tracker, "the list was cut".to_owned()),
    };
    format!("{:<7}{why}", tracker.name())
}

#[cfg(test)]
mod tests {
    use ensemblr_client::PickupStatus;
    use ensemblr_core::automation::pickup::{PickupLimit, PickupScope};
    use ensemblr_core::integrations::file_links;

    use super::*;

    #[test]
    fn picked_links_stand_in_place_of_what_the_file_names_for_their_tracker() {
        let status = PickupStatus {
            scope: PickupScope {
                linear_teams: vec!["WEB".to_owned()],
                linear_projects: vec!["Website".to_owned()],
                kaneo_projects: vec!["OPS".to_owned()],
            },
            limit: PickupLimit::DEFAULT,
            notices: Vec::new(),
        };
        assert_eq!(
            scope_line(&status, &[], None).as_deref(),
            Some("Linear teams WEB; Linear projects Website; Kaneo projects OPS")
        );
        let linear = PickedLinks {
            tracker: LinkTracker::Linear,
            links: Some(file_links(&["API".to_owned(), "WEB".to_owned()])),
        };
        let none = PickedLinks {
            links: Some(Vec::new()),
            ..linear.clone()
        };
        assert_eq!(
            scope_line(&status, &[linear], None).as_deref(),
            Some("Kaneo projects OPS; Linear links picked in the app: API, WEB")
        );
        assert_eq!(
            scope_line(&status, &[none], None).as_deref(),
            Some("Kaneo projects OPS; Linear links picked in the app: none")
        );
    }
}
