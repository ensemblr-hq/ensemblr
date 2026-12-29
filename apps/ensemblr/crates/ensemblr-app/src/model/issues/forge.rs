//! The GitHub and GitLab issues each Environment listed and found of its
//! Projects' repositories (ADR 0314), and the one list the view draws them
//! from. Account issues are stored apart, in [`IssuesModel`](super::IssuesModel).

use std::collections::{BTreeMap, HashMap};

use ensemblr_client::integrations::{ForgeIssueList, ForgeRepository, SourceFreshness};
use ensemblr_core::EnvironmentId;
use ensemblr_core::forge::{ForgeLink, parse_issue_url};
use ensemblr_core::integrations::{ContainerId, TrackerIssue};

use super::order;

/// One issue of the merged list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ForgeRow {
    /// The Environment whose copy this is.
    pub(crate) env: EnvironmentId,
    /// The forge's own id (ADR 0271).
    pub(crate) id: Option<String>,
    /// The issue, with no Tracker account.
    pub(crate) issue: TrackerIssue,
    /// Whether the search box's words found it.
    pub(crate) hit: bool,
}

/// What one Environment that may be asked has answered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Held {
    /// The number of the latest list read sent.
    asked: u64,
    /// The number of the read whose answer is held: one as old is dropped.
    taken: u64,
    list: Option<ForgeIssueList>,
    /// Why the latest list read failed; the rows of the one before stay.
    failure: Option<String>,
    /// What the search box's words found.
    hits: Option<ForgeIssueList>,
    search_failure: Option<String>,
    searching: bool,
}

/// The forge issues of every Environment that may be asked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ForgeIssues {
    held: BTreeMap<EnvironmentId, Held>,
    /// This Machine's, whose copy wins a tie.
    own: Option<EnvironmentId>,
    /// The number of the latest read of any Environment.
    last: u64,
    /// Every Environment's rows and hits, one per issue, in the list's order.
    rows: Vec<ForgeRow>,
}

/// Where each issue already merged stands, by the two things
/// [`ForgeIssue::is`](ensemblr_core::forge::ForgeIssue::is) matches.
#[derive(Default)]
struct Index {
    ids: HashMap<(String, String), usize>,
    pages: HashMap<ForgeLink, Vec<usize>>,
}

impl Index {
    /// Where the issue of `page` and `id` is among `rows`: the same id on
    /// its host, or the same page while one of the two ids is unknown. Two
    /// known ids are never one issue by page.
    fn find(&self, rows: &[ForgeRow], page: &ForgeLink, id: Option<&String>) -> Option<usize> {
        let same_page = self.pages.get(page).into_iter().flatten().copied();
        match id {
            Some(id) => self
                .ids
                .get(&(page.host.clone(), id.clone()))
                .copied()
                .or_else(|| {
                    same_page
                        .into_iter()
                        .find(|&at| rows.get(at).is_some_and(|row| row.id.is_none()))
                }),
            None => same_page.into_iter().next(),
        }
    }

    /// Records that the row at `at` is known by `page` and `id`.
    fn add(&mut self, at: usize, page: ForgeLink, id: Option<&String>) {
        if let Some(id) = id {
            self.ids.insert((page.host.clone(), id.clone()), at);
        }
        let held = self.pages.entry(page).or_default();
        if !held.contains(&at) {
            held.push(at);
        }
    }
}

impl ForgeIssues {
    /// Forgets the Environments not among `ready`, every one that follows its
    /// daemon: what one listed and found goes, and no answer it was asked for
    /// before counts.
    ///
    /// # Returns
    ///
    /// Those that left.
    pub(crate) fn retain(&mut self, ready: &[EnvironmentId]) -> Vec<EnvironmentId> {
        let left: Vec<_> = self
            .held
            .keys()
            .filter(|env| !ready.contains(env))
            .copied()
            .collect();
        for env in &left {
            self.held.remove(env);
        }
        if !left.is_empty() {
            self.rebuild();
        }
        left
    }

    /// Takes in the Environments of `ready` not known yet, `own` being this
    /// Machine's.
    ///
    /// # Returns
    ///
    /// Those that are new.
    pub(crate) fn admit(
        &mut self,
        ready: &[EnvironmentId],
        own: EnvironmentId,
    ) -> Vec<EnvironmentId> {
        let arrived: Vec<_> = ready
            .iter()
            .filter(|env| !self.held.contains_key(env))
            .copied()
            .collect();
        for env in &arrived {
            let held = Held {
                asked: self.last,
                taken: self.last,
                ..Held::default()
            };
            self.held.insert(*env, held);
        }
        if self.own.replace(own) != Some(own) {
            self.rebuild();
        }
        arrived
    }

    /// Numbers a list read of `env`, or `None` when it may not be asked.
    pub(crate) fn begin_read(&mut self, env: EnvironmentId) -> Option<u64> {
        let held = self.held.get_mut(&env)?;
        self.last += 1;
        held.asked = self.last;
        Some(self.last)
    }

    /// Takes the answer of list read `number` of `env`, unless a later read
    /// answered first or the Environment left since.
    ///
    /// # Returns
    ///
    /// Whether anything shown changed.
    pub(crate) fn take_list(
        &mut self,
        env: EnvironmentId,
        number: u64,
        answer: Result<ForgeIssueList, String>,
    ) -> bool {
        let Some(held) = self.held.get_mut(&env) else {
            return false;
        };
        if number <= held.taken {
            return false;
        }
        held.taken = number;
        match answer {
            Ok(list) => {
                let changed = held.failure.take().is_some() || held.list.as_ref() != Some(&list);
                if held.list.as_ref() != Some(&list) {
                    held.list = Some(list);
                    self.rebuild();
                }
                changed
            }
            Err(failure) => {
                held.failure = Some(failure);
                true
            }
        }
    }

    /// Marks `envs` as being searched, and no other.
    pub(crate) fn begin_search(&mut self, envs: &[EnvironmentId]) {
        for (env, held) in &mut self.held {
            held.searching = envs.contains(env);
            if held.searching {
                held.search_failure = None;
            }
        }
    }

    /// Takes what `env` found. The caller drops a stale search's answer.
    pub(crate) fn take_hits(&mut self, env: EnvironmentId, answer: Result<ForgeIssueList, String>) {
        let Some(held) = self.held.get_mut(&env) else {
            return;
        };
        held.searching = false;
        match answer {
            Ok(list) => {
                held.hits = Some(list);
                self.rebuild();
            }
            Err(failure) => held.search_failure = Some(failure),
        }
    }

    /// Forgets the hits, failures and pending answers of the search.
    pub(crate) fn clear_hits(&mut self) {
        let mut had = false;
        for held in self.held.values_mut() {
            had |= held.hits.take().is_some();
            held.search_failure = None;
            held.searching = false;
        }
        if had {
            self.rebuild();
        }
    }

    /// Whether a search of some Environment is on its way.
    pub(crate) fn searching(&self) -> bool {
        self.held.values().any(|held| held.searching)
    }

    /// Every issue listed or found, one per issue, in the list's order.
    pub(crate) fn rows(&self) -> &[ForgeRow] {
        &self.rows
    }

    /// Every repository listed, one each, an empty or failed one included.
    pub(crate) fn repositories(&self) -> Vec<&ForgeRepository> {
        let mut held: BTreeMap<&str, &ForgeRepository> = BTreeMap::new();
        for repository in self
            .held
            .values()
            .filter_map(|held| held.list.as_ref())
            .flat_map(|list| &list.repositories)
        {
            held.entry(repository.container.id.as_str())
                .or_insert(repository);
        }
        held.into_values().collect()
    }

    /// Where each Project's source stands, for the banners.
    #[cfg_attr(not(test), expect(dead_code, reason = "the view's banners read it"))]
    pub(crate) fn sources(&self) -> Vec<SourceFreshness> {
        self.held
            .values()
            .flat_map(|held| held.list.iter().chain(&held.hits))
            .flat_map(|list| list.sources.iter().cloned())
            .collect()
    }

    /// The repositories with more open issues than are listed.
    pub(crate) fn cut(&self) -> Vec<&ContainerId> {
        let mut cut: Vec<_> = self
            .held
            .values()
            .filter_map(|held| held.list.as_ref())
            .flat_map(|list| &list.cut)
            .collect();
        cut.sort();
        cut.dedup();
        cut
    }

    /// The Environments whose list or search request failed, with why.
    #[cfg_attr(not(test), expect(dead_code, reason = "the view's banners read it"))]
    pub(crate) fn failures(&self) -> Vec<(EnvironmentId, &str)> {
        self.held
            .iter()
            .flat_map(|(env, held)| {
                held.failure
                    .iter()
                    .chain(&held.search_failure)
                    .map(move |failure| (*env, failure.as_str()))
            })
            .collect()
    }

    /// Whether a list read is on its way somewhere.
    #[cfg_attr(not(test), expect(dead_code, reason = "the Refresh button reads it"))]
    pub(crate) fn reading(&self) -> bool {
        self.held.values().any(|held| held.asked > held.taken)
    }

    /// Whether no Environment has listed anything yet and one is being asked.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the view's loading state reads it")
    )]
    pub(crate) fn loading(&self) -> bool {
        self.reading() && self.held.values().all(|held| held.list.is_none())
    }

    /// Whether every Environment that may be asked has listed its
    /// repositories, so one none of them names exists no more.
    pub(crate) fn all_listed(&self) -> bool {
        !self.held.is_empty() && self.held.values().all(|held| held.list.is_some())
    }

    /// The Environments to search for a repository of `fits`: those that list
    /// one, and those that have not listed yet.
    pub(crate) fn searchable(&self, fits: impl Fn(&ForgeRepository) -> bool) -> Vec<EnvironmentId> {
        self.held
            .iter()
            .filter(|(_, held)| {
                held.list
                    .as_ref()
                    .is_none_or(|list| list.repositories.iter().any(&fits))
            })
            .map(|(env, _)| *env)
            .collect()
    }

    /// The row whose page is `url`.
    pub(crate) fn row_at(&self, url: &str) -> Option<&ForgeRow> {
        let page = parse_issue_url(url)?;
        self.rows
            .iter()
            .find(|row| parse_issue_url(&row.issue.url).as_ref() == Some(&page))
    }

    /// The Environments to ask for the issue whose page is `url`, the
    /// likeliest first: the one whose row it is, those with its repository,
    /// then the rest, this Machine first among equals.
    pub(crate) fn candidates(&self, url: &str) -> Vec<EnvironmentId> {
        let repository =
            parse_issue_url(url).map(|page| format!("{}/{}", page.host, page.path).to_lowercase());
        let listed = self.row_at(url).map(|row| row.env);
        let mut envs: Vec<_> = self.held.iter().collect();
        envs.sort_by_key(|(env, held)| {
            let has = held.list.as_ref().is_some_and(|list| {
                list.repositories
                    .iter()
                    .any(|held| Some(&held.container.id) == repository.as_ref())
            });
            (listed != Some(**env), !has, self.own != Some(**env))
        });
        envs.into_iter().map(|(env, _)| *env).collect()
    }

    /// Merges every Environment's rows and hits into one list. Of two copies
    /// the one updated last stays, then the assignee's own listing, then this
    /// Machine's (ADR 0263).
    fn rebuild(&mut self) {
        let mut rows: Vec<ForgeRow> = Vec::new();
        let mut index = Index::default();
        for (&env, held) in &self.held {
            let listed = held.list.iter().flat_map(|list| &list.rows);
            let found = held.hits.iter().flat_map(|list| &list.rows);
            for (row, hit) in listed
                .map(|row| (row, false))
                .chain(found.map(|row| (row, true)))
            {
                let next = ForgeRow {
                    env,
                    id: row.id.clone(),
                    issue: row.issue.clone(),
                    hit,
                };
                let Some(page) = parse_issue_url(&next.issue.url) else {
                    rows.push(next);
                    continue;
                };
                let at = index.find(&rows, &page, next.id.as_ref());
                let at = if let Some(at) = at {
                    if let Some(held) = rows.get_mut(at) {
                        merge(held, next, self.own);
                    }
                    at
                } else {
                    rows.push(next);
                    rows.len() - 1
                };
                index.add(at, page, row.id.as_ref());
            }
        }
        rows.sort_by(|left, right| order(&left.issue, &right.issue));
        self.rows = rows;
    }
}

/// Folds `next`, another copy of the issue `held` is, into it; `own` is this
/// Machine's Environment.
fn merge(held: &mut ForgeRow, next: ForgeRow, own: Option<EnvironmentId>) {
    let hit = held.hit || next.hit;
    let id = next.id.clone().or_else(|| held.id.clone());
    if rank(&next, own) > rank(held, own) {
        *held = next;
    }
    held.hit = hit;
    held.id = id;
}

/// What makes `row`'s copy of an issue win over another one.
fn rank(row: &ForgeRow, own: Option<EnvironmentId>) -> (&str, bool, bool) {
    (
        &row.issue.updated_at,
        row.issue.is_mine(),
        own == Some(row.env),
    )
}
