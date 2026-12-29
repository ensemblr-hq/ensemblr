//! What the Issues list shows of the model under its filters and search.

use std::sync::Arc;

use ensemblr_core::forge::ForgeIssue;

use super::forge::ForgeRow;
use super::origin::{IssueOrigin, forge_of};
use super::{
    AssigneeFilter, ContainerId, HashMap, HashSet, IssueAccountId, IssueCapabilities, IssuesModel,
    IssuesSaved, StateKey, TrackerFilter, TrackerIssue, TrackerKey, matches_search, order,
    state_rank, words,
};

impl IssuesModel {
    /// Whether any filter is narrowed from its default.
    pub(crate) fn filtered(&self) -> bool {
        self.filter != TrackerFilter::default()
            || self.assignee != AssigneeFilter::All
            || self.state.is_some()
            || self.forge_filter.is_some()
            || self.repository.is_some()
    }

    /// The filters as the layout file keeps them.
    pub(crate) fn saved(&self) -> IssuesSaved {
        IssuesSaved {
            filter: self.filter.clone(),
            assignee: self.assignee,
            state: self.state.clone(),
            forge: self.forge_filter,
            repository: self.repository.clone(),
        }
    }

    /// Takes the filters the layout file kept. A closed state an older
    /// release saved by its reason is the one Closed choice now.
    pub(crate) fn restore(&mut self, saved: IssuesSaved) {
        self.filter = saved.filter;
        self.assignee = saved.assignee;
        self.state = saved.state.map(StateKey::folded);
        self.forge_filter = saved.forge;
        self.repository = saved.repository;
    }

    /// The state filter's choices: every state, then each state the rows
    /// are in by its name, in workflow order, and the chosen one though
    /// no row is in it now. A state its trackers spell differently is one
    /// choice, under the spelling that sorts first, so it doesn't change
    /// with the order of the rows.
    pub(crate) fn state_options(&self) -> Vec<(Option<StateKey>, String)> {
        let mut ranked: Vec<(StateKey, u8)> = Vec::new();
        for (key, rank) in self
            .issues
            .iter()
            .chain(self.forges.rows().iter().map(|row| &row.issue))
            .filter(|issue| self.picked(issue))
            .map(|issue| (StateKey::of(issue), state_rank(issue.state)))
            .chain(self.state.clone().map(|chosen| (chosen, u8::MAX)))
        {
            match ranked.iter_mut().find(|(held, _)| *held == key) {
                Some((held, first)) => {
                    *first = rank.min(*first);
                    if key.label() < held.label() {
                        *held = key;
                    }
                }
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
            .chain(self.info.iter().flat_map(|info| {
                info.kaneo.iter().map(|account| {
                    (
                        Some(account.id.into()),
                        crate::strings::integrations::kaneo::account_name(account, &info.kaneo),
                    )
                })
            }))
            .collect()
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
        match self.origin() {
            IssueOrigin::Account(account) => self.offers(Some(account), capability),
            IssueOrigin::Forge(_) => capability(&IssueCapabilities::FORGE),
            IssueOrigin::All if self.forges.repositories().is_empty() => {
                self.offers(None, capability)
            }
            IssueOrigin::All => {
                capability(&IssueCapabilities::FORGE)
                    || (self.connected() && self.offers(None, capability))
            }
        }
    }

    /// What the search box holds, while the list's accounts can search.
    pub(crate) fn search_text(&self) -> &str {
        if self.offers_in_view(|capabilities| capabilities.search) {
            &self.search
        } else {
            ""
        }
    }

    /// A filter change leaves the hits, and any answer on its way, stale.
    pub(super) fn drop_search_hits(&mut self) {
        self.found = None;
        self.forges.clear_hits();
        self.linear_searching = false;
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
            .filter(|(_, team)| team.account.is_none_or(|id| self.has(id)))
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
                super::super::trackers::labelled_teams(teams)
                    .into_iter()
                    .map(|team| (Some(team.id), team.label)),
            )
            .collect()
    }

    /// Picks the team filter.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn set_team(&mut self, team: Option<ContainerId>) {
        self.filter.team = team;
        self.repository = None;
        self.drop_search_hits();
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
        if let Some(open) = self.open_row(&merged)
            && !shown.iter().any(|row| std::ptr::eq(*row, open))
        {
            let at = shown.partition_point(|row| order(row, open).is_le());
            shown.insert(at, open);
        }
        shown
    }

    /// [`Self::shown`] owned, for a list that draws later: a forge row is
    /// shared, so drawing copies none of them.
    pub(crate) fn shown_listed(&self) -> Vec<Listed> {
        let forges: HashMap<*const TrackerIssue, &Arc<ForgeRow>> = self
            .forges
            .rows()
            .iter()
            .map(|row| (std::ptr::from_ref(&row.issue), row))
            .collect();
        self.shown()
            .into_iter()
            .map(|issue| {
                forges.get(&std::ptr::from_ref(issue)).map_or_else(
                    || Listed::Copy(Box::new(issue.clone())),
                    |row| Listed::Forge(Arc::clone(row)),
                )
            })
            .collect()
    }

    /// The row that stands for the open issue: the freshest copy, among
    /// `merged` for an account's, and by the forge's id for a forge's.
    fn open_row<'a>(&'a self, merged: &[&'a TrackerIssue]) -> Option<&'a TrackerIssue> {
        let open = self.open_issue()?;
        if forge_of(open).is_none() {
            return merged
                .iter()
                .find(|row| row.key == open.key)
                .copied()
                .or(Some(open));
        }
        let key = self.held_forge().and_then(|held| held.key());
        key.and_then(|key| {
            self.forges
                .rows()
                .iter()
                .find(|row| is_open_forge(&key, row))
        })
        .filter(|row| open.updated_at <= row.issue.updated_at)
        .map(|row| &row.issue)
        .or(Some(open))
    }

    /// The open detail's issue, while it is the one asked for.
    pub(super) fn open_issue(&self) -> Option<&TrackerIssue> {
        self.detail
            .as_ref()
            .map(|detail| &detail.issue)
            .filter(|issue| self.open.as_ref().is_some_and(|open| open.is(issue)))
    }

    /// Linear's hits for what the box holds now.
    pub(super) fn hits(&self) -> &[TrackerIssue] {
        self.found
            .as_ref()
            .filter(|found| !self.search_text().is_empty() && found.query == self.search)
            .map(|found| found.issues.as_slice())
            .unwrap_or_default()
    }

    /// The accounts' rows, Linear's hits and the open detail's issue as one
    /// set by issue key, each key's copy the one updated last, then the forge
    /// rows, merged already, all in the list's order. On a tie the copy of the
    /// account picked wins, then the assignee's own listing, which two
    /// accounts of one organization give in any order, then the list's.
    pub(super) fn merged_rows(&self) -> Vec<&TrackerIssue> {
        let mut at: HashMap<&TrackerKey, usize> = HashMap::new();
        let mut rows: Vec<&TrackerIssue> = Vec::new();
        for issue in self
            .issues
            .iter()
            .chain(self.hits())
            .chain(self.open_issue().filter(|open| forge_of(open).is_none()))
        {
            if let Some(&index) = at.get(&issue.key) {
                if let Some(held) = rows.get_mut(index)
                    && (&issue.updated_at, self.preference(issue))
                        > (&held.updated_at, self.preference(held))
                {
                    *held = issue;
                }
            } else {
                at.insert(&issue.key, rows.len());
                rows.push(issue);
            }
        }
        let open = self.open_issue().filter(|open| forge_of(open).is_some());
        let stands = open.and_then(|_| self.open_row(&[]));
        let key = open.and_then(|_| self.held_forge().and_then(|held| held.key()));
        rows.extend(
            self.forges
                .rows()
                .iter()
                .filter(|row| key.as_ref().is_none_or(|key| !is_open_forge(key, row)))
                .map(|row| &row.issue),
        );
        rows.extend(stands);
        rows.sort_by(|left, right| order(left, right));
        rows
    }

    /// How much [`Self::merged_rows`] wants `issue`'s copy over another
    /// one as new: of the account picked, then the assignee's own.
    fn preference(&self, issue: &TrackerIssue) -> (bool, bool) {
        let picked = self
            .filter
            .account
            .is_none_or(|account| issue.account == Some(account));
        (picked, issue.is_mine())
    }

    /// Where the open issue is among `shown`'s rows.
    pub(crate) fn open_index(&self) -> Option<usize> {
        let open = self.open.as_ref()?;
        self.shown().iter().position(|issue| open.is(issue))
    }

    /// The rows of `merged` the search, the state filter and the Assignee
    /// filter let through: what matches the box's words, and Linear's hits
    /// for them.
    pub(super) fn filtered_rows<'a>(&self, merged: &[&'a TrackerIssue]) -> Vec<&'a TrackerIssue> {
        let found = self.forges.rows().iter().filter(|row| row.hit);
        let hits: HashSet<&TrackerKey> = self
            .hits()
            .iter()
            .chain(found.map(|row| &row.issue))
            .map(|hit| &hit.key)
            .collect();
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
            .filter(|issue| self.picked(issue))
            .filter(|issue| self.state.as_ref().is_none_or(|state| state.matches(issue)))
            .filter(|issue| match assignee {
                AssigneeFilter::All => true,
                AssigneeFilter::Me => issue.is_mine(),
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

#[cfg(test)]
mod tests {
    use ensemblr_core::integrations::TrackerIssue;

    use super::{AssigneeFilter, IssuesModel};
    use crate::model::issues::tests::issue;

    #[test]
    fn me_is_the_assignees_own_listing_of_an_issue_two_accounts_list() {
        let listed = |viewer: &str, account: &str| TrackerIssue {
            assignee: Some(ensemblr_core::integrations::Person {
                id: "b".to_owned(),
                name: "B".to_owned(),
            }),
            viewer: Some(viewer.to_owned()),
            account: Some(account.parse().unwrap()),
            ..issue("ENG-1", "2026-03-01T00:00:00Z")
        };
        let a = listed("a", "00000000-0000-0000-0000-000000000001");
        let b = listed("b", "00000000-0000-0000-0000-000000000002");
        for order in [vec![a.clone(), b.clone()], vec![b.clone(), a.clone()]] {
            let mut model = IssuesModel {
                assignee: AssigneeFilter::Me,
                ..IssuesModel::default()
            };
            model.set_list(order, Vec::new());
            let merged = model.merged_rows();
            let shown = model.filtered_rows(&merged);
            assert_eq!(shown.len(), 1);
            assert_eq!(shown[0].account, b.account);

            model.filter.account = a.account;
            let merged = model.merged_rows();
            assert_eq!(merged[0].account, a.account, "within the account picked");
        }
    }
}

/// Whether `row` is the open forge issue `open`, by the forge's id first.
fn is_open_forge(open: &ForgeIssue, row: &ForgeRow) -> bool {
    row.key.as_ref().is_some_and(|row| open.is(row))
}

/// One row of the list as a draw keeps it.
#[derive(Debug, Clone)]
pub(crate) enum Listed {
    /// A GitHub or GitLab row, shared with the model.
    Forge(Arc<ForgeRow>),
    /// A Tracker account's row, or the open issue's detail.
    Copy(Box<TrackerIssue>),
}

impl std::ops::Deref for Listed {
    type Target = TrackerIssue;

    /// The issue the row shows.
    fn deref(&self) -> &TrackerIssue {
        match self {
            Self::Forge(row) => &row.issue,
            Self::Copy(issue) => issue,
        }
    }
}
