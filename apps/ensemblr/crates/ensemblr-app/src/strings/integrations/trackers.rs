//! Builder C's words (ADR 0115): the Backlog's and the Workspaces from
//! issues' codes, the Board's issue cards and toolbar, and the new
//! Workspace dialog's Issues tab.

use ensemblr_client::integrations::{IntegrationsFailure, IntegrationsNotice, SourceProblem};
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueSource, TrackerIssue, TrackerKey};

use crate::model::trackers::{Banner, Sort, SourceFacet};
use crate::strings::forge::forge_arg;
use crate::strings::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// What `failure` says.
pub(super) fn failure(failure: &IntegrationsFailure) -> String {
    if let Some(said) = super::forge_issues::failure(failure) {
        return said;
    }
    match failure {
        IntegrationsFailure::NoLinkedIssue => {
            tr("integrations-trackers-failure-no-linked-issue").to_owned()
        }
        IntegrationsFailure::IssueNotTaken { .. } => {
            tr("integrations-trackers-failure-issue-not-taken").to_owned()
        }
        IntegrationsFailure::IssueLinksUnreadable => {
            tr("integrations-trackers-failure-issue-links-unreadable").to_owned()
        }
        IntegrationsFailure::IssueLinksFileUnread { path } => match path.strip_prefix("$.") {
            Some(key) => tr_with(
                "integrations-trackers-failure-issue-links-file-unread",
                &[("key", key.into())],
            ),
            None => tr("integrations-trackers-failure-issue-links-file-unparseable").to_owned(),
        },
        other => other.to_string(),
    }
}

/// Returns `names` as one phrase in the app's language: "a", "a and b",
/// "a, b and c".
fn joined(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => tr_with(
            "integrations-list-and",
            &[
                ("rest", rest.join(tr("integrations-list-comma")).into()),
                ("last", last.as_str().into()),
            ],
        ),
    }
}

/// What `notice` says.
pub(super) fn notice(notice: &IntegrationsNotice) -> String {
    match notice {
        IntegrationsNotice::LinearTeamKeyAmbiguous {
            key, organizations, ..
        } => tr_with(
            "integrations-trackers-notice-team-key-ambiguous",
            &[
                ("key", key.into()),
                ("organizations", joined(organizations).into()),
            ],
        ),
        other => other.to_string(),
    }
}

/// The chip of a linked issue from a tracker the app has no name for.
pub(crate) const LINKED_ISSUE_LABEL: Msg = msg("integrations-trackers-linked-issue-label");

/// The toast after a dismissal.
pub(crate) const DISMISSED: Msg = msg("integrations-trackers-dismissed");

/// The source facet's choices.
pub(crate) fn source(facet: SourceFacet) -> &'static str {
    match facet {
        SourceFacet::All => tr("integrations-trackers-source-all"),
        SourceFacet::Linear => tr("integrations-trackers-source-linear"),
        SourceFacet::Kaneo => tr("integrations-trackers-source-kaneo"),
        SourceFacet::Github => tr("integrations-trackers-source-github"),
        SourceFacet::Gitlab => tr("integrations-trackers-source-gitlab"),
    }
}

/// The sort's choices.
pub(crate) fn sort(sort: Sort) -> &'static str {
    match sort {
        Sort::Priority => tr("integrations-trackers-sort-priority"),
        Sort::Updated => tr("integrations-trackers-sort-updated"),
    }
}

/// The Assignee filter with nobody chosen.
pub(crate) const ANYONE: Msg = msg("integrations-trackers-anyone");
/// The Assignee filter's signed-in user.
pub(crate) const ME: Msg = msg("integrations-trackers-me");
/// The Assignee filter's nobody.
pub(crate) const UNASSIGNED: Msg = msg("integrations-trackers-unassigned");
/// The Assignee menu's heading over the people.
pub(crate) const ASSIGNEE: Msg = msg("integrations-trackers-assignee");

/// The issue view menu's heading over its sources.
pub(crate) const SOURCE: Msg = msg("integrations-trackers-source");

/// The issue view menu's heading over its sorts.
pub(crate) const SORT_BY: Msg = msg("integrations-trackers-sort-by");
/// Refresh, the toolbar's.
pub(crate) const REFRESH: Msg = msg("integrations-trackers-refresh");

/// Refresh's tooltip with `stamp`, when the issues were last refreshed.
pub(crate) fn refresh_stamped(stamp: &str) -> String {
    tr_with(
        "integrations-trackers-refresh-stamped",
        &[("stamp", stamp.into())],
    )
}
/// The stamp before the sources answered once.
pub(crate) const NEVER_UPDATED: Msg = msg("integrations-trackers-never-updated");

/// The freshness stamp: "Updated 4 min ago" while every source answers,
/// "Last fetched 4 min ago" once one fails and the rows are the cache's.
pub(crate) fn updated(ago: &str, stale: bool) -> String {
    if stale {
        tr_with(
            "integrations-trackers-updated-stale",
            &[("ago", ago.into())],
        )
    } else {
        tr_with(
            "integrations-trackers-updated-fresh",
            &[("ago", ago.into())],
        )
    }
}

/// One banner: the sources folded, and why they couldn't be read.
pub(crate) fn banner(banner: &Banner) -> String {
    let many = tr_with(
        "integrations-trackers-banner-sources",
        &[("count", banner.sources.len().into())],
    );
    banner_of(banner, many)
}

/// Returns [`banner`] with `many` as the words for its sources when it folds
/// several; one source is named.
pub(crate) fn banner_of(banner: &Banner, many: String) -> String {
    let what = match banner.sources.as_slice() {
        [one] => one.clone(),
        _ => many,
    };
    let with = |forge| [("what", what.clone().into()), forge_arg(Some(forge))];
    match banner.problem {
        SourceProblem::GhMissing => tr_with(
            "integrations-trackers-banner-forge-missing",
            &with(Forge::Github),
        ),
        SourceProblem::GlabMissing => tr_with(
            "integrations-trackers-banner-forge-missing",
            &with(Forge::Gitlab),
        ),
        SourceProblem::GhNotAuthenticated => tr_with(
            "integrations-trackers-banner-forge-not-authenticated",
            &with(Forge::Github),
        ),
        SourceProblem::GlabNotAuthenticated { .. } => tr_with(
            "integrations-trackers-banner-forge-not-authenticated",
            &with(Forge::Gitlab),
        ),
        SourceProblem::GhRateLimited => tr_with(
            "integrations-trackers-banner-forge-rate-limited",
            &with(Forge::Github),
        ),
        SourceProblem::GlabRateLimited => tr_with(
            "integrations-trackers-banner-forge-rate-limited",
            &with(Forge::Gitlab),
        ),
        SourceProblem::GhFailed => tr_with(
            "integrations-trackers-banner-forge-failed",
            &with(Forge::Github),
        ),
        SourceProblem::GlabFailed => tr_with(
            "integrations-trackers-banner-forge-failed",
            &with(Forge::Gitlab),
        ),
        SourceProblem::Kaneo { kaneo } => super::kaneo::problem(kaneo).to_owned(),
        SourceProblem::Linear { .. } => tr_with(
            "integrations-trackers-banner-linear",
            &[("what", what.into())],
        ),
    }
}

/// The browser action for a Kaneo issue.
pub(crate) const OPEN_IN_KANEO: Msg = msg("integrations-trackers-open-in-kaneo");

/// The names a banner folded, for its tooltip.
pub(crate) fn banner_sources(banner: &Banner) -> String {
    banner.sources.join(", ")
}

/// A priority's name, Linear's scale.
pub(crate) fn priority(priority: u8) -> &'static str {
    match priority {
        1 => tr("integrations-trackers-priority-urgent"),
        2 => tr("integrations-trackers-priority-high"),
        3 => tr("integrations-trackers-priority-medium"),
        4 => tr("integrations-trackers-priority-low"),
        _ => tr("integrations-trackers-priority-no-priority"),
    }
}

/// The empty Backlog when no tracker is connected.
pub(crate) const NO_TRACKERS: Msg = msg("integrations-trackers-no-trackers");

/// Where a card's issue comes from: its tracker, then its Linear project,
/// else its team's key, or its GitHub repository's name, short enough to
/// stay whole on a narrow card.
pub(crate) fn origin(issue: &TrackerIssue) -> String {
    let (tracker, place) = match &issue.key {
        TrackerKey::Kaneo { .. } => (source(SourceFacet::Kaneo), issue.project_name.as_deref()),
        TrackerKey::Linear { .. } => (
            source(SourceFacet::Linear),
            issue
                .project_name
                .as_deref()
                .or_else(|| issue.container.as_ref().map(|team| team.key.as_str())),
        ),
        TrackerKey::Github { repo, .. } => (
            source(SourceFacet::Github),
            Some(
                repo.rsplit_once('/')
                    .map_or(repo.as_str(), |(_, name)| name),
            ),
        ),
        TrackerKey::Gitlab { repo, .. } => (
            source(SourceFacet::Gitlab),
            Some(
                repo.rsplit_once('/')
                    .map_or(repo.as_str(), |(_, name)| name),
            ),
        ),
    };
    place.map_or_else(
        || tracker.to_owned(),
        |place| {
            tr_with(
                "integrations-trackers-origin",
                &[("tracker", tracker.into()), ("place", place.into())],
            )
        },
    )
}

/// The card menu's.
pub(crate) const OPEN_IN_LINEAR: Msg = msg("integrations-trackers-open-in-linear");
/// Returns the browser action for `source`, keeping Linear and Kaneo account actions separate from forges.
pub(crate) fn open_in_forge(source: IssueSource) -> String {
    let forge = match source {
        IssueSource::Gitlab => Forge::Gitlab,
        IssueSource::Github => Forge::Github,
        IssueSource::Linear => return OPEN_IN_LINEAR.to_string(),
        IssueSource::Kaneo => return OPEN_IN_KANEO.to_string(),
    };
    tr_with(
        "integrations-trackers-open-in-forge",
        &[forge_arg(Some(forge))],
    )
}
/// The card menu's.
pub(crate) const CREATE_WORKSPACE: Msg = msg("integrations-trackers-create-workspace");
/// The card menu's.
pub(crate) const DISMISS: Msg = msg("integrations-trackers-dismiss");
/// How to start work on a Board issue.
pub(crate) const ISSUE_CARD_TIP: Msg = msg("integrations-trackers-issue-card-tip");
/// A card waiting for its Workspace.
pub(crate) const CREATING: Msg = msg("integrations-trackers-creating");

/// The repository choice's title.
pub(crate) const CHOOSE_REPOSITORY: Msg = msg("integrations-trackers-choose-repository");

/// The Issues dialog's title.
pub(crate) const PICKER_TITLE: Msg = msg("integrations-trackers-picker-title");
/// Its button.
pub(crate) const PICKER_CREATE: Msg = msg("integrations-trackers-picker-create");
/// Its cancel button.
pub(crate) const PICKER_CANCEL: Msg = msg("integrations-trackers-picker-cancel");
/// Its list with nothing in it.
pub(crate) const PICKER_EMPTY: Msg = msg("integrations-trackers-picker-empty");
/// Its list when the search matches nothing.
pub(crate) const PICKER_NO_MATCH: Msg = msg("integrations-trackers-picker-no-match");
/// Its list with no Project yet.
pub(crate) const PICKER_NO_PROJECT: Msg = msg("integrations-trackers-picker-no-project");

/// Why no Workspace was made on `machine`: it isn't signed in to the issue's
/// account.
pub(crate) fn issue_not_signed_in(machine: &str) -> String {
    tr_with(
        "integrations-trackers-issue-not-signed-in",
        &[("machine", machine.into())],
    )
}

/// How many issues the picker lists.
pub(crate) fn picker_count(count: usize) -> String {
    tr_with(
        "integrations-trackers-picker-count",
        &[("count", count.into())],
    )
}

/// The Kaneo column label.
pub(crate) const KANEO_COLUMN: Msg = msg("integrations-trackers-kaneo-column");
/// The issue's label list.
pub(crate) const KANEO_LABELS: Msg = msg("integrations-trackers-kaneo-labels");

/// The due date property of a Kaneo issue.
pub(crate) const KANEO_DUE: Msg = msg("integrations-trackers-kaneo-due");
/// A Kaneo issue without a due date.
pub(crate) const KANEO_NO_DUE: Msg = msg("integrations-trackers-kaneo-no-due");

#[cfg(test)]
mod tests {
    /// Verifies account Trackers retain their own browser actions instead of a forge fallback.
    #[test]
    fn account_tracker_browser_actions_do_not_resolve_to_a_forge() {
        use ensemblr_core::integrations::IssueSource;
        assert_eq!(
            super::open_in_forge(IssueSource::Kaneo),
            super::OPEN_IN_KANEO.to_string()
        );
        assert_eq!(
            super::open_in_forge(IssueSource::Linear),
            super::OPEN_IN_LINEAR.to_string()
        );
        assert_eq!(super::open_in_forge(IssueSource::Github), "Open in GitHub");
        assert_eq!(super::open_in_forge(IssueSource::Gitlab), "Open in GitLab");
    }

    /// Verifies every empty-Backlog translation offers both Tracker accounts and both forges.
    #[test]
    fn empty_backlog_names_both_tracker_accounts_in_every_language() {
        for locale in [
            "de", "el", "en", "es", "fr", "it", "ja", "ko", "ru", "zh-Hans", "zh-Hant",
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("locales")
                .join(locale)
                .join("integrations-trackers.ftl");
            let catalogue = std::fs::read_to_string(path).unwrap();
            let message = catalogue
                .lines()
                .find(|line| line.starts_with("integrations-trackers-no-trackers ="))
                .unwrap();
            for name in ["Linear", "Kaneo", "GitHub", "GitLab"] {
                assert!(message.contains(name), "{locale} omits {name}: {message}");
            }
        }
    }

    use ensemblr_client::integrations::SourceProblem;
    use ensemblr_core::integrations::TrackerKey;

    use super::{banner, notice, origin, priority};
    use crate::model::trackers::Banner;

    #[test]
    fn a_shared_team_key_lists_its_organizations_as_a_sentence_does() {
        let said = notice(
            &ensemblr_client::integrations::IntegrationsNotice::LinearTeamKeyAmbiguous {
                project: ensemblr_core::ProjectId::from_uuid(uuid::Uuid::from_u128(1)),
                key: "ENG".to_owned(),
                organizations: vec!["Acme".to_owned(), "Globex".to_owned(), "Initech".to_owned()],
            },
        );
        assert!(said.contains("Acme, Globex and Initech"), "{said}");
    }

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

    /// Checks Tracker row labels; takes no inputs and returns nothing.
    #[test]
    fn a_card_names_its_tracker_and_the_linear_project_or_team_or_github_repository_name() {
        let mut issue = crate::ui::create_from::testing::long_backlog().remove(0);
        assert_eq!(origin(&issue), "Linear \u{b7} Website relaunch");
        issue.project_name = None;
        assert_eq!(origin(&issue), "Linear \u{b7} AC");
        issue.container = None;
        assert_eq!(origin(&issue), "Linear");
        issue.key = TrackerKey::Github {
            repo: "ensemblr-hq/ensemblr".to_owned(),
            number: 42,
        };
        assert_eq!(origin(&issue), "GitHub \u{b7} ensemblr");
    }
}
