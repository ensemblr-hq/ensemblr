//! The Issues view as plain data: its persistent filters, sorted list,
//! selection, detail and optimistic editor. I/O stays in `state::issues`.
//! Linear's own sign-in and script row are in `model::linear`.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use ensemblr_client::integrations::{
    AccountFailure, IntegrationsInfo, IssueDetail, IssueMetadata, IssueScope, KeyringState,
    TrackerAccountState, TrackerFilter, TrackerProblem,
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

/// A state the filter picks: its tracker's own name for it, or, for a row
/// that carries no name (a GitHub issue, one cached before names were kept),
/// its workflow type, which is drawn in the language on screen.
#[derive(Debug, Clone, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum StateKey {
    /// The tracker's name for the state, as its workflow has it.
    Named(String),
    /// The workflow type.
    Kind {
        /// Where the issue stands.
        kind: IssueState,
    },
}

impl PartialEq for StateKey {
    /// Returns whether `self` and `other` are one choice of the filter. Two
    /// trackers spell one state their own way, so names compare by their
    /// [`letters`]: Kaneo's "To Do" is Linear's "Todo".
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Named(name), Self::Named(other)) => letters(name).eq(letters(other)),
            (Self::Kind { kind }, Self::Kind { kind: other }) => kind == other,
            _ => false,
        }
    }
}

/// Returns what of a state's `name` tells it from another: its characters
/// in lower case, without the spaces, hyphens and underscores between words.
fn letters(name: &str) -> impl Iterator<Item = char> {
    name.chars()
        .filter(|letter| !letter.is_whitespace() && !matches!(letter, '-' | '_'))
        .flat_map(char::to_lowercase)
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

    /// Returns the key a saved label stands for once the rows, `issues`, are
    /// known: a label no row's own state carries but an unnamed row's English
    /// type name does was saved for that type.
    fn migrated(self, issues: &[TrackerIssue]) -> Self {
        let Self::Named(name) = &self else {
            return self;
        };
        let named = issues.iter().any(|issue| self.matches(issue));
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
    /// Changes delivered by the integrations feed, including row-only changes.
    pub(crate) feed_revision: u64,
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
    /// The open issue's pictures by the address its Markdown gives: the file
    /// in the daemon's private cache, or why there is none.
    pub(crate) assets: BTreeMap<String, Result<PathBuf, String>>,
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
    /// Why signing Linear in or out last failed, shown under Linear.
    pub(crate) linear_failure: Option<String>,
    /// The latest non-fatal integration notice that isn't Kaneo's.
    pub(crate) notice: Option<String>,
    /// The latest non-fatal Kaneo notice.
    pub(crate) kaneo_notice: Option<String>,
    /// Whether [`Self::kaneo_notice`] says something failed.
    pub(crate) kaneo_notice_fails: bool,
    /// The issues, by account and identifier, whose Workspace the daemon is
    /// making or opening for the New Workspace button.
    pub(crate) opening: BTreeSet<(IssueAccountId, String)>,
    /// A linked issue for a snapshot whose offline state has no detail
    /// subscription.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) linked_fixture: Option<LinkedIssue>,
}

/// Whether `problem` only paces the reads, so rows that came with it stand.
pub(crate) fn pacing(problem: &TrackerProblem) -> bool {
    matches!(
        problem,
        TrackerProblem::SyncPaused | TrackerProblem::RateLimited { .. }
    )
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
        if let Some(held) = self.info.take() {
            self.drop_stale_notices(&held, &info);
        }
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

    /// Forgets a tracker's notice once its accounts have moved past it.
    ///
    /// An account that newly connects ends its tracker's notice and Linear's
    /// sign-in failure, and a Kaneo
    /// account that goes ends Kaneo's. Losing health keeps it, since that is
    /// what the notice explains, and a removed Linear account keeps Linear's,
    /// since the sign-out's own notice arrives with the removal.
    ///
    /// # Arguments
    ///
    /// * `held` - The accounts before the push.
    /// * `next` - The accounts the push says.
    fn drop_stale_notices(&mut self, held: &IntegrationsInfo, next: &IntegrationsInfo) {
        use ensemblr_client::integrations::{KaneoAccountState, TrackerAccountState};
        let linear = |info: &IntegrationsInfo| -> Vec<_> {
            info.linear
                .iter()
                .filter(|account| account.state == TrackerAccountState::Connected)
                .map(|account| account.id)
                .collect()
        };
        let kaneo = |info: &IntegrationsInfo| -> Vec<_> {
            info.kaneo
                .iter()
                .filter(|account| account.state == KaneoAccountState::Connected)
                .map(|account| account.id)
                .collect()
        };
        let before = linear(held);
        if linear(next).iter().any(|id| !before.contains(id)) {
            self.notice = None;
            self.linear_failure = None;
        }
        let before = kaneo(held);
        let gone = held
            .kaneo
            .iter()
            .any(|account| next.kaneo.iter().all(|kept| kept.id != account.id));
        if gone || kaneo(next).iter().any(|id| !before.contains(id)) {
            self.kaneo_notice = None;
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

pub(crate) mod pictures;
mod view;

#[cfg(test)]
mod tests;
