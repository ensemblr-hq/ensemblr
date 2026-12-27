//! Which Tracker issues a live Workspace was created for: what the Backlog
//! leaves out, and what issue pickup never starts twice (ADR 0271, 0275, 0281).

use ensemblr_core::forge::ForgeIssue;
use ensemblr_core::integrations::{KaneoIssueRef, LinearIssueId, LinearOrganizationId, TrackerKey};
use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_core::{Lifecycle, Source, Tracker, Workspace, WorkspaceId};

use crate::shared::Shared;

/// One issue's identity.
#[derive(Debug, Clone, PartialEq)]
enum IssueId {
    /// A Linear issue, by its organization and Linear's own id.
    Linear(LinearOrganizationId, LinearIssueId),
    /// A Kaneo issue. Kaneo's own id tells two apart; its key can change.
    Kaneo(KaneoIssueRef),
    /// A GitHub or GitLab issue.
    Forge(ForgeIssue),
}

impl IssueId {
    /// The identity of the issue `tracker` names, whose page is `url`; `None`
    /// for an issue elsewhere and for a forge page that can't be read.
    fn of(tracker: &Tracker, url: &str) -> Option<Self> {
        match tracker {
            Tracker::Github { id, .. } | Tracker::Gitlab { id, .. } => {
                ForgeIssue::new(url, id.clone()).map(Self::Forge)
            }
            Tracker::Linear(issue) => Some(Self::Linear(
                issue.organization.clone(),
                issue.issue.clone(),
            )),
            Tracker::Kaneo(issue) => Some(Self::Kaneo((**issue).clone())),
            Tracker::Other => None,
        }
    }

    /// Whether `self` and `other` name one issue.
    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Forge(first), Self::Forge(second)) => first.is(second),
            (Self::Kaneo(first), Self::Kaneo(second)) => {
                (&first.organization, &first.issue) == (&second.organization, &second.issue)
            }
            _ => self == other,
        }
    }

    /// Whether this is the Linear or Kaneo issue `key` names.
    fn has_key(&self, key: &TrackerKey) -> bool {
        match (self, key) {
            (
                Self::Linear(own, id),
                TrackerKey::Linear {
                    organization,
                    issue,
                },
            ) => own == organization && id == issue,
            (Self::Kaneo(own), TrackerKey::Kaneo { organization, key }) => {
                own.organization == *organization && own.key == *key
            }
            _ => false,
        }
    }
}

/// Whether `first` and `second` name one issue.
pub(crate) fn same_issue(first: &LinkedIssue, second: &LinkedIssue) -> bool {
    let identity = |issue: &LinkedIssue| IssueId::of(&issue.tracker, &issue.url);
    identity(first)
        .zip(identity(second))
        .is_some_and(|(first, second)| first.is(&second))
}

/// The issues live Workspaces hold, as one look at the records found them.
#[derive(Debug, Default)]
pub(crate) struct Taken(Vec<(WorkspaceId, IssueId)>);

impl Taken {
    /// The issues the live Workspaces of `shared` hold, as `held` names each
    /// one's. `held` is asked about a Workspace linked to an issue or made for a
    /// batch, with no lock held, so it may read the records itself.
    pub(crate) fn of(shared: &Shared, held: impl Fn(&Workspace) -> Vec<LinkedIssue>) -> Self {
        let live: Vec<Workspace> = shared
            .state
            .records()
            .workspaces
            .values()
            .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
            .filter(|entry| {
                matches!(entry.workspace.source, Source::Issue { .. })
                    || !entry.workspace.issues.is_empty()
            })
            .map(|entry| entry.workspace.clone())
            .collect();
        let issues = live.iter().flat_map(|workspace| {
            held(workspace)
                .into_iter()
                .filter_map(|issue| IssueId::of(&issue.tracker, &issue.url))
                .map(|issue| (workspace.id, issue))
        });
        Self(issues.collect())
    }

    /// The Workspace that holds the issue `tracker` names at `url`.
    pub(crate) fn holder(&self, tracker: &Tracker, url: &str) -> Option<WorkspaceId> {
        self.find(&IssueId::of(tracker, url)?)
    }

    /// Whether a Workspace holds the Linear or Kaneo issue `key` names.
    pub(super) fn holds_key(&self, key: &TrackerKey) -> bool {
        self.0.iter().any(|(_, held)| held.has_key(key))
    }

    /// Whether a Workspace holds the forge issue at `url` with the forge's own
    /// `id`.
    pub(super) fn holds_forge(&self, url: &str, id: Option<String>) -> bool {
        ForgeIssue::new(url, id).is_some_and(|issue| self.find(&IssueId::Forge(issue)).is_some())
    }

    /// The Workspace that holds `issue`.
    fn find(&self, issue: &IssueId) -> Option<WorkspaceId> {
        self.0
            .iter()
            .find(|(_, held)| held.is(issue))
            .map(|(workspace, _)| *workspace)
    }
}
