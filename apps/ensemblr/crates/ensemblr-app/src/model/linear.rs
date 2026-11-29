//! The Linear surface as plain data: its persistent filters, sorted list,
//! selection, detail and optimistic editor. I/O stays in `state::linear`.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ensemblr_client::integrations::{
    AccountFailure, IntegrationsInfo, KeyringState, LinearFilter, LinearIssueDetail,
    LinearMetadata, LinearScope,
};
use ensemblr_core::integrations::{
    IssueState, LinearAccountId, LinearTeamId, Person, SignInId, TrackerIssue,
};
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

/// A state the filter picks: Linear's own name for it, or, for a row that
/// carries no name (a GitHub issue, one cached before names were kept), its
/// workflow type, which is drawn in the language on screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum StateKey {
    /// Linear's name for the state, as its workflow has it.
    Named(String),
    /// The workflow type.
    Kind {
        /// Where the issue stands.
        kind: IssueState,
    },
}

impl StateKey {
    /// The key of `issue`'s state.
    pub(crate) fn of(issue: &TrackerIssue) -> Self {
        if issue.state_name.is_empty() {
            Self::Kind { kind: issue.state }
        } else {
            Self::Named(issue.state_name.clone())
        }
    }

    /// Whether `issue` is in the state this key names.
    pub(crate) fn matches(&self, issue: &TrackerIssue) -> bool {
        *self == Self::of(issue)
    }

    /// The key a saved label stands for once the rows are known: a label no
    /// row's own state carries but an unnamed row's English type name does
    /// was saved for that type.
    fn migrated(self, issues: &[TrackerIssue]) -> Self {
        let Self::Named(name) = &self else {
            return self;
        };
        let named = issues.iter().any(|issue| issue.state_name == *name);
        let legacy = issues.iter().find(|issue| {
            issue.state_name.is_empty() && words::state_in_english(issue.state) == Some(name)
        });
        match legacy {
            Some(issue) if !named => Self::Kind { kind: issue.state },
            _ => self,
        }
    }

    /// What the state is called on screen now.
    pub(crate) fn label(&self) -> &str {
        match self {
            Self::Named(name) => name,
            Self::Kind { kind } => words::state(*kind),
        }
    }
}

/// The Linear view state kept in the app's layout file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct LinearSaved {
    pub(crate) filter: LinearFilter,
    pub(crate) assignee: AssigneeFilter,
    /// The state filter: one state, or every state.
    pub(crate) state: Option<StateKey>,
}

/// A team this surface can filter by, and the organization it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KnownTeam {
    pub(crate) account: Option<LinearAccountId>,
    pub(crate) key: String,
}

/// What Linear's search found for `query`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) query: String,
    pub(crate) issues: Vec<TrackerIssue>,
}

/// The issue the user asked to read: highlighted in the list at once,
/// before its detail arrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpenIssue {
    /// Its account, when this Machine knows it.
    pub(crate) account: Option<LinearAccountId>,
    /// `TSC-326`.
    pub(crate) identifier: String,
}

impl OpenIssue {
    /// Whether `issue` is this one.
    pub(crate) fn is(&self, issue: &TrackerIssue) -> bool {
        issue.identifier == self.identifier
            && self
                .account
                .is_none_or(|account| issue.account == Some(account))
    }
}

impl AssigneeFilter {
    /// Every choice, in the toolbar's order.
    pub(crate) const ALL: [Self; 3] = [Self::All, Self::Me, Self::Unassigned];

    /// Its toolbar label.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::All => words::ANY_ASSIGNEE.get(),
            Self::Me => words::ASSIGNED_TO_ME.get(),
            Self::Unassigned => words::UNASSIGNED.get(),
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
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent request in flight or mode of the surface"
)]
pub(crate) struct LinearModel {
    /// Accounts and keyring state, as the integrations feed last said.
    pub(crate) info: Option<IntegrationsInfo>,
    /// The filters remembered for this surface.
    pub(crate) filter: LinearFilter,
    /// This surface's own Assignee choice.
    pub(crate) assignee: AssigneeFilter,
    /// This surface's own state filter: one state's name, or every state.
    pub(crate) state: Option<StateKey>,
    /// The issue asked for, highlighted in the list.
    pub(crate) open: Option<OpenIssue>,
    /// One more each time the list scrolls to the open issue: a jump from
    /// elsewhere, such as the title band's linked issue.
    pub(crate) reveal: u64,
    /// The list request the latest jump waits for: until it answers, the
    /// issue may sit pinned in an older list.
    pub(crate) reveal_list: u64,
    /// The latest list request that answered.
    pub(crate) listed: u64,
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
    /// Accounts whose metadata was asked for, answered or not: it is asked
    /// for once, so the team filter lists every team.
    pub(crate) metadata_asked: BTreeSet<LinearAccountId>,
    /// Every team seen in a list answer or an account's metadata. The rows
    /// alone can't say: a team's pick is answered with that team's rows.
    pub(crate) known_teams: BTreeMap<LinearTeamId, KnownTeam>,
    /// The list is being read again, which the Refresh button turns for.
    pub(crate) refreshing: bool,
    /// One more each time the Find shortcut asks for the search box.
    pub(crate) find: u64,
    /// What the search box holds, trimmed.
    pub(crate) search: String,
    /// What Linear's search found for the latest query it answered.
    pub(crate) found: Option<Found>,
    /// Linear's search for `search` is on its way.
    pub(crate) searching: bool,
    /// Latest search request; older answers are ignored.
    pub(crate) search_request: u64,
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
        issues.sort_by(order);
        for team in issues.iter().filter_map(|issue| {
            issue
                .team
                .as_ref()
                .map(|team| (issue.account, team.id.clone(), team.key.clone()))
        }) {
            let (account, id, key) = team;
            self.known_teams.insert(id, KnownTeam { account, key });
        }
        self.state = self.state.take().map(|state| state.migrated(&issues));
        self.issues = issues;
        self.narrowed = narrowed;
        self.loading = false;
        self.refreshing = false;
        self.failure = None;
    }

    /// Takes an account's editor choices; its teams join the team filter.
    pub(crate) fn set_metadata(&mut self, account: LinearAccountId, metadata: LinearMetadata) {
        for team in &metadata.teams {
            self.known_teams.insert(
                team.id.clone(),
                KnownTeam {
                    account: Some(account),
                    key: team.key.clone(),
                },
            );
        }
        self.metadata.insert(account, metadata);
    }

    /// Takes what the search box holds; clearing it drops Linear's hits.
    pub(crate) fn set_search(&mut self, text: &str) {
        text.trim().clone_into(&mut self.search);
        if self.search.is_empty() {
            self.found = None;
            self.searching = false;
        }
    }

    /// Takes Linear's hits for `query`, which show while the box still
    /// holds it.
    pub(crate) fn set_found(&mut self, query: &str, issues: Vec<TrackerIssue>) {
        self.found = Some(Found {
            query: query.to_owned(),
            issues,
        });
        self.searching = false;
    }

    /// Resets the surface's filters without touching its selection.
    pub(crate) fn reset_filter(&mut self) {
        self.filter = LinearFilter {
            account: None,
            team: None,
            scope: LinearScope::Window,
        };
        self.assignee = AssigneeFilter::All;
        self.state = None;
        self.drop_search_hits();
    }

    /// Whether any filter is narrowed from its default.
    pub(crate) fn filtered(&self) -> bool {
        self.filter != LinearFilter::default()
            || self.assignee != AssigneeFilter::All
            || self.state.is_some()
    }

    /// The state filter's choices: every state, then each state the rows
    /// are in by its name, in workflow order, and the chosen one though
    /// no row is in it now.
    pub(crate) fn state_options(&self) -> Vec<(Option<StateKey>, String)> {
        let mut ranked: Vec<(StateKey, u8)> = Vec::new();
        for (key, rank) in self
            .issues
            .iter()
            .map(|issue| (StateKey::of(issue), state_rank(issue.state)))
            .chain(self.state.clone().map(|chosen| (chosen, u8::MAX)))
        {
            match ranked.iter_mut().find(|(held, _)| *held == key) {
                Some(held) => held.1 = held.1.min(rank),
                None => ranked.push((key, rank)),
            }
        }
        ranked.sort_by(|(left, a), (right, b)| {
            a.cmp(b).then_with(|| left.label().cmp(right.label()))
        });
        std::iter::once((None, words::ALL_STATES.to_string()))
            .chain(
                ranked
                    .into_iter()
                    .map(|(key, _)| (key.label().to_owned(), key))
                    .map(|(name, key)| (Some(key), name)),
            )
            .collect()
    }

    /// The state filter's compact label.
    pub(crate) fn state_label(&self) -> &str {
        self.state
            .as_ref()
            .map_or(words::ALL_STATES.get(), StateKey::label)
    }

    /// The organization filter's choices: every organization, then each
    /// connected account.
    pub(crate) fn account_options(&self) -> Vec<(Option<LinearAccountId>, String)> {
        let accounts = self.info.iter().flat_map(|info| info.linear.iter());
        std::iter::once((None, words::ALL_ORGANIZATIONS.to_string()))
            .chain(accounts.map(|account| (Some(account.id), account.organization_name.clone())))
            .collect()
    }

    /// Picks the organization filter; the team filter starts again.
    pub(crate) fn set_account(&mut self, account: Option<LinearAccountId>) {
        self.filter.account = account;
        self.filter.team = None;
        self.drop_search_hits();
    }

    /// A filter change leaves the hits, and any answer on its way, stale.
    fn drop_search_hits(&mut self) {
        self.found = None;
        self.searching = false;
        self.search_request = self.search_request.wrapping_add(1);
    }

    /// The organization filter's compact label.
    pub(crate) fn account_label(&self) -> &str {
        let Some(selected) = self.filter.account else {
            return words::ALL_ORGANIZATIONS.get();
        };
        self.info
            .as_ref()
            .and_then(|info| info.linear.iter().find(|account| account.id == selected))
            .map_or(words::ORGANIZATION.get(), |account| {
                account.organization_name.as_str()
            })
    }

    /// The team filter's choices: every team of the chosen organization (or
    /// of each), as the rows and the organizations' metadata have shown
    /// them, so a pick never narrows the menu.
    pub(crate) fn team_options(&self) -> Vec<(Option<LinearTeamId>, String)> {
        let teams = self
            .known_teams
            .iter()
            .filter(|(_, team)| self.filter.account.is_none_or(|a| team.account == Some(a)))
            .filter(|(_, team)| {
                // An organization signed out since keeps no teams here.
                team.account.is_none_or(|id| {
                    self.info
                        .as_ref()
                        .is_none_or(|info| info.linear.iter().any(|account| account.id == id))
                })
            })
            .map(|(id, team)| (id.clone(), team.key.clone()))
            .collect::<BTreeMap<_, _>>();
        std::iter::once((None, words::ALL_TEAMS.to_string()))
            .chain(teams.into_iter().map(|(id, key)| (Some(id), key)))
            .collect()
    }

    /// Picks the team filter.
    pub(crate) fn set_team(&mut self, team: Option<LinearTeamId>) {
        self.filter.team = team;
        self.drop_search_hits();
    }

    /// The team filter's compact label.
    pub(crate) fn team_label(&self) -> &str {
        let Some(selected) = self.filter.team.as_ref() else {
            return words::ALL_TEAMS.get();
        };
        self.known_teams
            .get(selected)
            .map_or(words::TEAM.get(), |team| team.key.as_str())
    }

    /// The issue window's compact label.
    pub(crate) fn scope_label(&self) -> &'static str {
        words::scope(self.filter.scope)
    }

    /// Rows after this surface's Assignee and state choices, and the open
    /// issue in its place though they leave it out, so the list always
    /// shows what the detail reads.
    pub(crate) fn shown(&self) -> Vec<&TrackerIssue> {
        let mut shown = self.filtered_rows();
        let open = self
            .detail
            .as_ref()
            .map(|detail| &detail.issue)
            .filter(|issue| self.open.as_ref().is_some_and(|open| open.is(issue)));
        if let Some(issue) = open
            && !shown.iter().any(|row| row.key == issue.key)
        {
            let at = shown.partition_point(|row| order(row, issue).is_le());
            shown.insert(at, issue);
        }
        shown
    }

    /// Whether the list the latest jump asked for has answered.
    pub(crate) const fn listed_for_reveal(&self) -> bool {
        self.listed >= self.reveal_list
    }

    /// Where the open issue is among `shown`'s rows.
    pub(crate) fn open_index(&self) -> Option<usize> {
        let open = self.open.as_ref()?;
        self.shown().iter().position(|issue| open.is(issue))
    }

    /// The rows the search lets through: what the loaded list holds that
    /// matches it, and Linear's hits for it that the list doesn't hold.
    fn searched_rows(&self) -> Vec<&TrackerIssue> {
        let hits = self
            .found
            .as_ref()
            .filter(|found| found.query == self.search)
            .map(|found| found.issues.as_slice())
            .unwrap_or_default();
        let from_linear = |issue: &TrackerIssue| hits.iter().any(|hit| hit.key == issue.key);
        let mut rows: Vec<_> = self
            .issues
            .iter()
            .filter(|issue| {
                self.search.is_empty() || from_linear(issue) || matches_search(&self.search, issue)
            })
            .collect();
        let extra = hits
            .iter()
            .filter(|hit| !self.issues.iter().any(|issue| issue.key == hit.key))
            .collect::<Vec<_>>();
        if !extra.is_empty() {
            rows.extend(extra);
            rows.sort_by(|left, right| order(left, right));
        }
        rows
    }

    fn filtered_rows(&self) -> Vec<&TrackerIssue> {
        self.searched_rows()
            .into_iter()
            .filter(|issue| self.state.as_ref().is_none_or(|state| state.matches(issue)))
            .filter(|issue| match self.assignee {
                AssigneeFilter::All => true,
                AssigneeFilter::Me => issue.assignee.as_ref().is_some_and(|person| {
                    issue.account.is_some_and(|id| {
                        self.info.as_ref().is_some_and(|info| {
                            info.linear.iter().any(|account| {
                                account.id == id
                                    && !account.viewer_id.is_empty()
                                    && account.viewer_id == person.id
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

/// Whether every word of `query` is in `issue`'s identifier or title,
/// whatever the case; a leading `#` on a number is skipped.
fn matches_search(query: &str, issue: &TrackerIssue) -> bool {
    let text = format!("{} {}", issue.identifier, issue.title).to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .map(|word| word.trim_start_matches('#'))
        .filter(|word| !word.is_empty())
        .all(|word| text.contains(word))
}

/// The list's order: by state, then Project, newest first.
fn order(left: &TrackerIssue, right: &TrackerIssue) -> Ordering {
    state_rank(left.state)
        .cmp(&state_rank(right.state))
        .then_with(|| left.project_name.cmp(&right.project_name))
        .then_with(|| right.updated_at.cmp(&left.updated_at))
}

const fn state_rank(state: IssueState) -> u8 {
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

    use super::{LinearModel, StateKey};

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
            state_name: String::new(),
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
        assert!(!model.filtered());
        let keys: Vec<_> = teams.iter().map(|(_, key)| key.as_str()).collect();
        assert_eq!(keys, ["All teams", "ENG", "OPS"]);
        model.set_team(teams[2].0.clone());
        assert_eq!(model.team_label(), "OPS");
        model.set_team(None);
        assert_eq!(model.team_label(), "All teams");
    }

    fn team_issue(identifier: &str, key: &str) -> TrackerIssue {
        let mut row = issue(identifier, "2026-03-01T00:00:00Z");
        row.team = Some(TeamRef {
            id: LinearTeamId::new(format!("team-{}", key.to_lowercase())),
            key: key.to_owned(),
        });
        row
    }

    fn team_keys(model: &LinearModel) -> Vec<String> {
        model
            .team_options()
            .into_iter()
            .map(|(_, key)| key)
            .collect()
    }

    #[test]
    fn picking_a_team_leaves_every_other_team_in_the_menu() {
        let mut model = LinearModel::default();
        model.set_list(
            vec![team_issue("ENG-1", "ENG"), team_issue("OPS-1", "OPS")],
            Vec::new(),
        );
        let ops = model.team_options()[2].0.clone();
        model.set_team(ops);
        // The daemon answers a team's pick with that team's rows alone.
        model.set_list(vec![team_issue("OPS-1", "OPS")], Vec::new());

        assert_eq!(team_keys(&model), ["All teams", "ENG", "OPS"]);
        assert_eq!(model.team_label(), "OPS");
    }

    #[test]
    fn a_team_the_rows_never_showed_is_known_from_the_organizations_metadata() {
        use ensemblr_client::integrations::{LinearMetadata, LinearTeam};

        let account = "00000000-0000-0000-0000-000000000001".parse().unwrap();
        let mut model = LinearModel::default();
        model.set_list(vec![team_issue("OPS-1", "OPS")], Vec::new());
        model.set_metadata(
            account,
            LinearMetadata {
                account,
                viewer: ensemblr_core::integrations::Person {
                    id: "me".to_owned(),
                    name: "Ada".to_owned(),
                },
                teams: ["ENG", "OPS", "QA"]
                    .map(|key| LinearTeam {
                        id: LinearTeamId::new(format!("team-{}", key.to_lowercase())),
                        key: key.to_owned(),
                        name: key.to_owned(),
                        states: Vec::new(),
                    })
                    .to_vec(),
                users: Vec::new(),
                projects: Vec::new(),
                labels: Vec::new(),
            },
        );
        assert_eq!(team_keys(&model), ["All teams", "ENG", "OPS", "QA"]);
    }

    fn shown_ids(model: &LinearModel) -> Vec<String> {
        model
            .shown()
            .iter()
            .map(|issue| issue.identifier.clone())
            .collect()
    }

    fn titled(identifier: &str, title: &str) -> TrackerIssue {
        let mut row = issue(identifier, "2026-03-01T00:00:00Z");
        title.clone_into(&mut row.title);
        row
    }

    fn searchable() -> LinearModel {
        let mut model = LinearModel::default();
        model.set_list(
            vec![
                titled("TSC-123", "Fix the login redirect"),
                titled("TSC-45", "Sync cache for Linear"),
                titled("ENG-1230", "Login page copy"),
            ],
            Vec::new(),
        );
        model
    }

    #[test]
    fn search_matches_titles_ignoring_case_and_word_order() {
        let mut model = searchable();
        model.set_search("  LOGIN ");
        assert_eq!(shown_ids(&model), ["TSC-123", "ENG-1230"]);
        model.set_search("redirect login");
        assert_eq!(shown_ids(&model), ["TSC-123"]);
        model.set_search("");
        assert_eq!(shown_ids(&model).len(), 3);
    }

    #[test]
    fn search_matches_an_identifier_or_its_number() {
        let mut model = searchable();
        model.set_search("tsc-123");
        assert_eq!(shown_ids(&model), ["TSC-123"]);
        model.set_search("45");
        assert_eq!(shown_ids(&model), ["TSC-45"]);
        model.set_search("#123");
        assert_eq!(shown_ids(&model), ["TSC-123", "ENG-1230"]);
        model.set_search("nothing like this");
        assert_eq!(shown_ids(&model), Vec::<String>::new());
    }

    #[test]
    fn search_hits_from_linear_join_the_list_only_for_the_query_they_answer() {
        let mut model = searchable();
        model.set_search("billing");
        model.set_found(
            "billing",
            vec![
                titled("OPS-9", "Invoice export"),
                titled("TSC-45", "Sync cache for Linear"),
            ],
        );
        // An issue outside the loaded window shows once; a loaded one isn't doubled.
        assert_eq!(shown_ids(&model), ["TSC-45", "OPS-9"]);

        model.set_search("billing run");
        assert!(
            shown_ids(&model).is_empty(),
            "an older answer is not this query's"
        );
        model.set_search("");
        assert_eq!(shown_ids(&model).len(), 3, "and clearing drops the hits");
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
    fn assigned_to_me_matches_the_viewer_id_not_the_display_name() {
        use ensemblr_client::integrations::{
            IntegrationsInfo, KeyringState, LinearAccountInfo, LinearAccountState,
        };
        use ensemblr_core::integrations::Person;

        use super::AssigneeFilter;
        let mut model = LinearModel {
            info: Some(IntegrationsInfo {
                keyring: KeyringState::Memory,
                linear_client_id: true,
                linear: vec![LinearAccountInfo {
                    id: "00000000-0000-0000-0000-000000000001".parse().unwrap(),
                    organization: LinearOrganizationId::new("org"),
                    organization_name: "Acme".to_owned(),
                    url_key: "acme".to_owned(),
                    viewer_id: "user-ada".to_owned(),
                    viewer_name: "Ada".to_owned(),
                    state: LinearAccountState::Connected,
                }],
                infisical: Vec::new(),
            }),
            ..LinearModel::default()
        };
        let assigned = |identifier: &str, id: &str| {
            let mut row = issue(identifier, "2026-03-01T00:00:00Z");
            row.assignee = Some(Person {
                id: id.to_owned(),
                name: "Ada".to_owned(),
            });
            row
        };
        model.set_list(
            vec![
                assigned("ENG-1", "user-other"),
                assigned("ENG-2", "user-ada"),
            ],
            Vec::new(),
        );
        model.assignee = AssigneeFilter::Me;
        assert_eq!(shown_ids(&model), ["ENG-2"]);
    }

    #[test]
    fn a_filter_change_drops_the_search_hits() {
        let mut model = searchable();
        model.set_search("billing");
        model.set_found("billing", vec![titled("OPS-9", "Invoice export")]);
        assert!(model.found.is_some());
        model.set_account(None);
        assert!(model.found.is_none());
        model.set_found("billing", vec![titled("OPS-9", "Invoice export")]);
        model.set_team(None);
        assert!(model.found.is_none());
        model.set_found("billing", vec![titled("OPS-9", "Invoice export")]);
        model.reset_filter();
        assert!(model.found.is_none(), "and so does Reset");
    }

    fn named(identifier: &str, state: IssueState, name: &str) -> TrackerIssue {
        let mut row = issue(identifier, "2026-03-01T00:00:00Z");
        row.state = state;
        name.clone_into(&mut row.state_name);
        row
    }

    #[test]
    fn the_state_filter_offers_each_state_by_name_in_workflow_order() {
        let mut model = LinearModel::default();
        model.set_list(
            vec![
                named("ENG-1", IssueState::Started, "In Review"),
                named("ENG-2", IssueState::Backlog, "Backlog"),
                named("ENG-3", IssueState::Started, "In Progress"),
                named("ENG-4", IssueState::Started, "In Progress"),
                // A row cached before names were kept goes by its type.
                named("ENG-5", IssueState::Completed, ""),
            ],
            Vec::new(),
        );
        let names: Vec<_> = model
            .state_options()
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        assert_eq!(
            names,
            [
                "All states",
                "In Progress",
                "In Review",
                "Backlog",
                "Completed"
            ]
        );

        model.state = Some(StateKey::Named("In Progress".to_owned()));
        let shown: Vec<_> = model
            .shown()
            .iter()
            .map(|issue| issue.identifier.clone())
            .collect();
        assert_eq!(shown.len(), 2);
        assert!(shown.iter().all(|id| id == "ENG-3" || id == "ENG-4"));
        assert!(model.filtered());
        model.reset_filter();
        assert!(model.state.is_none() && !model.filtered());
    }

    #[test]
    fn an_unnamed_backlog_and_a_state_named_backlog_are_two_filters() {
        let mut model = LinearModel::default();
        let mut unnamed = named("ENG-1", IssueState::Backlog, "");
        unnamed.state_name.clear();
        model.set_list(
            vec![unnamed, named("ENG-2", IssueState::Started, "Backlog")],
            Vec::new(),
        );
        assert_eq!(model.state_options().len(), 3);

        model.state = Some(StateKey::Named("Backlog".to_owned()));
        let shown: Vec<_> = model
            .shown()
            .iter()
            .map(|row| row.identifier.clone())
            .collect();
        assert_eq!(shown, ["ENG-2"]);
        model.state = Some(StateKey::Kind {
            kind: IssueState::Backlog,
        });
        let shown: Vec<_> = model
            .shown()
            .iter()
            .map(|row| row.identifier.clone())
            .collect();
        assert_eq!(shown, ["ENG-1"]);
    }

    #[test]
    fn a_saved_english_label_for_an_unnamed_state_becomes_its_type() {
        let mut model = LinearModel {
            state: Some(StateKey::Named("Backlog".to_owned())),
            ..LinearModel::default()
        };
        model.set_list(vec![named("ENG-1", IssueState::Backlog, "")], Vec::new());
        assert_eq!(
            model.state,
            Some(StateKey::Kind {
                kind: IssueState::Backlog
            })
        );

        let mut model = LinearModel {
            state: Some(StateKey::Named("Backlog".to_owned())),
            ..LinearModel::default()
        };
        model.set_list(
            vec![
                named("ENG-1", IssueState::Backlog, ""),
                named("ENG-2", IssueState::Started, "Backlog"),
            ],
            Vec::new(),
        );
        assert_eq!(model.state, Some(StateKey::Named("Backlog".to_owned())));
    }

    #[test]
    fn the_open_issue_stays_listed_though_the_filters_leave_it_out() {
        use super::OpenIssue;

        let mut model = LinearModel::default();
        let done = named("ENG-9", IssueState::Completed, "Done");
        model.set_list(
            vec![named("ENG-1", IssueState::Started, "In Progress")],
            Vec::new(),
        );
        model.state = Some(StateKey::Named("In Progress".to_owned()));
        model.open = Some(OpenIssue {
            account: done.account,
            identifier: "ENG-9".to_owned(),
        });
        assert_eq!(model.open_index(), None, "not before its detail arrives");

        model.detail = Some(ensemblr_client::integrations::LinearIssueDetail {
            issue: done,
            state_id: "done".to_owned(),
            state_name: "Done".to_owned(),
            description: None,
            comments: Vec::new(),
            cycle: None,
            branch_name: None,
        });
        // Done sorts after the started row.
        assert_eq!(model.open_index(), Some(1));
        assert_eq!(model.shown()[1].identifier, "ENG-9");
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
