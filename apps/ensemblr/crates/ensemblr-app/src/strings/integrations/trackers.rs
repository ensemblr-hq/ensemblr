//! Builder C's words (ADR 0115): the Backlog's and the Workspaces from
//! issues' codes, the Board's issue cards and toolbar, and the new
//! Workspace dialog's Issues tab.

use ensemblr_client::integrations::{IntegrationsFailure, IntegrationsNotice, SourceProblem};
use ensemblr_core::integrations::{TrackerIssue, TrackerKey};

use crate::model::trackers::{Banner, Sort, SourceFacet};

/// What `failure` says.
pub(super) fn failure(failure: &IntegrationsFailure) -> String {
    match failure {
        IntegrationsFailure::NoLinkedIssue => "This Workspace wasn't created from an issue.".to_owned(),
        IntegrationsFailure::IssueNotTaken { .. } => {
            "That repository's [linear] teams don't include this issue's team. Pick another repository, or add the team in .ensemblr/settings.toml.".to_owned()
        }
        other => other.to_string(),
    }
}

/// What `notice` says.
pub(super) fn notice(notice: &IntegrationsNotice) -> String {
    match notice {
        IntegrationsNotice::LinearTeamKeyAmbiguous {
            key, organizations, ..
        } => format!(
            "The team key {key} is used in {}. Name the team by its id in [linear] teams.",
            organizations.join(" and ")
        ),
        other => other.to_string(),
    }
}

/// The toast after a dismissal.
pub(crate) const DISMISSED: &str = "Issue hidden from this computer's Backlog.";

/// The source facet's choices.
pub(crate) const fn source(facet: SourceFacet) -> &'static str {
    match facet {
        SourceFacet::All => "All issues",
        SourceFacet::Linear => "Linear",
        SourceFacet::Github => "GitHub",
    }
}

/// The sort's choices.
pub(crate) const fn sort(sort: Sort) -> &'static str {
    match sort {
        Sort::Priority => "Priority",
        Sort::Updated => "Last updated",
    }
}

/// The Assignee filter with nobody chosen.
pub(crate) const ANYONE: &str = "Anyone";
/// The Assignee filter's signed-in user.
pub(crate) const ME: &str = "Me";
/// The Assignee filter's nobody.
pub(crate) const UNASSIGNED: &str = "Unassigned";
/// The Assignee menu's heading over the people.
pub(crate) const ASSIGNEE: &str = "Assignee";

/// The issue view menu's heading over its sources.
pub(crate) const SOURCE: &str = "Source";

/// The issue view menu's heading over its sorts.
pub(crate) const SORT_BY: &str = "Sort by";
/// Refresh, the toolbar's.
pub(crate) const REFRESH: &str = "Refresh issues";
/// The stamp before the sources answered once.
pub(crate) const NEVER_UPDATED: &str = "Not updated yet";

/// The freshness stamp: "Updated 4 min ago" while every source answers,
/// "Last fetched 4 min ago" once one fails and the rows are the cache's.
pub(crate) fn updated(ago: &str, stale: bool) -> String {
    if stale {
        format!("Last fetched {ago}")
    } else {
        format!("Updated {ago}")
    }
}

/// One banner: the sources folded, and why they couldn't be read.
pub(crate) fn banner(banner: &Banner) -> String {
    let what = match banner.sources.as_slice() {
        [one] => one.clone(),
        many => format!("{} sources", many.len()),
    };
    let why = match banner.problem {
        SourceProblem::GhMissing => "gh isn't installed",
        SourceProblem::GhNotAuthenticated => "gh isn't signed in",
        SourceProblem::GhRateLimited => "GitHub is limiting requests. Try again later",
        SourceProblem::GhFailed => "gh failed. Its log says why",
        SourceProblem::Linear { .. } => "Linear didn't answer",
    };
    format!("{what} couldn't be read: {why}. Showing the last issues fetched.")
}

/// The names a banner folded, for its tooltip.
pub(crate) fn banner_sources(banner: &Banner) -> String {
    banner.sources.join(", ")
}

/// A priority's name, Linear's scale.
pub(crate) const fn priority(priority: u8) -> &'static str {
    match priority {
        1 => "Urgent",
        2 => "High",
        3 => "Medium",
        4 => "Low",
        _ => "No priority",
    }
}

/// The empty Backlog when no tracker is connected.
pub(crate) const NO_TRACKERS: &str =
    "No issues yet. Connect Linear in Settings, or add a GitHub repository.";

/// Where a card's issue comes from: its tracker, then its Linear project,
/// else its team's key, or its GitHub repository's name, short enough to
/// stay whole on a narrow card.
pub(crate) fn origin(issue: &TrackerIssue) -> String {
    let (tracker, place) = match &issue.key {
        TrackerKey::Linear { .. } => (
            source(SourceFacet::Linear),
            issue
                .project_name
                .as_deref()
                .or_else(|| issue.team.as_ref().map(|team| team.key.as_str())),
        ),
        TrackerKey::Github { repo, .. } => (
            source(SourceFacet::Github),
            Some(
                repo.rsplit_once('/')
                    .map_or(repo.as_str(), |(_, name)| name),
            ),
        ),
    };
    place.map_or_else(
        || tracker.to_owned(),
        |place| format!("{tracker} \u{b7} {place}"),
    )
}

/// The card menu's.
pub(crate) const OPEN_IN_LINEAR: &str = "Open in Linear";
/// The card menu's.
pub(crate) const OPEN_IN_GITHUB: &str = "Open in GitHub";
/// The card menu's.
pub(crate) const CREATE_WORKSPACE: &str = "Create Workspace from Issue…";
/// The card menu's.
pub(crate) const DISMISS: &str = "Dismiss from Backlog";
/// A card waiting for its Workspace.
pub(crate) const CREATING: &str = "Creating Workspace…";

/// The repository choice's title.
pub(crate) const CHOOSE_REPOSITORY: &str = "Which repository is this for?";

/// The Issues dialog's title.
pub(crate) const PICKER_TITLE: &str = "New Workspace from issue";
/// Its search field's placeholder.
pub(crate) const PICKER_SEARCH: &str = "Search issues";
/// Its repository picker's label.
pub(crate) const PICKER_REPOSITORY: &str = "Repository";
/// Its button.
pub(crate) const PICKER_CREATE: &str = "Create Workspace";
/// Its cancel button.
pub(crate) const PICKER_CANCEL: &str = "Cancel";
/// Its list with nothing in it.
pub(crate) const PICKER_EMPTY: &str = "No open issues for this repository.";
/// Its list when the search matches nothing.
pub(crate) const PICKER_NO_MATCH: &str = "No issues match.";
/// Its list with no Project yet.
pub(crate) const PICKER_NO_PROJECT: &str = "Open a Project first.";

/// How many issues the picker lists.
pub(crate) fn picker_count(count: usize) -> String {
    match count {
        1 => "1 issue".to_owned(),
        _ => format!("{count} issues"),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::SourceProblem;
    use ensemblr_core::integrations::TrackerKey;

    use super::{banner, origin, priority};
    use crate::model::trackers::Banner;

    #[test]
    fn a_banner_names_one_source_and_counts_several() {
        let one = Banner {
            problem: SourceProblem::GhNotAuthenticated,
            sources: vec!["o/r".to_owned()],
        };
        assert_eq!(
            banner(&one),
            "o/r couldn't be read: gh isn't signed in. Showing the last issues fetched."
        );
        let three = Banner {
            sources: vec!["a".to_owned(), "b".to_owned(), "c".to_owned()],
            ..one
        };
        assert!(banner(&three).starts_with("3 sources couldn't be read"));
        assert_eq!(priority(1), "Urgent");
        assert_eq!(priority(0), "No priority");
    }

    #[test]
    fn a_card_names_its_tracker_and_the_linear_project_or_team_or_github_repository_name() {
        let mut issue = crate::ui::create_from::testing::long_backlog().remove(0);
        assert_eq!(origin(&issue), "Linear \u{b7} Long Lane Website");
        issue.project_name = None;
        assert_eq!(origin(&issue), "Linear \u{b7} AA");
        issue.team = None;
        assert_eq!(origin(&issue), "Linear");
        issue.key = TrackerKey::Github {
            repo: "ensemblr-hq/ensemblr".to_owned(),
            number: 42,
        };
        assert_eq!(origin(&issue), "GitHub \u{b7} ensemblr");
    }
}
