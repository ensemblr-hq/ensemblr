//! What issue pickup asks a Project's trackers for, and what they answer:
//! the open issues that carry the ready marker and belong to the Project
//! (ADR 0275). Every answer is read from the tracker itself, never from the
//! Backlog's cache.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use ensemblr_core::automation::pickup::marks;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueLink, IssueSource, TrackerAccountRef};
use ensemblr_core::settings::RepoSettings;
use ensemblr_core::{ProjectId, Source, Tracker};
use ensemblr_protocol::{PickupNotice, SourceProblem};

use super::github::{self, GhIssue};
use super::gitlab;
use super::source::source;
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
    /// The ready issues that belong to the Project.
    pub(crate) issues: Vec<ReadyIssue>,
    /// What was skipped, cut or unread.
    pub(crate) notices: Vec<PickupNotice>,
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
    /// An answer of `notice` alone, or of nothing.
    pub(crate) fn unasked(notice: Option<PickupNotice>) -> Self {
        Self {
            issues: Vec::new(),
            notices: notice.into_iter().collect(),
        }
    }

    /// Adds what `other` found.
    pub(crate) fn merge(&mut self, other: Self) {
        self.issues.extend(other.issues);
        self.notices.extend(other.notices);
    }
}

/// The notice a tracker earns when it isn't asked: a `connected` account and
/// `links` that name nothing or can't be read, or links and no account. A
/// person reads every issue an empty list shows on the Backlog; pickup would
/// start an agent on each, in every repository that names none (ADR 0275).
pub(crate) fn notice(
    tracker: IssueSource,
    connected: bool,
    links: Option<&[IssueLink]>,
) -> Option<PickupNotice> {
    match (connected, links) {
        (true, None) => Some(PickupNotice::LinksUnreadable { tracker }),
        (true, Some([])) => Some(PickupNotice::NoScope { tracker }),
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
        notice(IssueSource::Linear, linear, links.linear.as_deref()),
        notice(IssueSource::Kaneo, kaneo, links.kaneo.as_deref()),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Asks `project`'s forge, then Linear and Kaneo, for the open issues that
/// carry `marker`. A tracker that can't be read leaves a notice and stops no
/// other.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `root` - its checkout.
/// * `committed` - the verified settings: the forge, the remote and whether
///   upstream issues count are read from these, never from the checkout.
/// * `links` - the Issue links the user approved.
/// * `marker` - the ready marker.
pub(crate) async fn find(
    shared: &Arc<Shared>,
    project: ProjectId,
    root: &Path,
    committed: &RepoSettings,
    links: &Links,
    marker: &str,
) -> Ready {
    let ask = Ask { marker, links };
    let mut found = forge(shared, project, root, committed, marker).await;
    found.merge(TrackerRegistry.ready(shared, &ask).await);
    let mut pages = HashSet::new();
    found.issues.retain(|issue| match &issue.source {
        Source::Issue { url, .. } => pages.insert(url.clone()),
        _ => false,
    });
    found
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
/// that is on none, and a notice when that can't be told.
async fn forge(
    shared: &Shared,
    project: ProjectId,
    root: &Path,
    committed: &RepoSettings,
    marker: &str,
) -> Ready {
    let asked = match source(shared, project, root, committed).await {
        Ok(Some(asked)) => asked,
        Ok(None) => return Ready::default(),
        Err(unnamed) => return Ready::unasked(Some(unnamed.notice())),
    };
    match asked.repo.forge {
        Forge::Gitlab => answered(
            IssueSource::Gitlab,
            gitlab::ready(shared, &asked.repo, asked.upstream, marker).await,
        ),
        Forge::Github => answered(
            IssueSource::Github,
            github::ready(shared, root, asked.repo.prompt_argument(), marker).await,
        ),
    }
}

/// What a forge's list of `tracker` answered, as ready issues: its rows and
/// whether it was cut.
fn answered(tracker: IssueSource, read: Result<(Vec<GhIssue>, bool), SourceProblem>) -> Ready {
    let (rows, cut) = match read {
        Ok(read) => read,
        Err(problem) => {
            return Ready::unasked(Some(PickupNotice::Unread { tracker, problem }));
        }
    };
    let cut = cut.then_some(PickupNotice::Truncated { tracker });
    Ready {
        issues: rows
            .into_iter()
            .map(|row| forge_issue(tracker, row))
            .collect(),
        notices: cut.into_iter().collect(),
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
