//! What issue pickup asks a Project's trackers for, and what they answer:
//! the open issues that carry the ready marker and belong to the Project
//! (ADR 0275). Every answer is read from the tracker itself, never from the
//! Backlog's cache.

use ensemblr_core::fleet::automations::TakesFrom;
use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::sync::Arc;

use ensemblr_core::automation::pickup::marks;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueSource, LinearAccountId, LinkTracker, TrackerAccountRef};
use ensemblr_core::{Source, Tracker};
use ensemblr_protocol::{PickupNotice, SourceProblem};

use super::github::{self, GhIssue};
use super::gitlab;
use super::source::Reading;
use crate::integrations::links::Links;
use crate::integrations::tracker::{TrackerAccounts as _, TrackerRegistry};
use crate::integrations::{kaneo, linear};
use crate::shared::Shared;

/// The most issues one tracker is read for, over all its accounts, projects
/// and labels, before its list is said to be cut.
pub(crate) const MOST: usize = 1000;

/// What pickup asks a tracker.
pub(crate) struct Ask<'a> {
    /// The ready marker: a workflow status's or a label's name.
    pub(crate) marker: &'a str,
    /// The Project's Issue links in effect: the user's pick, else what its
    /// verified settings name.
    pub(crate) links: &'a Links,
}

/// What the trackers answered.
#[derive(Default)]
pub(crate) struct Ready {
    /// Resolved issue domains, including searches that found no ready issue.
    pub(crate) sources: BTreeSet<TakesFrom>,
    /// The ready issues that belong to the Project.
    pub(crate) issues: Vec<ReadyIssue>,
    /// What was skipped, cut or unread.
    pub(crate) notices: Vec<PickupNotice>,
    /// What each tracker that was searched says of the ready marker.
    pub(crate) searched: Vec<Searched>,
}

/// What a searched tracker says of the ready marker, or how to ask it. It is
/// asked only when the whole search found nothing (ADR 0280).
pub(crate) enum Searched {
    /// It told while it was searched whether it has the marker.
    Told(IssueSource, bool),
    /// The GitHub repository, whose labels say it.
    Github(String),
    /// What each Linear account's links take from: the statuses of those teams
    /// say it.
    Linear(Vec<(LinearAccountId, Vec<String>)>),
    /// It couldn't be searched, so it may have the marker.
    Unsearched,
}

/// One ready issue. It has no `Debug`, so its title reaches no log.
pub(crate) struct ReadyIssue {
    /// The `Source::Issue` a Workspace made from it records.
    pub(crate) source: Source,
    /// `ENG-1` or `#42`.
    pub(crate) identifier: String,
    /// 1 (urgent) to 4 (low); 0 for none.
    pub(crate) priority: u8,
    /// When it last changed, RFC 3339.
    pub(crate) updated_at: String,
}

impl Ready {
    /// An answer of `notice` alone, or of nothing. A tracker left unsearched
    /// for another reason than a missing scope may have the ready marker.
    pub(crate) fn unasked(notice: Option<PickupNotice>) -> Self {
        let unsearched = !matches!(notice, None | Some(PickupNotice::NoScope { .. }));
        Self {
            sources: BTreeSet::new(),
            issues: Vec::new(),
            notices: notice.into_iter().collect(),
            searched: unsearched
                .then_some(Searched::Unsearched)
                .into_iter()
                .collect(),
        }
    }

    /// Adds what `other` found.
    pub(crate) fn merge(&mut self, other: Self) {
        self.sources.extend(other.sources);
        self.issues.extend(other.issues);
        self.notices.extend(other.notices);
        self.searched.extend(other.searched);
    }
}

/// The notice `tracker` earns when it isn't asked: a `connected` account and
/// `links` that name nothing there or can't be read, or links and no account. A
/// person reads every issue an empty list shows on the Backlog; pickup would
/// start an agent on each, in every repository that names none (ADR 0275).
/// A repository that uses only the other tracker isn't told that it names
/// nothing on this one (ADR 0282).
pub(crate) fn notice(tracker: LinkTracker, connected: bool, links: &Links) -> Option<PickupNotice> {
    let (named, other) = match tracker {
        LinkTracker::Linear => (&links.linear, LinkTracker::Kaneo),
        LinkTracker::Kaneo => (&links.kaneo, LinkTracker::Linear),
    };
    let missed = links.uses(tracker) || !links.uses(other);
    let tracker = match tracker {
        LinkTracker::Linear => IssueSource::Linear,
        LinkTracker::Kaneo => IssueSource::Kaneo,
    };
    match (connected, named.as_deref()) {
        (true, None) => Some(PickupNotice::LinksUnreadable { tracker }),
        (true, Some([])) if missed => Some(PickupNotice::NoScope { tracker }),
        (false, Some([_, ..])) => Some(PickupNotice::NotConnected { tracker }),
        _ => None,
    }
}

/// The notices Linear and Kaneo earn now for `links`, without asking them.
pub(crate) fn unasked(shared: &Shared, links: &Links) -> Vec<PickupNotice> {
    let accounts = TrackerRegistry.accounts(shared);
    let linear = accounts
        .iter()
        .any(|info| matches!(info.account, TrackerAccountRef::Linear(_)));
    let kaneo = accounts
        .iter()
        .any(|info| matches!(info.account, TrackerAccountRef::Kaneo(_)));
    [
        notice(LinkTracker::Linear, linear, links),
        notice(LinkTracker::Kaneo, kaneo, links),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Asks `project`'s forge, then Linear and Kaneo, for the open issues that
/// carry `marker`. A tracker that can't be read leaves a notice and stops no
/// other. With no issue at all, it is asked whether the marker exists.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `root` - the Project's checkout.
/// * `reading` - the repository on its forge, as
///   [`reading`](super::source::reading) answered from the verified settings.
/// * `links` - the Issue links the user approved.
/// * `marker` - the ready marker.
pub(crate) async fn find(
    shared: &Arc<Shared>,
    root: &Path,
    reading: Result<Option<Reading>, PickupNotice>,
    links: &Links,
    marker: &str,
) -> Ready {
    let ask = Ask { marker, links };
    let mut found = forge(shared, root, reading, marker).await;
    found.merge(TrackerRegistry.ready(shared, &ask).await);
    found
        .sources
        .extend(found.issues.iter().filter_map(|issue| {
            let Source::Issue { tracker, url, .. } = &issue.source else {
                return None;
            };
            matches!(tracker, Tracker::Github { .. } | Tracker::Gitlab { .. })
                .then(|| crate::automation::pickup::takes::issue_source(tracker, url))
                .flatten()
        }));
    let mut pages = HashSet::new();
    found.issues.retain(|issue| match &issue.source {
        Source::Issue { url, .. } => pages.insert(url.clone()),
        _ => false,
    });
    if found.issues.is_empty() {
        let searched = std::mem::take(&mut found.searched);
        let missing = missing_marker(shared, root, searched, marker).await;
        found.notices.extend(missing);
    }
    found
}

/// Resolves linked domains for `shared`, `reading` and `links` without searching issues.
pub(crate) async fn domains(
    shared: &Arc<Shared>,
    reading: Result<Option<Reading>, PickupNotice>,
    links: &Links,
) -> Ready {
    let mut found = match reading {
        Ok(Some(reading)) => Ready {
            sources: BTreeSet::from([TakesFrom::Forge {
                repository: reading.name().to_lowercase(),
            }]),
            ..Ready::default()
        },
        Ok(None) => Ready::default(),
        Err(notice) => Ready::unasked(Some(notice)),
    };
    let ask = Ask { marker: "", links };
    found.merge(linear::ready::domains(shared, &ask).await);
    found.merge(kaneo::ready::domains(shared, &ask).await);
    found
}

/// The notice for a `marker` that no `searched` tracker has; `None` once one
/// has it or can't tell, or none was searched.
async fn missing_marker(
    shared: &Arc<Shared>,
    root: &Path,
    searched: Vec<Searched>,
    marker: &str,
) -> Option<PickupNotice> {
    let known = |one: &Searched| matches!(one, Searched::Unsearched | Searched::Told(_, true));
    if searched.iter().any(known) {
        return None;
    }
    let mut trackers = Vec::new();
    for one in searched {
        let (tracker, has) = match one {
            Searched::Told(tracker, has) => (tracker, Some(has)),
            Searched::Github(repo) => (
                IssueSource::Github,
                github::has_label(shared, root, &repo, marker).await,
            ),
            Searched::Linear(teams) => (
                IssueSource::Linear,
                linear::has_status(shared, &teams, marker).await,
            ),
            Searched::Unsearched => return None,
        };
        if has != Some(false) {
            return None;
        }
        trackers.push(tracker);
    }
    (!trackers.is_empty()).then(|| PickupNotice::UnknownMarker {
        marker: marker.to_owned(),
        trackers,
    })
}

/// Whether the issue of `tracker` at `url` is still open and carries one of
/// `markers`, or anything a marker can name while they are `None`, unknown. It is asked for alone, by the id its tracker gave it and, for a
/// forge, the repository its page is in. A tracker that can't tell of it counts
/// as yes; an issue that Linear or Kaneo no longer has counts as no.
pub(crate) async fn still_ready(
    shared: &Arc<Shared>,
    tracker: &Tracker,
    url: &str,
    markers: Option<&[String]>,
) -> bool {
    let carries =
        |name: &str| markers.is_none_or(|markers| markers.iter().any(|marker| marks(marker, name)));
    let answered = match tracker {
        Tracker::Linear(issue) => linear::carries_marker(shared, issue, carries).await,
        Tracker::Kaneo(issue) => kaneo::carries_marker(shared, issue, carries).await,
        Tracker::Github { .. } => github::carries_marker(shared, url, carries).await,
        Tracker::Gitlab { .. } => gitlab::carries_marker(shared, url, carries).await,
        Tracker::Other => None,
    };
    answered.unwrap_or(true)
}

/// The forge's part of [`find`]: nothing for a Project whose forge is off or
/// that is on none, and the notice when that can't be told.
async fn forge(
    shared: &Shared,
    root: &Path,
    reading: Result<Option<Reading>, PickupNotice>,
    marker: &str,
) -> Ready {
    let name = reading
        .as_ref()
        .ok()
        .and_then(|reading| reading.as_ref())
        .map(Reading::name);
    let Reading { repo, parent } = match reading {
        Ok(Some(reading)) => reading,
        Ok(None) => return Ready::default(),
        Err(notice) => return Ready::unasked(Some(notice)),
    };
    let mut found = match repo.forge {
        Forge::Gitlab => match gitlab::ready(shared, &repo, parent, marker).await {
            Ok((rows, cut, labelled)) => {
                let tracker = IssueSource::Gitlab;
                answered(tracker, Ok((rows, cut)), Searched::Told(tracker, labelled))
            }
            Err(problem) => unread(IssueSource::Gitlab, problem),
        },
        Forge::Github => {
            let repo = repo.host_path();
            answered(
                IssueSource::Github,
                github::ready(shared, root, &repo, marker).await,
                Searched::Github(repo),
            )
        }
    };
    if let Some(repository) = name {
        found.sources.insert(TakesFrom::Forge {
            repository: repository.to_lowercase(),
        });
    }
    found
}

/// The answer of a forge `tracker` that couldn't be read.
fn unread(tracker: IssueSource, problem: SourceProblem) -> Ready {
    Ready::unasked(Some(PickupNotice::Unread { tracker, problem }))
}

/// What a forge's list of `tracker` answered, as ready issues: its rows,
/// whether it was cut and, unless it failed, how `searched` says it has the
/// marker.
fn answered(
    tracker: IssueSource,
    read: Result<(Vec<GhIssue>, bool), SourceProblem>,
    searched: Searched,
) -> Ready {
    let (rows, cut) = match read {
        Ok(read) => read,
        Err(problem) => return unread(tracker, problem),
    };
    let cut = cut.then_some(PickupNotice::Truncated { tracker });
    Ready {
        issues: rows
            .into_iter()
            .map(|row| forge_issue(tracker, row))
            .collect(),
        notices: cut.into_iter().collect(),
        searched: vec![searched],
        ..Ready::default()
    }
}

/// The forge issue `row` of `tracker` as a ready issue. A forge has no
/// priority.
fn forge_issue(tracker: IssueSource, row: GhIssue) -> ReadyIssue {
    let identifier = format!("#{}", row.number);
    let named = if tracker == IssueSource::Gitlab {
        Tracker::Gitlab {
            iid: row.number,
            id: row.id,
        }
    } else {
        Tracker::Github {
            number: row.number,
            id: row.id,
        }
    };
    ReadyIssue {
        source: Source::Issue {
            title: row.title,
            url: row.url,
            tracker: named,
        },
        identifier,
        priority: 0,
        updated_at: row.updated_at,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::integrations::file_links;

    use super::*;

    /// What a repository with `links` is told while both trackers are connected.
    fn told(links: &Links) -> Vec<PickupNotice> {
        LinkTracker::ALL
            .into_iter()
            .filter_map(|tracker| notice(tracker, true, links))
            .collect()
    }

    /// Links to `linear` and `kaneo`, with the lists of `unread` unreadable.
    fn links(linear: &[&str], kaneo: &[&str], unread: &[LinkTracker]) -> Links {
        let named = |entries: &[&str]| {
            let entries: Vec<String> = entries.iter().map(ToString::to_string).collect();
            Some(file_links(&entries))
        };
        Links {
            linear: named(linear),
            kaneo: named(kaneo),
            unread: unread.to_vec(),
        }
    }

    #[test]
    fn a_tracker_the_repository_does_not_use_is_not_mentioned() {
        assert_eq!(told(&links(&["ENG"], &[], &[])), []);
        assert_eq!(told(&links(&[], &["KAN"], &[])), []);
    }

    #[test]
    fn a_repository_that_names_nothing_is_told_of_each_connected_tracker() {
        let no_scope = |tracker| PickupNotice::NoScope { tracker };
        assert_eq!(
            told(&links(&[], &[], &[])),
            [no_scope(IssueSource::Linear), no_scope(IssueSource::Kaneo)]
        );
    }

    #[test]
    fn a_list_that_cannot_be_read_is_said_beside_a_tracker_that_is_used() {
        for (links, tracker) in [
            (
                links(&[], &["KAN"], &[LinkTracker::Linear]),
                IssueSource::Linear,
            ),
            (
                links(&["ENG"], &[], &[LinkTracker::Kaneo]),
                IssueSource::Kaneo,
            ),
            (links(&[], &[], &[LinkTracker::Linear]), IssueSource::Linear),
        ] {
            assert_eq!(
                told(&links),
                [PickupNotice::NoScope { tracker }],
                "{links:?}"
            );
        }
    }

    #[test]
    fn a_pick_that_cannot_be_read_is_said_and_the_other_tracker_is_not() {
        let links = Links {
            linear: None,
            ..links(&[], &[], &[])
        };
        let tracker = IssueSource::Linear;
        assert_eq!(told(&links), [PickupNotice::LinksUnreadable { tracker }]);
    }
}
