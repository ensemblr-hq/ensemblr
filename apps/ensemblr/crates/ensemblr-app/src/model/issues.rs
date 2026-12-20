//! The Issues view as plain data: its persistent filters, sorted list,
//! selection, detail and optimistic editor. I/O stays in `state::issues`.
//! Linear's own sign-in and script row are in `model::linear`.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use ensemblr_client::integrations::{
    AccountFailure, IntegrationsInfo, IssueDetail, IssueMetadata, IssueScope, KeyringState,
    TrackerAccountState, TrackerFilter,
};
use ensemblr_core::integrations::{
    ContainerId, IssueAccountId, IssueCapabilities, IssueState, Person, TrackerIssue, TrackerKey,
};
use serde::{Deserialize, Serialize};

use crate::strings::integrations::linear as words;

/// A selected Workspace's linked issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LinkedIssue {
    /// Opens in the Issues view.
    Linear {
        account: Option<IssueAccountId>,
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

/// The Assignee filter remembered for the Issues view alone.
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

/// The Issues view state kept in the app's layout file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct IssuesSaved {
    pub(crate) filter: TrackerFilter,
    pub(crate) assignee: AssigneeFilter,
    /// The state filter: one state, or every state.
    pub(crate) state: Option<StateKey>,
}

/// A team this surface can filter by, and the organization it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KnownTeam {
    pub(crate) account: Option<IssueAccountId>,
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
    pub(crate) account: Option<IssueAccountId>,
    /// A Linear identifier or an organization-scoped Kaneo issue URL.
    pub(crate) identifier: String,
}

impl OpenIssue {
    /// Returns an organization-scoped read reference for `issue`, retaining Linear's identifier form.
    pub(crate) fn reference(issue: &TrackerIssue) -> String {
        if matches!(issue.key, TrackerKey::Kaneo { .. }) {
            issue.url.clone()
        } else {
            issue.identifier.clone()
        }
    }

    /// Whether `issue` is this one.
    pub(crate) fn is(&self, issue: &TrackerIssue) -> bool {
        (issue.identifier == self.identifier || issue.url == self.identifier)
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

/// The Issues view's app-owned state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent request in flight or mode of the surface"
)]
pub(crate) struct IssuesModel {
    /// Accounts and keyring state, as the integrations feed last said.
    pub(crate) info: Option<IntegrationsInfo>,
    /// The filters remembered for this surface.
    pub(crate) filter: TrackerFilter,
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
    /// Accounts the last read that asked Linear left out for a problem that
    /// may pass, whose rows stayed on the list; a cache-only read keeps
    /// them too, until a read that asks Linear says otherwise.
    pub(crate) kept: BTreeSet<IssueAccountId>,
    /// Accounts a read left out.
    pub(crate) narrowed: Vec<AccountFailure>,
    /// The issue open in the detail pane.
    pub(crate) detail: Option<IssueDetail>,
    /// Signature-free Linear upload URL to the daemon's private cache.
    pub(crate) assets: BTreeMap<String, PathBuf>,
    /// Editor choices by account.
    pub(crate) metadata: BTreeMap<IssueAccountId, IssueMetadata>,
    /// Accounts whose metadata was asked for, answered or not: it is asked
    /// for once, so the team filter lists every team.
    pub(crate) metadata_asked: BTreeSet<IssueAccountId>,
    /// Every team seen in a list answer or an account's metadata. The rows
    /// alone can't say: a team's pick is answered with that team's rows.
    pub(crate) known_teams: BTreeMap<ContainerId, KnownTeam>,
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
    /// Latest quiet list read; an older quiet answer is ignored.
    pub(crate) quiet_request: u64,
    /// The latest quiet list read asks Linear, and has not answered yet.
    pub(crate) quiet_remote: bool,
    /// A cache-only read was asked for while a read that asks Linear was on
    /// its way; it runs once that answer lands.
    pub(crate) cache_pending: bool,
    /// Latest quiet read of the open issue; an older quiet answer is ignored.
    pub(crate) quiet_detail_request: u64,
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
    /// The issues, by account and identifier, whose Workspace the daemon is
    /// making or opening for the New Workspace button.
    pub(crate) opening: BTreeSet<(IssueAccountId, String)>,
    /// A linked issue for a snapshot whose offline state has no detail
    /// subscription.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) linked_fixture: Option<LinkedIssue>,
}

impl IssuesModel {
    /// Whether the daemon is making or opening the Workspace of `identifier`
    /// in `account`.
    pub(crate) fn is_opening(&self, account: IssueAccountId, identifier: &str) -> bool {
        self.opening.contains(&(account, identifier.to_owned()))
    }

    /// Returns whether any Tracker account is known on this computer.
    pub(crate) fn connected(&self) -> bool {
        self.info
            .as_ref()
            .is_some_and(|info| !info.linear.is_empty() || !info.kaneo.is_empty())
    }

    /// Whether at least one Tracker account works now: an account that must
    /// sign in again is on this computer but reads nothing.
    pub(crate) fn any_connected(&self) -> bool {
        self.info.as_ref().is_some_and(|info| {
            info.linear
                .iter()
                .any(|account| account.state == TrackerAccountState::Connected)
                || info.kaneo.iter().any(|account| {
                    account.state == ensemblr_client::integrations::KaneoAccountState::Connected
                })
        })
    }

    /// Whether rows, a detail or a hit of `account` may be shown: it is
    /// connected, or no account is meant, or the accounts aren't known yet.
    /// An answer for an account that signed out or must sign in again is
    /// refused by it.
    pub(crate) fn allows(&self, account: Option<IssueAccountId>) -> bool {
        let (Some(info), Some(account)) = (&self.info, account) else {
            return true;
        };
        info.linear
            .iter()
            .any(|held| held.id == account && held.state == TrackerAccountState::Connected)
            || info.kaneo.iter().any(|held| {
                IssueAccountId::from(held.id) == account
                    && held.state == ensemblr_client::integrations::KaneoAccountState::Connected
            })
    }

    /// Whether the accounts are unknown yet or `account` is one of them,
    /// connected or not.
    fn has(&self, account: IssueAccountId) -> bool {
        self.info.as_ref().is_none_or(|info| {
            info.linear.iter().any(|held| held.id == account)
                || info
                    .kaneo
                    .iter()
                    .any(|held| IssueAccountId::from(held.id) == account)
        })
    }

    /// Takes the accounts the daemon reports. What belongs to an account
    /// that is gone or must sign in again goes: its rows and search hits,
    /// the issue open in the pane, and, for a signed-out account, the
    /// organization filter naming it. Answers on their way for it are
    /// refused by `allows` and `take_list`.
    ///
    /// # Arguments
    ///
    /// * `info` - The accounts and keyring state, as the integrations feed says.
    pub(crate) fn set_info(&mut self, info: IntegrationsInfo) {
        self.info = Some(info);
        let issues = std::mem::take(&mut self.issues);
        self.issues = issues
            .into_iter()
            .filter(|row| self.allows(row.account))
            .collect();
        let narrowed = std::mem::take(&mut self.narrowed);
        self.narrowed = narrowed
            .into_iter()
            .filter(|failure| self.has(failure.account))
            .collect();
        if let Some(mut found) = self.found.take() {
            found.issues.retain(|row| self.allows(row.account));
            self.found = Some(found);
        }
        if self
            .filter
            .account
            .is_some_and(|account| !self.has(account))
        {
            self.filter.account = None;
            self.filter.team = None;
        }
        let detail_lost = self
            .detail
            .as_ref()
            .is_some_and(|detail| !self.allows(detail.issue.account));
        let open_lost = self
            .open
            .as_ref()
            .is_some_and(|open| !self.allows(open.account));
        if detail_lost || open_lost {
            self.detail_request = self.detail_request.wrapping_add(1);
            self.detail = None;
            self.open = None;
            self.editing = false;
            self.loading = false;
        }
    }

    /// Returns the signed-in people across Tracker accounts for "assigned to me".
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
            .chain(
                self.info
                    .iter()
                    .flat_map(|info| info.kaneo.iter())
                    .map(|account| account.user.clone()),
            )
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

    /// Takes a list answer a request waited for, in the order the surface
    /// promises, and ends the spinners that waited for it.
    ///
    /// # Arguments
    ///
    /// * `issues` - The rows the daemon answered.
    /// * `narrowed` - The organizations the read left out.
    pub(crate) fn set_list(&mut self, issues: Vec<TrackerIssue>, narrowed: Vec<AccountFailure>) {
        let _changed = self.take_list(issues, narrowed);
        self.kept.clear();
        self.loading = false;
        self.refreshing = false;
        self.failure = None;
    }

    /// Takes a list answer in the order the surface promises and touches
    /// nothing else: no spinner ends, no failure clears. A quiet read's way.
    ///
    /// # Arguments
    ///
    /// * `issues` - The rows the daemon answered.
    /// * `narrowed` - The organizations the read left out.
    ///
    /// # Returns
    ///
    /// Whether the rows or the left-out organizations differ from the ones held.
    pub(crate) fn take_list(
        &mut self,
        mut issues: Vec<TrackerIssue>,
        mut narrowed: Vec<AccountFailure>,
    ) -> bool {
        issues.retain(|row| self.allows(row.account));
        narrowed.retain(|failure| self.has(failure.account));
        issues.sort_by(order);
        for team in issues.iter().filter_map(|issue| {
            issue
                .container
                .as_ref()
                .map(|team| (issue.account, team.id.clone(), team.key.clone()))
        }) {
            let (account, id, key) = team;
            self.known_teams
                .insert(ContainerId::from(id), KnownTeam { account, key });
        }
        self.state = self.state.take().map(|state| state.migrated(&issues));
        let changed = self.issues != issues || self.narrowed != narrowed;
        self.issues = issues;
        self.narrowed = narrowed;
        changed
    }

    /// Takes an account's editor choices; its teams join the team filter.
    pub(crate) fn set_metadata(&mut self, account: IssueAccountId, metadata: IssueMetadata) {
        for team in &metadata.containers {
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
        self.filter = TrackerFilter {
            account: None,
            team: None,
            scope: IssueScope::Window,
        };
        self.assignee = AssigneeFilter::All;
        self.state = None;
        self.drop_search_hits();
    }

    /// Whether any filter is narrowed from its default.
    pub(crate) fn filtered(&self) -> bool {
        self.filter != TrackerFilter::default()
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
    pub(crate) fn account_options(&self) -> Vec<(Option<IssueAccountId>, String)> {
        let accounts = self.info.iter().flat_map(|info| info.linear.iter());
        std::iter::once((None, words::ALL_ORGANIZATIONS.to_string()))
            .chain(
                accounts
                    .map(|account| (Some(account.id.into()), account.organization_name.clone())),
            )
            .chain(
                self.info
                    .iter()
                    .flat_map(|info| info.kaneo.iter())
                    .map(|account| {
                        (
                            Some(account.id.into()),
                            crate::strings::integrations::kaneo::account_name(account),
                        )
                    }),
            )
            .collect()
    }

    /// Whether the account filter shows: it has two accounts to choose
    /// between, and with one it would only repeat the title.
    pub(crate) fn offers_account_filter(&self) -> bool {
        self.info
            .as_ref()
            .is_some_and(|info| info.linear.len() + info.kaneo.len() > 1)
    }

    /// Where the account filter stands in [`Self::account_options`].
    pub(crate) fn account_position(&self) -> usize {
        self.account_options()
            .iter()
            .position(|(account, _)| *account == self.filter.account)
            .unwrap_or(0)
    }

    /// Whether `account` can do what `capability` reads off its
    /// [`IssueCapabilities`]. No account meant, the list of every account:
    /// whether any account can. An account that isn't known yet is taken
    /// to, as [`Self::allows`] takes it to be allowed.
    ///
    /// # Arguments
    ///
    /// * `account` - The account whose rows the control is for, or none for every account's.
    /// * `capability` - Reads one bool off the account's capabilities.
    pub(crate) fn offers(
        &self,
        account: Option<IssueAccountId>,
        capability: fn(&IssueCapabilities) -> bool,
    ) -> bool {
        let Some(info) = &self.info else {
            return true;
        };
        let accounts: Vec<_> = info
            .linear
            .iter()
            .map(|held| (IssueAccountId::from(held.id), &held.capabilities))
            .chain(
                info.kaneo
                    .iter()
                    .map(|held| (IssueAccountId::from(held.id), &held.capabilities)),
            )
            .collect();
        match account {
            Some(wanted) => accounts
                .iter()
                .find(|(id, _)| *id == wanted)
                .is_none_or(|(_, held)| capability(held)),
            None => accounts.is_empty() || accounts.iter().any(|(_, held)| capability(held)),
        }
    }

    /// [`Self::offers`] for the list the account filter shows now.
    pub(crate) fn offers_in_view(&self, capability: fn(&IssueCapabilities) -> bool) -> bool {
        self.offers(self.filter.account, capability)
    }

    /// What the search box holds, while the list's accounts can search.
    pub(crate) fn search_text(&self) -> &str {
        if self.offers_in_view(|capabilities| capabilities.search) {
            &self.search
        } else {
            ""
        }
    }

    /// Picks the organization filter; the team filter starts again.
    pub(crate) fn set_account(&mut self, account: Option<IssueAccountId>) {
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

    /// The team filter's choices: every team of the chosen organization (or
    /// of each), as the rows and the organizations' metadata have shown
    /// them, so a pick never narrows the menu.
    pub(crate) fn team_options(&self) -> Vec<(Option<ContainerId>, String)> {
        let teams = self
            .known_teams
            .iter()
            .filter(|(_, team)| self.filter.account.is_none_or(|a| team.account == Some(a)))
            .filter(|(_, team)| {
                team.account.is_none_or(|id| {
                    self.info.as_ref().is_none_or(|info| {
                        info.linear.iter().any(|account| account.id == id)
                            || info
                                .kaneo
                                .iter()
                                .any(|account| IssueAccountId::from(account.id) == id)
                    })
                })
            })
            .map(|(id, team)| {
                let organization = team
                    .account
                    .and_then(|id| {
                        self.info
                            .as_ref()
                            .and_then(|info| info.linear.iter().find(|account| account.id == id))
                            .map(|account| account.organization_name.as_str())
                    })
                    .or_else(|| {
                        self.issues
                            .iter()
                            .find(|issue| {
                                issue
                                    .container
                                    .as_ref()
                                    .is_some_and(|team| team.id == id.as_str())
                            })
                            .and_then(|issue| issue.owner.as_ref().map(|owner| owner.name.as_str()))
                    });
                (id, (team.key.as_str(), organization))
            });
        std::iter::once((None, words::ALL_TEAMS.to_string()))
            .chain(
                super::trackers::labelled_teams(teams)
                    .into_iter()
                    .map(|team| (Some(team.id), team.label)),
            )
            .collect()
    }

    /// Picks the team filter.
    pub(crate) fn set_team(&mut self, team: Option<ContainerId>) {
        self.filter.team = team;
        self.drop_search_hits();
    }

    /// Returns the selected team filter's label, as shown in its menu.
    pub(crate) fn team_label(&self) -> String {
        if self.filter.team.is_none() {
            return words::ALL_TEAMS.to_string();
        }
        self.team_options()
            .into_iter()
            .find(|(id, _)| id == &self.filter.team)
            .map_or_else(|| words::TEAM.to_string(), |(_, label)| label)
    }

    /// The issue window's compact label.
    pub(crate) fn scope_label(&self) -> &'static str {
        words::scope(self.filter.scope)
    }

    /// Rows after this surface's Assignee and state choices, and the open
    /// issue in its place though they leave it out, so the list always
    /// shows what the detail reads. Each issue is the freshest copy the
    /// list, the search and the open detail hold.
    pub(crate) fn shown(&self) -> Vec<&TrackerIssue> {
        let merged = self.merged_rows();
        let mut shown = self.filtered_rows(&merged);
        if let Some(open) = self.open_issue()
            && !shown.iter().any(|row| row.key == open.key)
        {
            let issue = merged
                .iter()
                .find(|row| row.key == open.key)
                .copied()
                .unwrap_or(open);
            let at = shown.partition_point(|row| order(row, issue).is_le());
            shown.insert(at, issue);
        }
        shown
    }

    /// The open detail's issue, while it is the one asked for.
    fn open_issue(&self) -> Option<&TrackerIssue> {
        self.detail
            .as_ref()
            .map(|detail| &detail.issue)
            .filter(|issue| self.open.as_ref().is_some_and(|open| open.is(issue)))
    }

    /// Linear's hits for what the box holds now.
    fn hits(&self) -> &[TrackerIssue] {
        self.found
            .as_ref()
            .filter(|found| !self.search_text().is_empty() && found.query == self.search)
            .map(|found| found.issues.as_slice())
            .unwrap_or_default()
    }

    /// The list's rows, Linear's hits and the open detail's issue as one
    /// set by issue key, each key's copy the one updated last (the list's
    /// on a tie), in the list's order.
    fn merged_rows(&self) -> Vec<&TrackerIssue> {
        let mut at: HashMap<&TrackerKey, usize> = HashMap::new();
        let mut rows: Vec<&TrackerIssue> = Vec::new();
        for issue in self
            .issues
            .iter()
            .chain(self.hits())
            .chain(self.open_issue())
        {
            if let Some(&index) = at.get(&issue.key) {
                if let Some(held) = rows.get_mut(index)
                    && issue.updated_at > held.updated_at
                {
                    *held = issue;
                }
            } else {
                at.insert(&issue.key, rows.len());
                rows.push(issue);
            }
        }
        rows.sort_by(|left, right| order(left, right));
        rows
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

    /// The rows of `merged` the search, the state filter and the Assignee
    /// filter let through: what matches the box's words, and Linear's hits
    /// for them.
    fn filtered_rows<'a>(&self, merged: &[&'a TrackerIssue]) -> Vec<&'a TrackerIssue> {
        let hits: HashSet<&TrackerKey> = self.hits().iter().map(|hit| &hit.key).collect();
        let search = self.search_text();
        let assignee = if self.offers_in_view(|capabilities| capabilities.assignee_filter) {
            self.assignee
        } else {
            AssigneeFilter::All
        };
        merged
            .iter()
            .copied()
            .filter(|issue| {
                search.is_empty() || hits.contains(&issue.key) || matches_search(search, issue)
            })
            .filter(|issue| {
                self.filter
                    .account
                    .is_none_or(|account| issue.account == Some(account))
            })
            .filter(|issue| self.state.as_ref().is_none_or(|state| state.matches(issue)))
            .filter(|issue| match assignee {
                AssigneeFilter::All => true,
                AssigneeFilter::Me => issue.assignee.as_ref().is_some_and(|person| {
                    issue.account.is_some_and(|id| {
                        self.info.as_ref().is_some_and(|info| {
                            info.linear.iter().any(|account| {
                                account.id == id
                                    && !account.viewer_id.is_empty()
                                    && account.viewer_id == person.id
                            }) || info.kaneo.iter().any(|account| {
                                IssueAccountId::from(account.id) == id
                                    && account.user.id == person.id
                            })
                        })
                    })
                }),
                AssigneeFilter::Unassigned => issue.assignee.is_none(),
            })
            .collect()
    }

    /// The selected issue's account, if the detail is loaded.
    pub(crate) fn selected_account(&self) -> Option<IssueAccountId> {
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

/// Returns the display ordering rank of `state`.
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
    /// [`IssuesModel::draft`] when it was sent.
    pub(crate) draft: u64,
}

#[cfg(test)]
mod tests;
