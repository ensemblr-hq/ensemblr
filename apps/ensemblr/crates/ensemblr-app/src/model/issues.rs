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
use ensemblr_core::forge::{Forge, parse_issue_url};
use ensemblr_core::integrations::{
    ContainerId, IssueAccountId, IssueCapabilities, IssueState, TrackerIssue, TrackerKey,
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
    /// A GitHub or GitLab issue of a Project's repository, which opens in
    /// the Issues view by its page.
    Forge {
        label: String,
        title: String,
        url: String,
        /// The forge's own id of the issue the Workspace was made from.
        id: Option<String>,
    },
    /// Opens in the browser.
    Web {
        label: String,
        title: String,
        url: String,
    },
}

/// What names the issue to open in the Issues view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum IssueTarget {
    /// A Tracker account's, by its account and Linear identifier or Kaneo URL.
    Tracker {
        account: Option<IssueAccountId>,
        reference: String,
    },
    /// A GitHub or GitLab issue.
    Forge(forge_open::ForgeRef),
}

impl IssueTarget {
    /// The issue `account` and `reference` name: a forge's when no account is
    /// meant and the reference is an issue's page.
    pub(crate) fn of(account: Option<IssueAccountId>, reference: String) -> Self {
        if account.is_none() && parse_issue_url(&reference).is_some() {
            Self::Forge(forge_open::ForgeRef {
                url: reference,
                id: None,
            })
        } else {
            Self::Tracker { account, reference }
        }
    }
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
/// that carries no name (a forge issue, one cached before names were kept),
/// its workflow type, which is drawn in the language on screen. A forge's
/// closed issue, however it was closed, is the one choice Completed.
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
            Self::Kind { kind: issue.state }.folded()
        } else {
            Self::Named(issue.state_name.clone())
        }
    }

    /// The choice this key is one of: an unnamed Canceled state is the
    /// Closed one, which is Completed.
    pub(crate) fn folded(self) -> Self {
        match self {
            Self::Kind {
                kind: IssueState::Canceled,
            } => Self::Kind {
                kind: IssueState::Completed,
            },
            other => other,
        }
    }

    /// Whether `issue` is in the state this key names.
    pub(crate) fn matches(&self, issue: &TrackerIssue) -> bool {
        *self == Self::of(issue)
    }

    /// What the state is called on screen now.
    pub(crate) fn label(&self) -> &str {
        match self {
            Self::Named(name) => name,
            Self::Kind {
                kind: IssueState::Completed,
            } => crate::strings::integrations::forge_issues::CLOSED.get(),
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
    /// The forge the source menu picks. A field of its own, as
    /// [`Self::repository`] is, so an older release reads the rest.
    pub(crate) forge: Option<Forge>,
    /// The repository the second menu picks, by its container id.
    pub(crate) repository: Option<ContainerId>,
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
    /// A Linear identifier, an organization-scoped Kaneo issue URL or a
    /// forge issue's page.
    pub(crate) identifier: String,
}

impl OpenIssue {
    /// Returns what reads `issue`: a Linear identifier, else its page, since
    /// `#42` names an issue of every repository.
    pub(crate) fn reference(issue: &TrackerIssue) -> String {
        if matches!(issue.key, TrackerKey::Linear { .. }) {
            issue.identifier.clone()
        } else {
            issue.url.clone()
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
            Self::Forge { label, .. } | Self::Web { label, .. } => label,
        }
    }

    /// Its title.
    pub(crate) fn title(&self) -> &str {
        match self {
            Self::Linear { title, .. } | Self::Forge { title, .. } | Self::Web { title, .. } => {
                title
            }
        }
    }

    /// What the Issues view opens, `None` for a page only the browser shows.
    pub(crate) fn target(&self) -> Option<IssueTarget> {
        match self {
            Self::Linear {
                account,
                identifier,
                ..
            } => Some(IssueTarget::Tracker {
                account: *account,
                reference: identifier.clone(),
            }),
            Self::Forge { url, id, .. } => Some(IssueTarget::Forge(forge_open::ForgeRef {
                url: url.clone(),
                id: id.clone(),
            })),
            Self::Web { .. } => None,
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
    /// The forge the source menu picks; then no account is picked.
    pub(crate) forge_filter: Option<Forge>,
    /// The repository the second menu picks; then no team is picked.
    pub(crate) repository: Option<ContainerId>,
    /// What each Environment listed and found of its forge issues.
    pub(crate) forges: forge::ForgeIssues,
    /// The forge issue [`Self::detail`] holds, if it is one.
    pub(crate) forge_open: Option<forge_open::ForgeOpen>,
    /// The issue asked for, highlighted in the list.
    pub(crate) open: Option<OpenIssue>,
    /// One more each time the list scrolls to the open issue: a jump from
    /// elsewhere, such as the title band's linked issue.
    pub(crate) reveal: u64,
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
    /// Which read of the list decides.
    pub(crate) reads: reads::ListReads,
    /// One more each time the Find shortcut asks for the search box.
    pub(crate) find: u64,
    /// What the search box holds, trimmed.
    pub(crate) search: String,
    /// What Linear's search found for the latest query it answered.
    pub(crate) found: Option<Found>,
    /// A search for `search` is on its way somewhere.
    pub(crate) searching: bool,
    /// Linear's part of it is.
    pub(crate) linear_searching: bool,
    /// Latest search request; older answers are ignored.
    pub(crate) search_request: u64,
    /// A detail request is running.
    pub(crate) loading: bool,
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

    /// Takes a list answer the user waited for, in the order the surface
    /// promises, and clears the failure.
    ///
    /// # Arguments
    ///
    /// * `issues` - The rows the daemon answered.
    /// * `narrowed` - The organizations the read left out.
    pub(crate) fn set_list(&mut self, issues: Vec<TrackerIssue>, narrowed: Vec<AccountFailure>) {
        let _changed = self.take_list(issues, narrowed);
        self.kept.clear();
        self.failure = None;
    }

    /// Takes a list answer in the order the surface promises and touches
    /// nothing else: no failure clears. A quiet read's way.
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
        for issue in &issues {
            if let Some(team) = &issue.container {
                self.known_teams.insert(
                    ContainerId::from(team.id.clone()),
                    KnownTeam {
                        account: issue.account,
                        key: team.key.clone(),
                    },
                );
            }
        }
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
        let text = text.trim();
        if text != self.search {
            self.forges.clear_hits();
        }
        text.clone_into(&mut self.search);
        if self.search.is_empty() {
            self.found = None;
            self.linear_searching = false;
            self.searching = false;
        }
    }

    /// Says whether a search is still on its way somewhere.
    pub(crate) fn settle_search(&mut self) {
        self.searching = self.linear_searching || self.forges.searching();
    }

    /// Takes Linear's hits for `query`, which show while the box still
    /// holds it.
    pub(crate) fn set_found(&mut self, query: &str, issues: Vec<TrackerIssue>) {
        self.found = Some(Found {
            query: query.to_owned(),
            issues,
        });
        self.linear_searching = false;
        self.settle_search();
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
        self.forge_filter = None;
        self.repository = None;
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
    match state {
        IssueState::Started => 0,
        IssueState::Triage => 1,
        IssueState::Backlog => 2,
        IssueState::Unstarted | IssueState::Open => 3,
        IssueState::Completed => 4,
        IssueState::Canceled => 5,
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

pub(crate) mod forge;
pub(crate) mod forge_open;
pub(crate) mod origin;
pub(crate) mod pictures;
pub(crate) mod reads;
mod view;
pub(crate) use view::Listed;

#[cfg(test)]
mod forge_saved_tests;
#[cfg(test)]
pub(crate) mod forge_tests;
#[cfg(test)]
pub(crate) mod tests;
