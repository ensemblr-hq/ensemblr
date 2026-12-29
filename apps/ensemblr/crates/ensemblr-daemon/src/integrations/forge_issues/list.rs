//! The open issues of each repository, one list each, kept in memory and read
//! again once they are five minutes old (ADR 0314). A list is its signed-in
//! user's alone, a failing repository keeps its rows, and an edit saved here
//! outlives a list that was asked before it. It shares nothing with the
//! Backlog but the background lane: neither is derived from the other.

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use ensemblr_core::ProjectId;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{ContainerId, IssueState};
use ensemblr_protocol::{
    ForgeIssueList, ForgeIssueRow, SourceFreshness, SourceProblem, TrackerSource,
};

use tokio::sync::watch;

use super::call::{self, Ask, Miss};
use super::index::{self, Index, Repository};
use super::refresh::Snapshot;
use super::rows::{self, GhListed, GitlabIssue, Issue};
use crate::integrations::trackers::{gh_problem, now_ms};
use crate::review::run::{READ_PATIENCE, gh_ran_within};
use crate::shared::Shared;
use crate::state::lock;

/// How old a repository's rows may be before they are read again.
pub(super) const STALE_MS: i64 = 5 * 60 * 1000;

/// How many rows one repository lists.
const PER_REPOSITORY: usize = 100;

/// The most rows one answer carries.
const MOST_ROWS: usize = 8_000;

/// The most bytes of rows one answer carries, which leaves the socket's 16 MiB
/// frame room for the rest of it.
const MOST_BYTES: usize = 12 * 1024 * 1024;

/// What `gh issue list` asks for.
const FIELDS: &str = "number,id,title,url,updatedAt,assignees";

/// The lists of every repository.
#[derive(Debug, Default)]
pub(super) struct Lists {
    listings: Mutex<HashMap<ContainerId, Held>>,
    /// Counts the edits saved, so a read knows which of them came after it
    /// started.
    writes: AtomicU64,
    /// Counts the published changes: it moves when what an answer says does.
    revision: watch::Sender<u64>,
}

/// What a list holds.
#[derive(Debug, Default)]
struct Held {
    /// Whose rows these are.
    viewer: Option<String>,
    rows: Vec<ForgeIssueRow>,
    fetched_at: Option<i64>,
    failure: Option<SourceProblem>,
    failure_since: Option<i64>,
    /// Whether the repository has more open issues than the rows.
    cut: bool,
    /// The issues edited here that no read has caught up with, by number,
    /// each with the count of its edit.
    written: HashMap<u64, (u64, ForgeIssueRow)>,
}

impl Held {
    /// Keeps `problem` since the first time it was the failure, and says
    /// whether it is another one.
    fn fail(&mut self, problem: SourceProblem) -> bool {
        let another = self.failure.as_ref() != Some(&problem);
        if another {
            self.failure_since = Some(now_ms());
            self.failure = Some(problem);
        }
        another
    }

    /// Drops everything but `problem`: these rows may not be shown. Says
    /// whether that changed anything an answer says.
    fn forget(&mut self, problem: SourceProblem) -> bool {
        let had = self.viewer.is_some() || self.fetched_at.is_some() || !self.rows.is_empty();
        *self = Self {
            failure_since: self.failure_since,
            failure: self.failure.take(),
            ..Self::default()
        };
        self.fail(problem) || had
    }
}

/// Puts the edited `row` in `rows`, or takes it out once it is closed: a list
/// holds open issues alone.
fn put(rows: &mut Vec<ForgeIssueRow>, row: ForgeIssueRow) {
    let number = rows::number(&row);
    rows.retain(|held| rows::number(held) != number);
    if row.issue.state == IssueState::Open {
        rows.push(row);
    }
}

/// Keeps the edits a read that started after `started` edits hasn't caught up
/// with over the `rows` it gave.
fn overlay(
    rows: &mut Vec<ForgeIssueRow>,
    written: &mut HashMap<u64, (u64, ForgeIssueRow)>,
    started: u64,
) {
    written.retain(|number, (count, row)| {
        let older = rows.iter().any(|listed| {
            rows::number(listed) == *number && listed.issue.updated_at < row.issue.updated_at
        });
        let behind = *count > started || older;
        if behind {
            put(rows, row.clone());
        }
        behind
    });
}

/// The source of `project` that reads `repository`.
pub(super) fn source_of(repository: &Repository, project: ProjectId) -> TrackerSource {
    let repo = &repository.repo;
    match repo.forge {
        Forge::Github => TrackerSource::Github {
            project,
            repo: Some(repo.path.clone()),
        },
        Forge::Gitlab => TrackerSource::Gitlab {
            project,
            repo: Some(repo.host_path()),
        },
    }
}

/// What the forge of `repository` answers with for its open issues; `None` when
/// no checkout is left to ask in.
pub(super) async fn fetch(
    shared: &Shared,
    repository: &Repository,
) -> Option<Result<(Vec<Issue>, bool), SourceProblem>> {
    let dir = index::checkout(shared, repository)?;
    let ask = Ask {
        shared,
        dir: &dir,
        waited: false,
    };
    Some(match repository.repo.forge {
        Forge::Github => github(ask, repository).await,
        Forge::Gitlab => gitlab(ask, repository).await,
    })
}

/// GitHub's open issues of `repository`, the most recently updated first, and
/// whether there may be more. A repository whose Issues are off has none.
async fn github(
    ask: Ask<'_>,
    repository: &Repository,
) -> Result<(Vec<Issue>, bool), SourceProblem> {
    let repo = format!("{}/{}", repository.repo.host, repository.repo.path);
    let most = PER_REPOSITORY.to_string();
    let args = [
        "issue",
        "list",
        "--repo",
        &repo,
        "--state",
        "open",
        "--search",
        "sort:updated-desc",
        "--limit",
        &most,
        "--json",
        FIELDS,
    ];
    let permit = ask.shared.review.forge.gh_permit().await;
    let ran = gh_ran_within(&ask.shared.config, Some(ask.dir), args, READ_PATIENCE).await;
    drop(permit);
    let ran = ran.map_err(|error| {
        tracing::warn!(%error, gh = %ask.shared.config.gh.display(), "couldn't start gh");
        SourceProblem::GhMissing
    })?;
    if !ran.succeeded() {
        return match gh_problem(&ran.stderr) {
            Some(problem) => {
                tracing::warn!(%repo, ?problem, "gh issue list failed");
                Err(problem)
            }
            None => Ok((Vec::new(), false)),
        };
    }
    let listed: Vec<GhListed> =
        serde_json::from_slice(&ran.stdout).map_err(|_| SourceProblem::GhFailed)?;
    let cut = listed.len() >= PER_REPOSITORY;
    Ok((listed.into_iter().map(Issue::from).collect(), cut))
}

/// GitLab's open issues of `repository`, as [`github`] gives GitHub's.
async fn gitlab(
    ask: Ask<'_>,
    repository: &Repository,
) -> Result<(Vec<Issue>, bool), SourceProblem> {
    let repo = &repository.repo;
    let project = index::encoded(&repo.path);
    let path = format!(
        "projects/{project}/issues?state=opened&issue_type=issue&order_by=updated_at&sort=desc&per_page={PER_REPOSITORY}"
    );
    let listed: Result<Vec<GitlabIssue>, Miss> = ask.gitlab_get(&repo.host, &path).await;
    let listed = match listed {
        Ok(listed) => listed,
        Err(miss @ (Miss::Denied | Miss::NotFound)) => {
            return if issues_off(ask, &repo.host, &project).await {
                Ok((Vec::new(), false))
            } else {
                Err(miss.problem(Forge::Gitlab))
            };
        }
        Err(miss) => return Err(miss.problem(Forge::Gitlab)),
    };
    let cut = listed.len() >= PER_REPOSITORY;
    let issues = listed.iter().filter(|issue| issue.is_issue());
    Ok((issues.map(Issue::from).collect(), cut))
}

/// Whether the GitLab `project` of `host` says its Issues are turned off.
async fn issues_off(ask: Ask<'_>, host: &str, project: &str) -> bool {
    #[derive(serde::Deserialize)]
    struct Project {
        #[serde(default)]
        issues_enabled: Option<bool>,
    }
    let read: Result<Project, Miss> = ask.gitlab_get(host, &format!("projects/{project}")).await;
    read.is_ok_and(|project| project.issues_enabled == Some(false))
}

impl Lists {
    /// Moves the revision: something an answer says has changed.
    pub(super) fn publish(&self) {
        self.revision.send_modify(|revision| *revision += 1);
    }

    /// The revision, to wait on for its next change.
    pub(super) fn revision(&self) -> watch::Receiver<u64> {
        self.revision.subscribe()
    }

    /// Returns how many receivers of the revision are alive.
    #[cfg(test)]
    pub(super) fn watchers(&self) -> usize {
        self.revision.receiver_count()
    }

    /// Drops the list of every repository `index` no longer has.
    pub(super) fn keep(&self, index: &Index) {
        let mut listings = lock(&self.listings);
        let held = listings.len();
        listings.retain(|id, _| index.repository(id).is_some());
        if listings.len() != held {
            self.publish();
        }
    }

    /// Takes in who the host of the repository `id` says is signed in.
    pub(super) fn checked(&self, id: &str, viewer: &Result<String, SourceProblem>) {
        let mut listings = lock(&self.listings);
        let held = listings.entry(id.to_owned()).or_default();
        let changed = match viewer {
            Err(problem) if problem.signs_out() => held.forget(problem.clone()),
            Err(problem) => held.fail(problem.clone()),
            Ok(login) if held.viewer.as_ref() != Some(login) => {
                *held = Held {
                    viewer: Some(login.clone()),
                    ..Held::default()
                };
                true
            }
            Ok(_) => false,
        };
        if changed {
            self.publish();
        }
    }

    /// Whether the list of the repository `id` was never read or is old.
    pub(super) fn due(&self, id: &str) -> bool {
        let listings = lock(&self.listings);
        let fetched = listings.get(id).and_then(|held| held.fetched_at);
        fetched.is_none_or(|fetched| now_ms() - fetched > STALE_MS)
    }

    /// Takes in what a read of `repository`'s list as `viewer` gave, which
    /// began after `started` edits. A list that is another user's by now keeps
    /// none of it.
    pub(super) fn apply(
        &self,
        repository: &Repository,
        viewer: &str,
        started: u64,
        listed: Result<(Vec<Issue>, bool), SourceProblem>,
    ) {
        let mut listings = lock(&self.listings);
        let Some(held) = listings.get_mut(&repository.id()) else {
            return;
        };
        if held.viewer.as_deref() != Some(viewer) {
            return;
        }
        match listed {
            Ok((issues, cut)) => {
                let mut rows: Vec<_> = issues
                    .iter()
                    .map(|issue| issue.row(repository, viewer))
                    .collect();
                overlay(&mut rows, &mut held.written, started);
                held.rows = rows;
                held.cut = cut;
                held.fetched_at = Some(now_ms());
                held.failure = None;
                held.failure_since = None;
            }
            Err(problem) if problem.signs_out() => {
                held.forget(problem);
            }
            Err(problem) => {
                held.fail(problem);
            }
        }
    }

    /// How many edits were saved until now, for [`Lists::current`].
    pub(super) fn mark(&self) -> u64 {
        self.writes.load(Ordering::SeqCst)
    }

    /// Takes in an edit saved to `row` of the repository `id`.
    pub(super) fn wrote(&self, id: &str, row: &ForgeIssueRow) {
        let count = self.writes.fetch_add(1, Ordering::SeqCst) + 1;
        let mut listings = lock(&self.listings);
        let held = listings.entry(id.to_owned()).or_default();
        if held.viewer != row.issue.viewer {
            return;
        }
        held.written.insert(rows::number(row), (count, row.clone()));
        put(&mut held.rows, row.clone());
        self.publish();
    }

    /// `found`, a search's row of the repository `id` asked after `mark`
    /// edits, or the edited row when the search is behind it.
    pub(super) fn current(&self, id: &str, found: ForgeIssueRow, mark: u64) -> ForgeIssueRow {
        let listings = lock(&self.listings);
        let held = listings.get(id);
        match held.and_then(|held| Some((held, held.written.get(&rows::number(&found))?))) {
            Some((held, (count, row)))
                if held.viewer == found.issue.viewer
                    && (*count > mark || found.issue.updated_at < row.issue.updated_at) =>
            {
                row.clone()
            }
            _ => found,
        }
    }

    /// The lists of `snapshot`'s repositories as one answer.
    pub(super) fn compose(&self, snapshot: &Snapshot) -> ForgeIssueList {
        let mut rows = Vec::new();
        let mut sources = Vec::new();
        let mut repositories = Vec::new();
        let mut cut = BTreeSet::new();
        let listings = lock(&self.listings);
        let unread = Held::default();
        for repository in snapshot.index.repositories() {
            let id = repository.id();
            let held = listings.get(&id).unwrap_or(&unread);
            repositories.push(repository.listed(held.viewer.clone()));
            rows.extend(held.rows.iter().map(|row| {
                let mut row = row.clone();
                row.issue.takers.clone_from(&repository.projects);
                row
            }));
            if held.cut {
                cut.insert(id.clone());
            }
            for &project in &repository.projects {
                let named = snapshot.failed.get(&project).map(|(problem, since)| {
                    let problem = problem.clone();
                    let problem = problem.unwrap_or_else(|| call::failed(repository.repo.forge));
                    (problem, Some(*since))
                });
                let listed = held.failure.clone();
                let listed = listed.map(|problem| (problem, held.failure_since));
                let (failure, failure_since) = sign_out_first(named, listed).unzip();
                sources.push(SourceFreshness {
                    source: source_of(repository, project),
                    fetched_at: held.fetched_at,
                    refreshing: snapshot.naming.contains(&project)
                        || snapshot.reading.contains(&id),
                    failure,
                    failure_since: failure_since.flatten(),
                });
            }
        }
        sources.extend(snapshot.unnamed.iter().cloned());
        bounded(&mut rows, &mut cut);
        ForgeIssueList {
            rows,
            sources,
            repositories,
            cut: cut.into_iter().collect(),
        }
    }
}

/// Picks what a source says failed, of `named`, why its Project couldn't be
/// named, and `listed`, why its repository couldn't be read: a sign-out,
/// which takes the rows away, over a failure in passing, and else the naming.
fn sign_out_first(
    named: Option<(SourceProblem, Option<i64>)>,
    listed: Option<(SourceProblem, Option<i64>)>,
) -> Option<(SourceProblem, Option<i64>)> {
    match listed {
        Some(listed) if listed.0.signs_out() => Some(listed),
        listed => named.or(listed),
    }
}

/// Orders `rows` by their update, the newest first, drops what one answer can't
/// carry and names in `cut` each repository that lost a row.
pub(super) fn bounded(rows: &mut Vec<ForgeIssueRow>, cut: &mut BTreeSet<ContainerId>) {
    rows.sort_by(|a, b| b.issue.updated_at.cmp(&a.issue.updated_at));
    let mut size = 0;
    let fit = rows
        .iter()
        .take(MOST_ROWS)
        .take_while(|row| {
            size += serde_json::to_vec(row).map_or(MOST_BYTES, |bytes| bytes.len() + 1);
            size <= MOST_BYTES
        })
        .count();
    let dropped = rows.drain(fit..).filter_map(|row| row.issue.container);
    cut.extend(dropped.map(|container| container.id));
}

#[cfg(test)]
mod tests;
