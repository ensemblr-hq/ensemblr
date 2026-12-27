//! What the CLI prints of an issue pickup (ADR 0275): its scope before it is
//! turned on, and the record of a run.

use std::fmt::Write as _;

use ensemblr_client::{
    LeftOutReason, PickedUp, PickedUpState, PickupLinks, PickupNotice, PickupReport,
    PickupRepository, StartProblem, WorkspaceSummary,
};
use ensemblr_core::integrations::{LinkKind, LinkTracker};
use ensemblr_core::{Lifecycle, WorkspaceId};

use crate::render::visible;

/// What a pickup takes issues from, a line each: every one of the Issue `links` in
/// effect with the teams that narrow it, and the forge `repository` the daemon
/// reads. A tracker linked to nothing says so.
pub(super) fn scope_lines(
    links: &[PickupLinks],
    repository: Option<&PickupRepository>,
) -> Vec<String> {
    let repository = repository.and_then(|repository| match repository {
        PickupRepository::Read { name } => name.as_deref().map(visible),
        PickupRepository::Unknown { why } => Some(skipped(why)),
    });
    links
        .iter()
        .flat_map(tracker_lines)
        .chain(repository)
        .collect()
}

/// The lines of one tracker's `links`.
fn tracker_lines(links: &PickupLinks) -> Vec<String> {
    let tracker = match links.tracker {
        LinkTracker::Linear => "Linear",
        LinkTracker::Kaneo => "Kaneo",
    };
    let picked = if links.picked {
        ", picked in the app"
    } else {
        ""
    };
    match links.rows.as_deref() {
        None => vec![format!(
            "{tracker}: no issues, the links picked in the app can't be read"
        )],
        Some([]) => vec![format!("{tracker}: no issues{picked}")],
        Some(rows) => rows
            .iter()
            .map(|row| {
                let kind = match (links.tracker, row.kind) {
                    (LinkTracker::Linear, LinkKind::Container) => "team",
                    (LinkTracker::Linear, LinkKind::Project) | (LinkTracker::Kaneo, _) => "project",
                };
                let name = visible(row.name.as_deref().unwrap_or(&row.id));
                let only = if row.teams.is_empty() {
                    String::new()
                } else {
                    format!(", only {}", visible(&row.teams.join(", ")))
                };
                format!("{tracker} {kind} {name}{only}{picked}")
            })
            .collect(),
    }
}

/// How a record names the Workspace `name`: an archived one says so.
fn named(name: &str, lifecycle: Lifecycle) -> String {
    match lifecycle {
        Lifecycle::Live => name.to_owned(),
        Lifecycle::Archived => format!("{name} (archived)"),
    }
}

/// A run's record: a line per issue started or left out, and per tracker that
/// couldn't be asked. `workspaces` names the Workspaces that are still there,
/// archived ones included.
pub(super) fn record(report: &PickupReport, workspaces: &[WorkspaceSummary]) -> String {
    let name = |id: WorkspaceId| {
        workspaces
            .iter()
            .find(|workspace| workspace.id == id)
            .map_or_else(
                || "(gone)".to_owned(),
                |found| named(found.name.as_str(), found.lifecycle),
            )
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
pub(super) fn skipped(notice: &PickupNotice) -> String {
    let (tracker, why) = match notice {
        PickupNotice::ForgeUnknown => {
            return "Couldn't identify the repository's forge. If you only use Linear or Kaneo, \
                    set git.forge = \"none\"."
                .to_owned();
        }
        PickupNotice::RepositoryChanged { approved, now } => {
            let named = |name: &Option<String>| {
                name.as_deref()
                    .map_or_else(|| "no repository".to_owned(), visible)
            };
            return format!(
                "The repository changed from {} to {}. Turn it on again.",
                named(approved),
                named(now)
            );
        }
        PickupNotice::UnknownMarker { marker, trackers } => {
            let trackers: Vec<&str> = trackers.iter().map(|tracker| tracker.name()).collect();
            return format!(
                "No status or label called {} ({}).",
                visible(marker),
                trackers.join(", ")
            );
        }
        PickupNotice::UnknownLink { tracker, name } => (
            tracker,
            format!("no connected account has {}", visible(name)),
        ),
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
    use ensemblr_client::integrations::{LinkRow, LinkState};

    use super::*;

    #[test]
    fn an_archived_workspace_is_named_as_archived() {
        assert_eq!(named("triage", Lifecycle::Live), "triage");
        assert_eq!(named("triage", Lifecycle::Archived), "triage (archived)");
    }

    #[test]
    fn each_link_is_named_with_the_teams_that_narrow_it() {
        let row = |kind, name: Option<&str>, teams: &[&str]| LinkRow {
            kind,
            id: "id-1".to_owned(),
            name: name.map(str::to_owned),
            key: String::new(),
            teams: teams.iter().map(|team| (*team).to_owned()).collect(),
            organizations: Vec::new(),
            state: LinkState::Found,
        };
        let links = |tracker, picked, rows| PickupLinks {
            tracker,
            picked,
            rows,
        };
        let linear = vec![
            row(LinkKind::Container, Some("Platform"), &[]),
            row(LinkKind::Project, Some("Website"), &["ENG", "OPS"]),
            row(LinkKind::Project, None, &[]),
        ];
        let listed = [
            links(LinkTracker::Linear, false, Some(linear)),
            links(LinkTracker::Kaneo, true, Some(Vec::new())),
        ];
        assert_eq!(
            scope_lines(&listed, None),
            [
                "Linear team Platform",
                "Linear project Website, only ENG, OPS",
                "Linear project id-1",
                "Kaneo: no issues, picked in the app",
            ]
        );
        assert_eq!(
            scope_lines(&[links(LinkTracker::Kaneo, true, None)], None),
            ["Kaneo: no issues, the links picked in the app can't be read"]
        );
    }

    #[test]
    fn the_scope_ends_with_the_repository_the_daemon_reads() {
        let read = |name: Option<&str>| PickupRepository::Read {
            name: name.map(str::to_owned),
        };
        let lines = |repository| scope_lines(&[], Some(&repository));
        assert_eq!(
            lines(read(Some("github.com/up/stream"))),
            ["github.com/up/stream"]
        );
        assert_eq!(lines(read(None)), Vec::<String>::new());
        let why = PickupNotice::ForgeUnknown;
        assert_eq!(
            lines(PickupRepository::Unknown { why: why.clone() }),
            [skipped(&why)]
        );
        let moved = PickupNotice::RepositoryChanged {
            approved: Some("github.com/a/b".to_owned()),
            now: None,
        };
        assert_eq!(
            skipped(&moved),
            "The repository changed from github.com/a/b to no repository. Turn it on again."
        );
    }
}
