//! The GitHub and GitLab issues the Issues view lists (ADR 0314): what each
//! ready Environment answered for its Projects' repositories, what it found
//! for the search box's words and what was saved since, merged into one list.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ensemblr_client::integrations::{
    ForgeIssueDetail, ForgeIssueList, ForgeIssueRow, ForgeListing, ForgeRepository, SourceFreshness,
};
use ensemblr_core::EnvironmentId;
use ensemblr_core::forge::{ForgeIssue, parse_issue_url};
use ensemblr_core::integrations::{ContainerId, Person, TrackerIssue};

use super::forge_open::ForgeRef;
use super::vouch::{disputed, naming, readers, vouches};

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
    /// Which issue it is, parsed once so a draw compares no addresses.
    pub(crate) key: Option<ForgeIssue>,
}

/// What one Environment that may be asked has answered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Held {
    /// The number of the latest list read sent.
    asked: u64,
    /// The number of the read whose answer is held: one as old is dropped.
    taken: u64,
    /// The number of the read the user asked for that has not ended: it ends
    /// with a complete answer to it or to a later one.
    shown: Option<u64>,
    list: Option<Arc<ForgeIssueList>>,
    /// The revision `list` came with, which a follow-up names.
    revision: u64,
    /// Why the latest list read failed; the rows of the one before stay.
    failure: Option<String>,
    /// What the search box's words found.
    hits: Option<Arc<ForgeIssueList>>,
    search_failure: Option<String>,
    searching: bool,
    /// A search is on its way to the Environment; one runs at a time.
    sent: bool,
    /// The search on its way is out of date, so the newest one follows it.
    again: bool,
    /// Each repository and user an answer named that `list` doesn't vouch
    /// for, which the list was read for.
    doubted: BTreeSet<(Option<ContainerId>, Option<String>)>,
}

/// An issue as a write of this run left it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Written {
    /// The Environment that wrote it.
    env: EnvironmentId,
    row: ForgeIssueRow,
    /// Everyone who has it, from which each listing chooses the one it shows.
    assignees: Vec<Person>,
    key: ForgeIssue,
    /// The number of the latest list read sent before the answer: that
    /// read's rows and older ones do not know of the write.
    since: u64,
}

/// What a list answer changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Taken {
    /// Something shown changed, a turning Refresh included.
    pub(crate) changed: bool,
    /// What was found is out of date or short: a repository is signed out or
    /// in, read as somebody else or was just named, so the words are searched
    /// again.
    pub(crate) search: bool,
    /// The daemon still reads a repository, so it is asked again at once,
    /// for what differs from this revision.
    pub(crate) reread: Option<u64>,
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
    rows: Arc<[Arc<ForgeRow>]>,
    /// What was saved, so no older copy brings the issue back as it was.
    written: Vec<Written>,
}

/// Returns whether the daemon still reads a repository of `list`.
fn refreshing(list: &ForgeIssueList) -> bool {
    list.sources.iter().any(|source| source.refreshing)
}

impl Held {
    /// Returns whether the held list names the repository of `issue`.
    fn names(&self, issue: &ForgeRef) -> bool {
        let repository = parse_issue_url(&issue.url)
            .map(|page| format!("{}/{}", page.host, page.path).to_lowercase());
        self.list.as_ref().is_some_and(|list| {
            list.repositories
                .iter()
                .any(|held| Some(&held.container.id) == repository.as_ref())
        })
    }

    /// Drops what `list`, the Environment's next answer, no longer lets it
    /// show of what was found, and says whether the words are to be searched
    /// again: for that, for a repository it names for the first time, or for
    /// one it now knows the user of.
    fn retire(&mut self, list: &ForgeIssueList) -> bool {
        let held = self.list.as_deref();
        let news = list.repositories.iter().any(|now| {
            held.and_then(|held| {
                held.repositories
                    .iter()
                    .find(|then| then.container.id == now.container.id)
            })
            .is_none_or(|then| then.viewer.is_none() && now.viewer.is_some())
        });
        let repository_changed = held.is_some_and(|held| {
            held.repositories.iter().any(|repository| {
                let viewer = repository.viewer.as_deref();
                viewer.is_some_and(|viewer| {
                    let takers = readers(held, repository);
                    !vouches(list, &repository.container.id, viewer, &takers)
                })
            })
        });
        let gone = |row: &ForgeIssueRow| !vouches_row(list, &row.issue);
        let hit_changed = self
            .hits
            .as_ref()
            .is_some_and(|hits| hits.rows.iter().any(gone));
        if let Some(hits) = self.hits.as_mut().filter(|_| hit_changed) {
            Arc::make_mut(hits).rows.retain(|row| !gone(row));
        }
        news || repository_changed || hit_changed
    }

    /// Returns whether `issue`, from an answer, names a user the held list
    /// doesn't vouch for, so the list is to be read: once for each.
    fn doubt(&mut self, issue: &TrackerIssue) -> bool {
        let list = self.list.as_deref();
        if list.is_none_or(|list| vouches_row(list, issue)) {
            return false;
        }
        let container = issue.container.as_ref().map(|held| held.id.clone());
        let named = (container, issue.viewer.clone());
        self.doubted.insert(named)
    }
}

/// Returns whether `list` still vouches for `issue` as it was read; one that
/// names no reader or repository has nothing to vouch for.
fn vouches_row(list: &ForgeIssueList, issue: &TrackerIssue) -> bool {
    let read = issue.viewer.as_deref().zip(issue.container.as_ref());
    read.is_none_or(|(viewer, container)| {
        vouches(list, container.id.as_str(), viewer, &issue.takers)
    })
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
            self.written.retain(|written| !left.contains(&written.env));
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

    /// Numbers a list read of `env`, one the user waits for when `shown`, or
    /// `None` when it may not be asked.
    pub(crate) fn begin_read(&mut self, env: EnvironmentId, shown: bool) -> Option<u64> {
        let held = self.held.get_mut(&env)?;
        self.last += 1;
        held.asked = self.last;
        if shown {
            held.shown = Some(self.last);
        }
        Some(self.last)
    }

    /// Takes the answer of list read `number` of `env`, unless a later read
    /// answered first or the Environment left since. An answer that nothing
    /// changed keeps what is held.
    pub(crate) fn take_list(
        &mut self,
        env: EnvironmentId,
        number: u64,
        answer: Result<ForgeListing, String>,
    ) -> Taken {
        let Some(held) = self.held.get_mut(&env) else {
            return Taken::default();
        };
        let reading = match &answer {
            Ok(ForgeListing::List { revision, list }) => refreshing(list).then_some(*revision),
            Ok(ForgeListing::Unchanged) => {
                let read = held.list.as_deref().is_some_and(refreshing);
                read.then_some(held.revision)
            }
            Err(_) => None,
        };
        let ended = reading.is_none() && held.shown.is_some_and(|shown| number >= shown);
        if ended {
            held.shown = None;
        }
        let mut taken = Taken {
            changed: ended,
            reread: reading.filter(|_| number == held.asked),
            ..Taken::default()
        };
        if number <= held.taken {
            return taken;
        }
        held.taken = number;
        match answer {
            Ok(ForgeListing::Unchanged) => taken.changed |= held.failure.take().is_some(),
            Ok(ForgeListing::List { revision, list }) => {
                taken.changed |= held.failure.take().is_some();
                held.revision = revision;
                if held.list.as_deref() != Some(&list) {
                    taken.changed = true;
                    taken.search = held.retire(&list);
                    self.written.retain(|written| {
                        written.env != env || vouches_row(&list, &written.row.issue)
                    });
                    held.doubted.clear();
                    held.list = Some(Arc::new(list));
                    self.rebuild();
                }
            }
            Err(failure) => {
                held.failure = Some(failure);
                taken.changed = true;
            }
        }
        taken
    }

    /// Takes `saved`, the issue as a write through `env` left it: every
    /// older copy shows it at once, and a closed one leaves the open list.
    /// Nothing is taken of a user `env`'s list no longer vouches for.
    pub(crate) fn take_saved(&mut self, env: EnvironmentId, saved: &ForgeIssueDetail) {
        let row = &saved.row;
        let Some(key) = ForgeIssue::new(&row.issue.url, row.id.clone()) else {
            return;
        };
        let Some(held) = self.held.get(&env) else {
            return;
        };
        let list = held.list.as_deref();
        if list.is_some_and(|list| !vouches_row(list, &row.issue)) {
            return;
        }
        self.written.retain(|written| !written.key.is(&key));
        self.written.push(Written {
            env,
            row: row.clone(),
            assignees: saved.assignees.clone(),
            key,
            since: self.last,
        });
        self.rebuild();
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

    /// Says that `env` is to be searched, beside the others.
    pub(crate) fn mark_searching(&mut self, env: EnvironmentId) {
        if let Some(held) = self.held.get_mut(&env) {
            held.searching = true;
            held.search_failure = None;
        }
    }

    /// Takes a search for `env`, where one runs at a time: while one is on its
    /// way, the newest waits for it.
    ///
    /// # Returns
    ///
    /// Whether to send it now.
    pub(crate) fn start_search(&mut self, env: EnvironmentId) -> bool {
        let Some(held) = self.held.get_mut(&env) else {
            return false;
        };
        if held.sent {
            held.again = true;
            return false;
        }
        held.sent = true;
        true
    }

    /// The search on its way to `env` answered.
    ///
    /// # Returns
    ///
    /// Whether it is out of date and the newest one is to be sent.
    pub(crate) fn end_search(&mut self, env: EnvironmentId) -> bool {
        self.held.get_mut(&env).is_some_and(|held| {
            held.sent = false;
            std::mem::take(&mut held.again)
        })
    }

    /// Takes what `env` found, less what its list no longer vouches for. The
    /// caller drops a stale search's answer. The list alone decides who reads
    /// what: an answer that says otherwise only has it read.
    ///
    /// # Returns
    ///
    /// Whether the answer names a user the list is to be read for.
    pub(crate) fn take_hits(
        &mut self,
        env: EnvironmentId,
        answer: Result<ForgeIssueList, String>,
    ) -> bool {
        let Some(held) = self.held.get_mut(&env) else {
            return false;
        };
        held.searching = false;
        match answer {
            Ok(mut hits) => {
                let list = held.list.as_deref();
                let disputes = list.map_or_else(Vec::new, |list| disputed(list, &hits));
                let doubted = hits
                    .rows
                    .iter()
                    .fold(false, |read, row| held.doubt(&row.issue) | read);
                let doubted = disputes
                    .into_iter()
                    .fold(doubted, |read, named| held.doubted.insert(named) | read);
                if let Some(list) = &held.list {
                    hits.rows.retain(|row| vouches_row(list, &row.issue));
                }
                held.hits = Some(Arc::new(hits));
                self.rebuild();
                doubted
            }
            Err(failure) => {
                held.search_failure = Some(failure);
                false
            }
        }
    }

    /// Returns whether `issue`, read in detail through `env`, names a user the
    /// list is to be read for: once for each.
    pub(crate) fn doubts(&mut self, env: EnvironmentId, issue: &TrackerIssue) -> bool {
        self.held
            .get_mut(&env)
            .is_some_and(|held| held.doubt(issue))
    }

    /// Forgets the hits, failures and pending answers of the search.
    pub(crate) fn clear_hits(&mut self) {
        let mut had = false;
        for held in self.held.values_mut() {
            had |= held.hits.take().is_some();
            held.search_failure = None;
            held.searching = false;
            held.again = false;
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
    pub(crate) fn rows(&self) -> &[Arc<ForgeRow>] {
        &self.rows
    }

    /// The row that is `issue`: by the forge's id where both have one.
    pub(crate) fn row_of(&self, issue: &ForgeRef) -> Option<&ForgeRow> {
        let key = issue.key()?;
        self.rows
            .iter()
            .find(|row| row.key.as_ref().is_some_and(|row| row.is(&key)))
            .map(Arc::as_ref)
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
    pub(crate) fn sources(&self) -> Vec<SourceFreshness> {
        self.held
            .values()
            .flat_map(|held| held.list.iter().chain(&held.hits))
            .flat_map(|list| list.sources.iter().cloned())
            .collect()
    }

    /// The repositories with more open issues than are listed, or with more
    /// matches than were found while `searching`.
    pub(crate) fn cut(&self, searching: bool) -> Vec<&ContainerId> {
        let mut cut: Vec<_> = self
            .held
            .values()
            .filter_map(|held| {
                if searching {
                    held.hits.as_ref()
                } else {
                    held.list.as_ref()
                }
            })
            .flat_map(|list| &list.cut)
            .collect();
        cut.sort();
        cut.dedup();
        cut
    }

    /// The Environments whose list or search request failed, with why.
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
    pub(crate) fn reading(&self) -> bool {
        self.held.values().any(|held| held.asked > held.taken)
    }

    /// Whether a read the user asked for has not ended.
    pub(crate) fn shown_reading(&self) -> bool {
        self.held.values().any(|held| held.shown.is_some())
    }

    /// Whether no Environment has an issue to show yet and one is being read.
    pub(crate) fn loading(&self) -> bool {
        let still = self
            .held
            .values()
            .any(|held| held.list.as_deref().is_some_and(refreshing));
        (self.reading() || still)
            && self.held.values().all(|held| {
                held.list
                    .as_deref()
                    .is_none_or(|list| list.rows.is_empty() && refreshing(list))
            })
    }

    /// Whether every Environment that may be asked has listed all its
    /// repositories, so one none of them names exists no more.
    pub(crate) fn all_listed(&self) -> bool {
        !self.held.is_empty()
            && self
                .held
                .values()
                .all(|held| held.list.as_deref().is_some_and(|list| !refreshing(list)))
    }

    /// The Environments to search for a repository of `fits`: those that list
    /// one, and those that have not listed, or not named, all of theirs.
    pub(crate) fn searchable(&self, fits: impl Fn(&ForgeRepository) -> bool) -> Vec<EnvironmentId> {
        self.held
            .iter()
            .filter(|(_, held)| {
                held.list
                    .as_ref()
                    .is_none_or(|list| list.repositories.iter().any(&fits) || naming(list))
            })
            .map(|(env, _)| *env)
            .collect()
    }

    /// Returns whether `env`'s list names the repository of `issue`.
    pub(crate) fn names(&self, env: EnvironmentId, issue: &ForgeRef) -> bool {
        self.held.get(&env).is_some_and(|held| held.names(issue))
    }

    /// The Environments to ask for `issue`, the likeliest first: the one
    /// whose row it is, those with its repository, then the rest, this
    /// Machine first among equals.
    pub(crate) fn candidates(&self, issue: &ForgeRef) -> Vec<EnvironmentId> {
        let listed = self.row_of(issue).map(|row| row.env);
        let mut envs: Vec<_> = self.held.iter().collect();
        envs.sort_by_key(|(env, held)| {
            let own = self.own != Some(**env);
            (listed != Some(**env), !held.names(issue), own)
        });
        envs.into_iter().map(|(env, _)| *env).collect()
    }

    /// Merges every Environment's copies, and what was saved, into one list.
    fn rebuild(&mut self) {
        let mut merged = Merge::default();
        for (&env, held) in &self.held {
            merged.take_from(&self.copies_of(env, held), self.own);
        }
        let mut rows = merged.rows;
        rows.sort_by(|left, right| super::order(&left.issue, &right.issue));
        self.rows = rows.into_iter().map(Arc::new).collect();
    }

    /// Returns one copy per issue of what `env` listed and found, the latest
    /// one. A copy older than a saved one reads as saved. A closed issue
    /// leaves the listed rows unless the search box has words, and one
    /// reopened here is listed until a later read says where it stands.
    fn copies_of(&self, env: EnvironmentId, held: &Held) -> Vec<ForgeRow> {
        let searching = held.searching || held.hits.is_some();
        let listed = held.list.iter().flat_map(|list| &list.rows);
        let found = held.hits.iter().flat_map(|list| &list.rows);
        let mut copies = Merge::default();
        for (row, hit) in listed
            .map(|row| (row, false))
            .chain(found.map(|row| (row, true)))
        {
            let (row, saved) = self.as_saved(row);
            if saved && !hit && !searching && row.issue.state.is_terminal() {
                continue;
            }
            copies.add(ForgeRow::of(env, row, hit), |held, next| {
                next.issue.updated_at > held.issue.updated_at
            });
        }
        for written in &self.written {
            if written.env == env
                && held.taken <= written.since
                && !written.row.issue.state.is_terminal()
                && copies.find(&written.key).is_none()
            {
                copies.add(ForgeRow::of(env, written.row.clone(), false), |_, _| false);
            }
        }
        copies.rows
    }

    /// Returns `row` as a write of this run left the issue, when `row` is no
    /// newer, and whether that is so. The title, state, update and assignee
    /// are the write's, the assignee chosen for this row's viewer as the
    /// daemon chooses one; who read it, its Projects, key and repository stay
    /// this row's.
    fn as_saved(&self, row: &ForgeIssueRow) -> (ForgeIssueRow, bool) {
        let saved = ForgeIssue::new(&row.issue.url, row.id.clone()).and_then(|key| {
            self.written.iter().find(|written| {
                written.key.is(&key) && row.issue.updated_at <= written.row.issue.updated_at
            })
        });
        let Some(written) = saved else {
            return (row.clone(), false);
        };
        let issue = &written.row.issue;
        let mut next = row.clone();
        next.issue.title.clone_from(&issue.title);
        next.issue.state = issue.state;
        next.issue.updated_at.clone_from(&issue.updated_at);
        let assignees = &written.assignees;
        next.issue.assignee = assignees
            .iter()
            .find(|person| Some(&person.id) == row.issue.viewer.as_ref())
            .or_else(|| assignees.first())
            .cloned();
        (next, true)
    }
}

impl ForgeRow {
    /// Returns `row` as `env` has it, a search's when `hit`.
    fn of(env: EnvironmentId, row: ForgeIssueRow, hit: bool) -> Self {
        Self {
            env,
            key: ForgeIssue::new(&row.issue.url, row.id.clone()),
            id: row.id,
            issue: row.issue,
            hit,
        }
    }
}

/// Rows being merged, one per issue.
#[derive(Default)]
struct Merge {
    rows: Vec<ForgeRow>,
    /// Where each issue stands by its number, which a rename keeps.
    numbers: std::collections::HashMap<u64, Vec<usize>>,
}

impl Merge {
    /// Where the issue `key` is.
    fn find(&self, key: &ForgeIssue) -> Option<usize> {
        self.numbers
            .get(&key.number())?
            .iter()
            .copied()
            .find(|&at| {
                self.rows
                    .get(at)
                    .and_then(|row| row.key.as_ref())
                    .is_some_and(|held| held.is(key))
            })
    }

    /// Adds `next`, taking the place of the copy held when `wins` says so.
    /// Either way the issue stays a hit, and no id it had is lost.
    fn add(&mut self, next: ForgeRow, wins: impl Fn(&ForgeRow, &ForgeRow) -> bool) {
        let number = next.key.as_ref().map(ForgeIssue::number);
        let at = next.key.as_ref().and_then(|key| self.find(key));
        let Some(held) = at.and_then(|at| self.rows.get_mut(at)) else {
            if let Some(number) = number {
                self.numbers
                    .entry(number)
                    .or_default()
                    .push(self.rows.len());
            }
            self.rows.push(next);
            return;
        };
        let hit = held.hit || next.hit;
        let id = next.id.clone().or_else(|| held.id.clone());
        if wins(held, &next) {
            *held = next;
        }
        held.hit = hit;
        if held.id != id {
            held.key = ForgeIssue::new(&held.issue.url, id.clone());
            held.id = id;
        }
    }

    /// Adds one Environment's `copies` to the others'. Of two copies of an
    /// issue the assignee's own listing stays, then the one updated last, then
    /// this Machine's, `own` (ADR 0314).
    fn take_from(&mut self, copies: &[ForgeRow], own: Option<EnvironmentId>) {
        for copy in copies {
            self.add(copy.clone(), |held, next| rank(next, own) > rank(held, own));
        }
    }
}

/// What makes `row`'s copy of an issue win over another Environment's.
fn rank(row: &ForgeRow, own: Option<EnvironmentId>) -> (bool, &str, bool) {
    (
        row.issue.is_mine(),
        &row.issue.updated_at,
        own == Some(row.env),
    )
}
