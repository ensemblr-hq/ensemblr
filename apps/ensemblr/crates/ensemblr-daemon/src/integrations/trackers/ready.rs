//! What issue pickup asks a Project's trackers for, and what they answer:
//! the open issues that carry the ready marker and belong to the Project
//! (ADR 0275). Every answer is read from the tracker itself, never from the
//! Backlog's cache.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use ensemblr_core::automation::pickup::PickupScope;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueSource, TrackerAccountRef};
use ensemblr_core::settings::RepoSettings;
use ensemblr_core::{ProjectId, Source, Tracker};
use ensemblr_protocol::{PickupNotice, SourceProblem};

use super::github::{self, GhIssue};
use super::gitlab;
use super::source::source;
use crate::integrations::tracker::{TrackerAccounts as _, TrackerRegistry};
use crate::shared::Shared;

/// The most issues one tracker is read for, over all its accounts, projects
/// and labels, before its list is said to be cut.
pub(crate) const MOST: usize = 1000;

/// What pickup asks a tracker.
pub(crate) struct Ask<'a> {
    /// The ready marker: a workflow status's or a label's name.
    pub(crate) marker: &'a str,
    /// The containers the Project's verified settings scope it to.
    pub(crate) scope: &'a PickupScope,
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
/// no declared scope, or a declared scope (`scoped`) and no account.
pub(crate) fn notice(tracker: IssueSource, connected: bool, scoped: bool) -> Option<PickupNotice> {
    match (connected, scoped) {
        (true, false) => Some(PickupNotice::NoScope { tracker }),
        (false, true) => Some(PickupNotice::NotConnected { tracker }),
        _ => None,
    }
}

/// The notices Linear and Kaneo earn now for `scope`, without asking them.
pub(crate) fn unasked(shared: &Shared, scope: &PickupScope) -> Vec<PickupNotice> {
    let accounts = TrackerRegistry.accounts(shared);
    let linear = accounts
        .iter()
        .any(|info| matches!(info.account, TrackerAccountRef::Linear(_)));
    let kaneo = accounts
        .iter()
        .any(|info| matches!(info.account, TrackerAccountRef::Kaneo(_)));
    [
        notice(IssueSource::Linear, linear, !scope.linear_teams.is_empty()),
        notice(IssueSource::Kaneo, kaneo, !scope.kaneo_projects.is_empty()),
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
/// * `committed` - the verified settings: the forge, the remote, whether
///   upstream issues count and the scopes are read from these, never from the
///   checkout.
/// * `marker` - the ready marker.
pub(crate) async fn find(
    shared: &Arc<Shared>,
    project: ProjectId,
    root: &Path,
    committed: &RepoSettings,
    marker: &str,
) -> Ready {
    let scope = PickupScope::of(committed);
    let ask = Ask {
        marker,
        scope: &scope,
    };
    let mut found = forge(shared, project, root, committed, marker).await;
    found.merge(TrackerRegistry.ready(shared, &ask).await);
    let mut pages = HashSet::new();
    found.issues.retain(|issue| match &issue.source {
        Source::Issue { url, .. } => pages.insert(url.clone()),
        _ => false,
    });
    found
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
        Err(unnamed) => return answered(unnamed.tracker, Err(unnamed.problem())),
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
