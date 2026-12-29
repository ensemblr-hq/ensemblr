//! The work behind the Issues view's requests (ADR 0314): naming each
//! Project's repository, asking who is signed in to each host and reading each
//! repository's list. Every piece is a task of its own that the daemon tracks,
//! so a slow one holds no other back, and no lock is held across git, `gh` or
//! `glab`.
//!
//! A piece runs at most once a round and never twice at a time. A list request
//! begins a round, and one that arrives while a round's pieces still run joins
//! it and waits for the next of them to end. One that follows an answer names
//! its revision: it joins whatever round is last, and waits for the revision
//! to move.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::Instant;

use super::call::{self, Ask, Viewer};
use super::index::{self, Index, Mark, Repository};
use super::list;
use crate::integrations::trackers::{now_ms, source};
use crate::settings;
use crate::shared::Shared;
use crate::state::lock;
use ensemblr_core::ProjectId;
use ensemblr_core::forge::{Forge, ForgeRepo, ForgeSetting};
use ensemblr_core::integrations::{ContainerId, IssueSource};
use ensemblr_protocol::{
    ForgeListing, PickupNotice, SourceFreshness, SourceProblem, TrackerSource,
};

/// How long a follow-up that saw a change waits while pieces still run, so a
/// burst of them ending is one answer.
const COALESCE: Duration = Duration::from_millis(100);

/// The rounds, and what every piece found.
#[derive(Debug, Default)]
pub(super) struct Work {
    plan: Mutex<Plan>,
}

/// What runs and what was found.
#[derive(Debug, Default)]
struct Plan {
    /// The round of requests under way.
    round: u64,
    /// The last round a Refresh began.
    forced: u64,
    /// Whether a list request's round is under way, so another request joins
    /// it. A naming a detail waits for is under way without one.
    open: bool,
    /// The last ticket given.
    tickets: u64,
    /// What decides each Project's repository, as last looked at.
    marks: BTreeMap<ProjectId, Mark>,
    /// Each Project's repository.
    projects: BTreeMap<ProjectId, Named>,
    /// Each host's sign-in check.
    hosts: HashMap<String, Host>,
    /// Each repository's list read.
    lists: HashMap<ContainerId, Read>,
}

/// Whether one piece of work runs, and when it last did.
#[derive(Debug, Default)]
struct Piece {
    /// The round it last ran in.
    round: u64,
    /// The ticket of the task that runs it now.
    ticket: Option<u64>,
}

/// The naming of one Project's repository.
#[derive(Debug, Default)]
struct Named {
    piece: Piece,
    /// What the running or last naming was asked under.
    asked: Option<Mark>,
    /// Its repository, and what it was named under.
    found: Option<(Mark, ForgeRepo)>,
    /// Why the last naming failed.
    unread: Option<Unread>,
    /// When the last naming ended, ms since the epoch; 0 before the first.
    read_at: i64,
}

/// Why naming a repository failed.
#[derive(Debug)]
struct Unread {
    /// The forge and what stopped it; `None` when nothing says which forge the
    /// remote is on, which authorizes nothing.
    said: Option<(IssueSource, SourceProblem)>,
    /// Since when, ms since the epoch.
    since: i64,
}

/// The sign-in check of one host.
#[derive(Debug, Default)]
struct Host {
    piece: Piece,
    /// What the last check said.
    login: Option<Result<String, SourceProblem>>,
}

/// The list read of one repository.
#[derive(Debug, Default)]
struct Read {
    piece: Piece,
    /// Whose list the running or last read is.
    viewer: String,
}

/// Which piece a task runs.
#[derive(Debug, Clone)]
enum Key {
    Project(ProjectId),
    Host(String),
    List(ContainerId),
}

/// What a task has to do.
enum Job {
    Name(PathBuf),
    Ask(Forge, PathBuf),
    Read(Repository, String),
}

/// A job that is due.
struct Due {
    key: Key,
    ticket: u64,
    job: Job,
}

/// What stands at one moment, for an answer.
#[derive(Debug, Default)]
pub(super) struct Snapshot {
    /// Every repository that has a name, one whose Project is being named anew
    /// included.
    pub(super) index: Index,
    /// The Projects whose last naming failed: why, when something says, and
    /// since when.
    pub(super) failed: HashMap<ProjectId, (Option<SourceProblem>, i64)>,
    /// The Projects being named.
    pub(super) naming: HashSet<ProjectId>,
    /// The repositories whose sign-in or list is being read.
    pub(super) reading: HashSet<ContainerId>,
    /// Where the Projects without a repository stand.
    pub(super) unnamed: Vec<SourceFreshness>,
}

/// Every repository's open issues as they are held. A request that follows none
/// is answered once everything due has been read, or once
/// `Config::forge_issues_wait` is over. One that follows the revision `seen` is
/// answered once the lists differ from it, after
/// `Config::forge_issues_follow_wait` at the latest.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `force` - read everything again, as Refresh does.
/// * `seen` - the revision of the answer this request follows, which `force`
///   overrides.
///
/// # Returns
///
/// The list with its revision, where a source still being read says
/// `refreshing`; or that nothing changed since `seen`.
///
/// # Remarks
///
/// A request without `force` that finds a round's pieces still running joins
/// that round: it starts nothing that ran in it and answers as soon as the next
/// change. A follow-up joins even a round that has ended, so one that missed
/// the last piece's end starts no new round.
pub(super) async fn list(shared: &Arc<Shared>, force: bool, seen: Option<u64>) -> ForgeListing {
    let state = &shared.integrations.forge_issues;
    let seen = seen.filter(|_| !force);
    let marks = index::marks(shared);
    let (join, mut changes, due) = {
        let mut plan = lock(&state.work.plan);
        let join = !force && (plan.open || seen.is_some());
        if !join {
            plan.round += 1;
            if force {
                plan.forced = plan.round;
            }
        }
        let moved = plan.see(marks);
        let due = plan.due(shared);
        plan.open = plan.pending();
        if moved || !due.is_empty() {
            state.lists.publish();
        }
        (join, state.lists.revision(), due)
    };
    start(shared, due);
    if let Some(seen) = seen {
        let moved = changes.wait_for(|revision| *revision != seen);
        let wait = shared.config.forge_issues_follow_wait;
        if tokio::time::timeout(wait, moved).await.is_err() {
            return ForgeListing::Unchanged;
        }
        if lock(&state.work.plan).pending() {
            tokio::time::sleep(COALESCE).await;
        }
    } else {
        let done = async {
            while join || lock(&state.work.plan).pending() {
                if changes.changed().await.is_err() || join {
                    break;
                }
            }
        };
        let _bounded = tokio::time::timeout(shared.config.forge_issues_wait, done).await;
    }
    let (revision, snapshot) = {
        let plan = lock(&state.work.plan);
        (*changes.borrow(), plan.snapshot())
    };
    let list = state.lists.compose(&snapshot);
    ForgeListing::List { revision, list }
}

/// The repositories a request may act on: names what is due, then waits until
/// `found` holds or nothing is being named.
///
/// # Returns
///
/// The index of the repositories named under what decides them now, so one
/// whose Project, remote or settings changed since authorizes nothing.
pub(super) async fn named(shared: &Arc<Shared>, found: impl Fn(&Index) -> bool) -> Index {
    let state = &shared.integrations.forge_issues;
    let marks = index::marks(shared);
    let (mut changes, due) = {
        let mut plan = lock(&state.work.plan);
        let moved = plan.see(marks);
        let due = plan.names_due(true);
        if moved || !due.is_empty() {
            state.lists.publish();
        }
        (state.lists.revision(), due)
    };
    start(shared, due);
    loop {
        let (index, naming) = trusted(shared);
        if found(&index) || !naming || changes.changed().await.is_err() {
            return index;
        }
    }
}

/// [`named`] for everything, waiting no longer than
/// `Config::forge_issues_wait`, nor past `deadline`.
pub(super) async fn settled(shared: &Arc<Shared>, deadline: Instant) -> (Index, Snapshot) {
    let until = deadline.min(Instant::now() + shared.config.forge_issues_wait);
    let _bounded = tokio::time::timeout_at(until, named(shared, |_| false)).await;
    let snapshot = lock(&shared.integrations.forge_issues.work.plan).snapshot();
    (trusted(shared).0, snapshot)
}

/// The repositories that may be acted on now, with the aliases learned, and
/// whether more are being named. Both are read at once: a naming that ended
/// between two looks would be in neither.
fn trusted(shared: &Shared) -> (Index, bool) {
    let state = &shared.integrations.forge_issues;
    let (index, naming) = {
        let plan = lock(&state.work.plan);
        (plan.index(true), plan.naming())
    };
    (index.with_aliases(&lock(&state.aliases)), naming)
}

/// Takes in what a sign-in check of `host` said, at once: the lists of a user
/// who is signed out or switched are cleared, and a check that failed in
/// passing keeps them. A switch found while a list request's round is under
/// way reads that host's lists again as the new user.
pub(super) fn checked(shared: &Arc<Shared>, host: &str, viewer: &Result<Viewer, SourceProblem>) {
    let state = &shared.integrations.forge_issues;
    let due = {
        let mut plan = lock(&state.work.plan);
        let switched = plan.checked(shared, host, viewer);
        if !(switched && plan.open) {
            return;
        }
        let due = plan.due(shared);
        plan.open = plan.pending();
        if !due.is_empty() {
            state.lists.publish();
        }
        due
    };
    start(shared, due);
}

/// Starts each job of `due` as a task of the daemon.
fn start(shared: &Arc<Shared>, due: Vec<Due>) {
    for Due { key, ticket, job } in due {
        let flying = Flying {
            shared: Arc::clone(shared),
            key,
            ticket,
            landed: false,
        };
        shared.tasks.spawn(run(flying, job));
    }
}

/// Does `job` and takes in what it found.
async fn run(flying: Flying, job: Job) {
    let shared = Arc::clone(&flying.shared);
    match (job, flying.key.clone()) {
        (Job::Name(root), Key::Project(project)) => {
            let committed = settings::read(&root).settings;
            let reading = source::reading(&shared, project, &root, &committed).await;
            let repo = reading.map(|reading| reading.map(|reading| reading.repository()));
            flying.land(|plan| plan.name(project, repo));
        }
        (Job::Ask(forge, dir), Key::Host(host)) => {
            let ask = Ask {
                shared: &shared,
                dir: &dir,
                waited: false,
            };
            let viewer = call::viewer(ask, forge, &host).await;
            flying.land(|plan| {
                plan.checked(&shared, &host, &viewer);
            });
        }
        (Job::Read(repository, viewer), _) => {
            let lists = &shared.integrations.forge_issues.lists;
            let started = lists.mark();
            let listed = list::fetch(&shared, &repository).await;
            flying.land(|_| {
                if let Some(Ok((issues, _))) = &listed {
                    for issue in issues {
                        super::learn(&shared, &repository, &issue.url, issue.number);
                    }
                }
                if let Some(listed) = listed {
                    lists.apply(&repository, &viewer, started, listed);
                }
            });
        }
        (Job::Name(_) | Job::Ask(..), _) => {}
    }
}

/// A piece on its way. Dropped before it lands, by a panic or a stopping
/// daemon, it stops counting as running and starts nothing.
struct Flying {
    shared: Arc<Shared>,
    key: Key,
    ticket: u64,
    landed: bool,
}

impl Flying {
    /// Takes in the result with `apply` and starts what it made due, unless
    /// another task took the piece over.
    fn land(mut self, apply: impl FnOnce(&mut Plan)) {
        self.landed = true;
        let state = &self.shared.integrations.forge_issues;
        let due = {
            let mut plan = lock(&state.work.plan);
            let due = if plan.release(&self.key, self.ticket) {
                apply(&mut plan);
                plan.due(&self.shared)
            } else {
                Vec::new()
            };
            plan.open &= plan.pending();
            state.lists.publish();
            due
        };
        start(&self.shared, due);
    }
}

impl Drop for Flying {
    /// Frees the piece of a task that never landed.
    fn drop(&mut self) {
        if self.landed {
            return;
        }
        let state = &self.shared.integrations.forge_issues;
        let mut plan = lock(&state.work.plan);
        plan.release(&self.key, self.ticket);
        plan.open &= plan.pending();
        state.lists.publish();
    }
}

impl Piece {
    /// Marks it running under the next of `tickets`, which it returns.
    fn take(&mut self, tickets: &mut u64) -> u64 {
        *tickets += 1;
        self.ticket = Some(*tickets);
        *tickets
    }
}

impl Plan {
    /// Whether any piece runs.
    fn pending(&self) -> bool {
        self.naming()
            || self.hosts.values().any(|host| host.piece.ticket.is_some())
            || self.lists.values().any(|read| read.piece.ticket.is_some())
    }

    /// Whether any Project is being named.
    fn naming(&self) -> bool {
        self.projects
            .values()
            .any(|named| named.piece.ticket.is_some())
    }

    /// Takes `marks` as what decides each Project's repository now, forgets a
    /// Project that is gone, and says whether anything differs.
    fn see(&mut self, marks: Vec<Mark>) -> bool {
        let marks = marks.into_iter().map(|mark| (mark.project, mark));
        let marks = marks.collect();
        let changed = self.marks != marks;
        self.marks = marks;
        self.projects
            .retain(|project, _| self.marks.contains_key(project));
        changed
    }

    /// Frees the piece `key` if the task holding `ticket` still has it, and
    /// says whether it did.
    fn release(&mut self, key: &Key, ticket: u64) -> bool {
        let round = self.round;
        let piece = match key {
            Key::Project(project) => self.projects.get_mut(project).map(|named| &mut named.piece),
            Key::Host(host) => self.hosts.get_mut(host).map(|host| &mut host.piece),
            Key::List(id) => self.lists.get_mut(id).map(|read| &mut read.piece),
        };
        let Some(piece) = piece.filter(|piece| piece.ticket == Some(ticket)) else {
            return false;
        };
        piece.ticket = None;
        piece.round = round;
        true
    }

    /// The namings that are due: a Project never named under its mark, one not
    /// yet named in this round that is forced, five minutes old or failed, and
    /// with `retry` any that is old or failed.
    fn names_due(&mut self, retry: bool) -> Vec<Due> {
        let mut due = Vec::new();
        for (&project, mark) in &self.marks {
            let named = self.projects.entry(project).or_default();
            let old = now_ms() - named.read_at > list::STALE_MS || named.unread.is_some();
            let unrun = named.piece.round < self.round;
            let again = named.piece.ticket.is_none()
                && ((unrun && (self.forced == self.round || old)) || (retry && old));
            if again || named.asked.as_ref() != Some(mark) {
                named.asked = Some(mark.clone());
                due.push(Due {
                    key: Key::Project(project),
                    ticket: named.piece.take(&mut self.tickets),
                    job: Job::Name(mark.root.clone()),
                });
            }
        }
        due
    }

    /// Everything that is due: the namings, the sign-in checks and then the
    /// lists of the hosts that answered.
    fn due(&mut self, shared: &Shared) -> Vec<Due> {
        let mut due = self.names_due(false);
        let index = self.index(false);
        let lists = &shared.integrations.forge_issues.lists;
        lists.keep(&index);
        self.lists.retain(|id, _| index.repository(id).is_some());
        self.hosts.retain(|name, _| {
            let mut repositories = index.repositories().iter();
            repositories.any(|held| held.repo.host == *name)
        });
        for repository in index.repositories() {
            let Some(dir) = index::checkout(shared, repository) else {
                continue;
            };
            let name = repository.repo.host.clone();
            let host = self.hosts.entry(name.clone()).or_default();
            if host.piece.ticket.is_some() {
                continue;
            }
            if host.piece.round < self.round {
                due.push(Due {
                    key: Key::Host(name),
                    ticket: host.piece.take(&mut self.tickets),
                    job: Job::Ask(repository.repo.forge, dir),
                });
                continue;
            }
            let Some(login) = host.login.clone() else {
                continue;
            };
            let id = repository.id();
            let read = self.lists.entry(id.clone()).or_default();
            let joined = match (&read.piece.ticket, &login) {
                (Some(_), Ok(login)) => read.viewer == *login,
                _ => read.piece.round >= self.round,
            };
            if joined {
                continue;
            }
            lists.checked(&id, &login);
            read.piece.round = self.round;
            let forced = self.forced == self.round;
            if let Ok(login) = login
                && (forced || lists.due(&id))
            {
                read.viewer.clone_from(&login);
                due.push(Due {
                    key: Key::List(id),
                    ticket: read.piece.take(&mut self.tickets),
                    job: Job::Read(repository.clone(), login),
                });
            }
        }
        due
    }

    /// Takes in the naming of `project`: a failure keeps the repository named
    /// under the same mark, and drops one named under another.
    fn name(&mut self, project: ProjectId, repo: Result<Option<ForgeRepo>, PickupNotice>) {
        let Some(named) = self.projects.get_mut(&project) else {
            return;
        };
        named.read_at = now_ms();
        let notice = match repo {
            Ok(repo) => {
                named.found = named.asked.clone().zip(repo);
                named.unread = None;
                return;
            }
            Err(notice) => notice,
        };
        if named.found.as_ref().map(|(mark, _)| mark) != named.asked.as_ref() {
            named.found = None;
        }
        let said = match notice {
            PickupNotice::Unread { tracker, problem } => Some((tracker, problem)),
            notice => {
                tracing::debug!(?notice, "a Project's forge couldn't be named");
                None
            }
        };
        let since = named
            .unread
            .as_ref()
            .filter(|unread| unread.said == said)
            .map_or_else(now_ms, |unread| unread.since);
        named.unread = Some(Unread { said, since });
    }

    /// [`checked`], under the plan's lock.
    ///
    /// # Returns
    ///
    /// Whether a list was last read, or is being read, as someone else than
    /// who is signed in now. Such a read no longer counts: its piece is as one
    /// that never ran.
    fn checked(
        &mut self,
        shared: &Shared,
        host: &str,
        viewer: &Result<Viewer, SourceProblem>,
    ) -> bool {
        super::noted(shared, host, viewer);
        let login = viewer
            .as_ref()
            .map(|viewer| viewer.login.clone())
            .map_err(Clone::clone);
        let index = self.index(false);
        let lists = &shared.integrations.forge_issues.lists;
        let signed_out = login.as_ref().is_err_and(SourceProblem::signs_out);
        let mut switched = false;
        for repository in index.repositories() {
            if repository.repo.host != host {
                continue;
            }
            let id = repository.id();
            lists.checked(&id, &login);
            let Some(read) = self.lists.get_mut(&id) else {
                continue;
            };
            if login.as_ref().is_ok_and(|login| read.viewer != *login) {
                read.piece = Piece::default();
                switched = true;
            }
            if signed_out {
                read.piece.ticket = None;
            }
        }
        self.hosts.entry(host.to_owned()).or_default().login = Some(login);
        switched
    }

    /// The repositories with a name, or with `trusted` those named under what
    /// decides them now by a lookup that wasn't ambiguous.
    fn index(&self, trusted: bool) -> Index {
        Index::new(self.projects.iter().filter_map(|(project, named)| {
            let (mark, repo) = named.found.as_ref()?;
            let current = self.marks.get(project) == Some(mark);
            let ambiguous = named.unread.as_ref().is_some_and(|it| it.said.is_none());
            (!trusted || (current && !ambiguous)).then(|| (*project, repo.clone()))
        }))
    }

    /// What stands now.
    fn snapshot(&self) -> Snapshot {
        let mut snapshot = Snapshot {
            index: self.index(false),
            ..Snapshot::default()
        };
        for (&project, named) in &self.projects {
            let running = named.piece.ticket.is_some();
            if running {
                snapshot.naming.insert(project);
            }
            if let Some(unread) = &named.unread {
                let problem = unread.said.as_ref().map(|(_, problem)| problem.clone());
                snapshot.failed.insert(project, (problem, unread.since));
            }
            if named.found.is_none() {
                snapshot
                    .unnamed
                    .extend(self.unnamed(project, named, running));
            }
        }
        for repository in snapshot.index.repositories() {
            let id = repository.id();
            let asking = self.hosts.get(&repository.repo.host);
            let asking = asking.is_some_and(|host| host.piece.ticket.is_some());
            let reading = self.lists.get(&id);
            if asking || reading.is_some_and(|read| read.piece.ticket.is_some()) {
                snapshot.reading.insert(id);
            }
        }
        snapshot
    }

    /// Where a Project without a repository stands: its failed source, or one
    /// that is being named for the first time; `None` otherwise.
    fn unnamed(&self, project: ProjectId, named: &Named, running: bool) -> Option<SourceFreshness> {
        let said = named
            .unread
            .as_ref()
            .and_then(|unread| unread.said.as_ref());
        let (tracker, failure) = match said {
            Some((tracker, problem)) => (*tracker, Some(problem.clone())),
            None if running && named.read_at == 0 => {
                let gitlab = self.marks.get(&project)?.forge == ForgeSetting::Gitlab;
                let tracker = if gitlab {
                    IssueSource::Gitlab
                } else {
                    IssueSource::Github
                };
                (tracker, None)
            }
            None => return None,
        };
        let source = match tracker {
            IssueSource::Github => TrackerSource::Github {
                project,
                repo: None,
            },
            IssueSource::Gitlab => TrackerSource::Gitlab {
                project,
                repo: None,
            },
            IssueSource::Linear | IssueSource::Kaneo => return None,
        };
        Some(SourceFreshness {
            source,
            fetched_at: None,
            refreshing: running,
            failure,
            failure_since: None,
        })
    }
}

#[cfg(test)]
mod tests;
