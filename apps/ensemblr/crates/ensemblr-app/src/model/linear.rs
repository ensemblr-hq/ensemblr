//! The Linear surface as plain data: its persistent filters, sorted list,
//! selection, detail and optimistic editor. I/O stays in `state::linear`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ensemblr_client::integrations::{
    AccountFailure, IntegrationsInfo, KeyringState, LinearFilter, LinearIssueDetail,
    LinearMetadata, LinearScope,
};
use ensemblr_core::integrations::{LinearAccountId, LinearTeamId, Person, SignInId, TrackerIssue};
use serde::{Deserialize, Serialize};

use crate::strings::integrations::linear as words;

/// A selected Workspace's linked issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LinkedIssue {
    /// Opens in this app's Linear surface.
    Linear {
        account: Option<LinearAccountId>,
        identifier: String,
        title: String,
    },
    /// Opens in the browser.
    Web {
        label: String,
        title: String,
        url: String,
    },
}

/// The Assignee filter remembered for the Linear surface alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AssigneeFilter {
    #[default]
    All,
    Me,
    Unassigned,
}

/// The Linear view state kept in the app's layout file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct LinearSaved {
    pub(crate) filter: LinearFilter,
    pub(crate) assignee: AssigneeFilter,
}

impl AssigneeFilter {
    /// Every choice, in the toolbar's order.
    pub(crate) const ALL: [Self; 3] = [Self::All, Self::Me, Self::Unassigned];

    /// Its toolbar label.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::All => words::ANY_ASSIGNEE,
            Self::Me => words::ASSIGNED_TO_ME,
            Self::Unassigned => words::UNASSIGNED,
        }
    }
}

impl LinkedIssue {
    /// The compact source and identifier shown in the title band.
    pub(crate) fn label(&self) -> &str {
        match self {
            Self::Linear { identifier, .. } => identifier,
            Self::Web { label, .. } => label,
        }
    }

    /// Its title.
    pub(crate) fn title(&self) -> &str {
        match self {
            Self::Linear { title, .. } | Self::Web { title, .. } => title,
        }
    }
}

/// The Linear view's app-owned state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LinearModel {
    /// Accounts and keyring state, as the integrations feed last said.
    pub(crate) info: Option<IntegrationsInfo>,
    /// The filters remembered for this surface.
    pub(crate) filter: LinearFilter,
    /// This surface's own Assignee choice.
    pub(crate) assignee: AssigneeFilter,
    /// The merged rows, sorted newest first.
    pub(crate) issues: Vec<TrackerIssue>,
    /// Accounts a read left out.
    pub(crate) narrowed: Vec<AccountFailure>,
    /// The issue open in the detail pane.
    pub(crate) detail: Option<LinearIssueDetail>,
    /// Signature-free Linear upload URL to the daemon's private cache.
    pub(crate) assets: BTreeMap<String, PathBuf>,
    /// Editor choices by account.
    pub(crate) metadata: BTreeMap<LinearAccountId, LinearMetadata>,
    /// A list or detail request is running.
    pub(crate) loading: bool,
    /// Latest list request; older answers are ignored.
    pub(crate) list_request: u64,
    /// Latest detail request; older answers and images are ignored.
    pub(crate) detail_request: u64,
    /// Latest edit request; an older answer cannot replace a later edit.
    pub(crate) edit_request: u64,
    /// The editor rail is open.
    pub(crate) editing: bool,
    /// The Save whose answer closes the editor; a refused one leaves it
    /// open, the fields as typed, with the failure on it.
    pub(crate) saving: Option<Saving>,
    /// The editor's draft: one more each time its title or description
    /// changes, so a Save's answer knows whether more was typed since.
    pub(crate) draft: u64,
    /// The last request's user-facing failure.
    pub(crate) failure: Option<String>,
    /// The latest non-fatal integration notice.
    pub(crate) notice: Option<String>,
    /// The browser sign-in waiting on its loopback callback.
    pub(crate) sign_in: Option<SignInId>,
    /// The request to bind a callback and make the browser URL is running.
    pub(crate) sign_in_starting: bool,
    /// A linked issue for a snapshot whose offline state has no detail
    /// subscription.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) linked_fixture: Option<LinkedIssue>,
}

impl LinearModel {
    /// Whether a Linear account is on this computer, signed in or due to
    /// sign in again: the sidebar's Linear row shows then.
    pub(crate) fn connected(&self) -> bool {
        self.info
            .as_ref()
            .is_some_and(|info| !info.linear.is_empty())
    }

    /// Who the user is signed in to Linear as, for "assigned to me".
    /// GitHub's login isn't known on this side, so its issues never match.
    pub(crate) fn me(&self) -> Vec<Person> {
        self.info
            .iter()
            .flat_map(|info| info.linear.iter())
            .filter(|account| !account.viewer_id.is_empty())
            .map(|account| Person {
                id: account.viewer_id.clone(),
                name: account.viewer_name.clone(),
            })
            .collect()
    }

    /// Whether this build can start OAuth.
    pub(crate) fn has_client_id(&self) -> bool {
        self.info.as_ref().is_some_and(|info| info.linear_client_id)
    }

    /// Whether OAuth has somewhere durable or explicitly accepted to keep
    /// its tokens (memory is for deterministic tests and the bench).
    pub(crate) fn has_secret_store(&self) -> bool {
        self.info
            .as_ref()
            .is_some_and(|info| !matches!(info.keyring, KeyringState::Unavailable { .. }))
    }

    /// Takes a list answer, in the order the surface promises.
    pub(crate) fn set_list(
        &mut self,
        mut issues: Vec<TrackerIssue>,
        narrowed: Vec<AccountFailure>,
    ) {
        issues.sort_by(|left, right| {
            state_rank(left.state)
                .cmp(&state_rank(right.state))
                .then_with(|| left.project_name.cmp(&right.project_name))
                .then_with(|| right.updated_at.cmp(&left.updated_at))
        });
        self.issues = issues;
        self.narrowed = narrowed;
        self.loading = false;
        self.failure = None;
    }

    /// Resets the surface's filters without touching its selection.
    pub(crate) fn reset_filter(&mut self) {
        self.filter = LinearFilter {
            account: None,
            team: None,
            scope: LinearScope::Window,
        };
        self.assignee = AssigneeFilter::All;
    }

    /// The organization filter's choices: every organization, then each
    /// connected account.
    pub(crate) fn account_options(&self) -> Vec<(Option<LinearAccountId>, String)> {
        let accounts = self.info.iter().flat_map(|info| info.linear.iter());
        std::iter::once((None, words::ALL_ORGANIZATIONS.to_owned()))
            .chain(accounts.map(|account| (Some(account.id), account.organization_name.clone())))
            .collect()
    }

    /// Picks the organization filter; the team filter starts again.
    pub(crate) fn set_account(&mut self, account: Option<LinearAccountId>) {
        self.filter.account = account;
        self.filter.team = None;
    }

    /// The organization filter's compact label.
    pub(crate) fn account_label(&self) -> &str {
        let Some(selected) = self.filter.account else {
            return words::ALL_ORGANIZATIONS;
        };
        self.info
            .as_ref()
            .and_then(|info| info.linear.iter().find(|account| account.id == selected))
            .map_or(words::ORGANIZATION, |account| {
                account.organization_name.as_str()
            })
    }

    /// The team filter's choices: every team, then the teams present in
    /// the current result.
    pub(crate) fn team_options(&self) -> Vec<(Option<LinearTeamId>, String)> {
        let teams = self
            .issues
            .iter()
            .filter(|issue| {
                self.filter
                    .account
                    .is_none_or(|account| issue.account == Some(account))
            })
            .filter_map(|issue| issue.team.as_ref())
            .fold(BTreeMap::new(), |mut teams, team| {
                teams
                    .entry(team.id.clone())
                    .or_insert_with(|| team.key.clone());
                teams
            });
        std::iter::once((None, words::ALL_TEAMS.to_owned()))
            .chain(teams.into_iter().map(|(id, key)| (Some(id), key)))
            .collect()
    }

    /// Picks the team filter.
    pub(crate) fn set_team(&mut self, team: Option<LinearTeamId>) {
        self.filter.team = team;
    }

    /// The team filter's compact label.
    pub(crate) fn team_label(&self) -> &str {
        let Some(selected) = self.filter.team.as_ref() else {
            return words::ALL_TEAMS;
        };
        self.issues
            .iter()
            .filter_map(|issue| issue.team.as_ref())
            .find(|team| team.id == *selected)
            .map_or(words::TEAM, |team| team.key.as_str())
    }

    /// The issue window's compact label.
    pub(crate) const fn scope_label(&self) -> &'static str {
        words::scope(self.filter.scope)
    }

    /// Rows after this surface's Assignee choice.
    pub(crate) fn shown(&self) -> Vec<&TrackerIssue> {
        self.issues
            .iter()
            .filter(|issue| match self.assignee {
                AssigneeFilter::All => true,
                AssigneeFilter::Me => issue.assignee.as_ref().is_some_and(|person| {
                    issue.account.is_some_and(|id| {
                        self.info.as_ref().is_some_and(|info| {
                            info.linear.iter().any(|account| {
                                account.id == id && account.viewer_name == person.name
                            })
                        })
                    })
                }),
                AssigneeFilter::Unassigned => issue.assignee.is_none(),
            })
            .collect()
    }

    /// The selected issue's account, if the detail is loaded.
    pub(crate) fn selected_account(&self) -> Option<LinearAccountId> {
        self.detail.as_ref().and_then(|detail| detail.issue.account)
    }

    /// A merged read's omitted organizations, if any.
    pub(crate) fn narrowed_message(&self) -> Option<String> {
        (!self.narrowed.is_empty()).then(|| words::narrowed(&self.narrowed))
    }
}

const fn state_rank(state: ensemblr_core::integrations::IssueState) -> u8 {
    use ensemblr_core::integrations::IssueState;
    match state {
        IssueState::Started => 0,
        IssueState::Triage => 1,
        IssueState::Backlog => 2,
        IssueState::Unstarted => 3,
        IssueState::Completed => 4,
        IssueState::Canceled => 5,
        IssueState::Open => 6,
    }
}

/// A Save on its way to Linear: its request, and the draft it sent. Its
/// answer closes the editor only while the draft is still that one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Saving {
    /// The edit request that carries it.
    pub(crate) request: u64,
    /// [`LinearModel::draft`] when it was sent.
    pub(crate) draft: u64,
}

#[cfg(test)]
mod tests {
    use ensemblr_core::integrations::{
        IssueState, LinearIssueId, LinearOrganizationId, LinearTeamId, TeamRef, TrackerIssue,
        TrackerKey,
    };

    use super::LinearModel;

    fn issue(identifier: &str, updated_at: &str) -> TrackerIssue {
        TrackerIssue {
            key: TrackerKey::Linear {
                organization: LinearOrganizationId::new("org"),
                issue: LinearIssueId::new(identifier),
            },
            identifier: identifier.to_owned(),
            title: format!("Title {identifier}"),
            url: format!("https://linear.app/acme/issue/{identifier}"),
            team: None,
            project_name: Some("Desktop".to_owned()),
            priority: 2,
            state: IssueState::Started,
            assignee: None,
            organization_name: Some("Acme".to_owned()),
            account: Some("00000000-0000-0000-0000-000000000001".parse().unwrap()),
            takers: Vec::new(),
            updated_at: updated_at.to_owned(),
        }
    }

    #[test]
    fn rows_are_newest_first_and_reset_restores_the_window() {
        let mut model = LinearModel::default();
        model.filter.account = Some("00000000-0000-0000-0000-000000000002".parse().unwrap());
        model.set_list(
            vec![
                issue("ENG-1", "2026-01-01T00:00:00Z"),
                issue("ENG-2", "2026-02-01T00:00:00Z"),
            ],
            Vec::new(),
        );
        assert_eq!(model.issues[0].identifier, "ENG-2");
        model.reset_filter();
        assert!(model.filter.account.is_none());
        assert!(model.filter.team.is_none());
    }

    #[test]
    fn the_surface_keeps_its_assignee_filter() {
        use super::AssigneeFilter;

        let mut model = LinearModel::default();
        let mut unassigned = issue("ENG-3", "2026-03-01T00:00:00Z");
        unassigned.assignee = None;
        let mut assigned = issue("ENG-4", "2026-04-01T00:00:00Z");
        assigned.assignee = Some(ensemblr_core::integrations::Person {
            id: "p".to_owned(),
            name: "Someone".to_owned(),
        });
        model.set_list(vec![assigned, unassigned], Vec::new());
        model.assignee = AssigneeFilter::Unassigned;
        assert_eq!(model.shown()[0].identifier, "ENG-3");
    }

    #[test]
    fn team_and_scope_filters_cycle_back_to_the_bounded_window() {
        let mut model = LinearModel::default();
        let mut first = issue("ENG-1", "2026-03-01T00:00:00Z");
        first.team = Some(TeamRef {
            id: LinearTeamId::new("team-eng"),
            key: "ENG".to_owned(),
        });
        let mut second = issue("OPS-1", "2026-04-01T00:00:00Z");
        second.team = Some(TeamRef {
            id: LinearTeamId::new("team-ops"),
            key: "OPS".to_owned(),
        });
        model.set_list(vec![first, second], Vec::new());

        let teams = model.team_options();
        let keys: Vec<_> = teams.iter().map(|(_, key)| key.as_str()).collect();
        assert_eq!(keys, ["All teams", "ENG", "OPS"]);
        model.set_team(teams[2].0.clone());
        assert_eq!(model.team_label(), "OPS");
        model.set_team(None);
        assert_eq!(model.team_label(), "All teams");
    }

    #[test]
    fn me_is_who_each_linear_account_is_signed_in_as() {
        use ensemblr_client::integrations::{
            IntegrationsInfo, KeyringState, LinearAccountInfo, LinearAccountState,
        };
        let account = |viewer_id: &str| LinearAccountInfo {
            id: "00000000-0000-0000-0000-000000000001".parse().unwrap(),
            organization: LinearOrganizationId::new("org"),
            organization_name: "Acme".to_owned(),
            url_key: "acme".to_owned(),
            viewer_id: viewer_id.to_owned(),
            viewer_name: "Ada".to_owned(),
            state: LinearAccountState::Connected,
        };
        let mut model = LinearModel::default();
        assert_eq!(model.me(), Vec::new());
        model.info = Some(IntegrationsInfo {
            keyring: KeyringState::Memory,
            linear_client_id: true,
            // An account from an older daemon has no id and matches no one.
            linear: vec![account("user-ada"), account("")],
            infisical: Vec::new(),
        });
        let me = model.me();
        assert_eq!(me.len(), 1);
        assert_eq!(me[0].id, "user-ada");
    }

    #[test]
    fn linear_is_connected_once_an_account_is_on_this_computer() {
        use ensemblr_client::integrations::{IntegrationsInfo, KeyringState};
        let mut model = LinearModel::default();
        assert!(!model.connected());
        model.info = Some(IntegrationsInfo {
            keyring: KeyringState::Unavailable {
                problem: ensemblr_client::integrations::KeyringProblem::NoKeyring,
            },
            linear_client_id: true,
            linear: Vec::new(),
            infisical: Vec::new(),
        });
        assert!(!model.connected(), "the feed, but no account");
    }
}
