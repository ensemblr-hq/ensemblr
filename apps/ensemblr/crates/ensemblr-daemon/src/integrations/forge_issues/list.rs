//! The open issues of each repository, one list each, kept in memory and read
//! again once they are five minutes old (ADR 0314). A list is its signed-in
//! user's alone, a failing repository keeps its rows, and an edit saved here
//! outlives a list that was asked before it. It shares nothing with the
//! Backlog but the background lane: neither is derived from the other.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{ContainerId, IssueState};
use ensemblr_protocol::{
    ForgeIssueList, ForgeIssueRow, SourceFreshness, SourceProblem, TrackerSource,
};
use tokio::task::JoinSet;

use super::call::{Ask, Miss, Viewer};
use super::index::{self, Index, Repository};
use super::rows::{self, GhListed, GitlabIssue, Issue};
use crate::integrations::trackers::{Flight, gh_problem, now_ms, single_flight};
use crate::review::run::{READ_PATIENCE, gh_ran_within};
use crate::shared::Shared;
use crate::state::lock;

/// How old a repository's rows may be before they are read again.
pub(super) const STALE_MS: i64 = 5 * 60 * 1000;

/// How many rows one repository lists.
const PER_REPOSITORY: usize = 100;

/// The most rows one answer carries, which keeps it well under the socket's
/// 16 MiB frame however many repositories there are.
const MOST_ROWS: usize = 8_000;

/// What `gh issue list` asks for.
const FIELDS: &str = "number,id,title,url,updatedAt,assignees";

/// The lists of every repository.
#[derive(Debug, Default)]
pub(super) struct Lists {
    listings: Mutex<HashMap<ContainerId, Arc<Listing>>>,
    /// Counts the edits saved, so a read knows which of them came after it
    /// started.
    writes: AtomicU64,
}

/// One repository's list.
#[derive(Debug, Default)]
struct Listing {
    flight: Flight,
    held: Mutex<Held>,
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
    /// Keeps `problem` since the first time it was the failure.
    fn fail(&mut self, problem: SourceProblem) {
        if self.failure.as_ref() != Some(&problem) {
            self.failure_since = Some(now_ms());
            self.failure = Some(problem);
        }
    }

    /// Drops everything but `problem`: these rows may not be shown.
    fn forget(&mut self, problem: SourceProblem) {
        *self = Self {
            failure_since: self.failure_since,
            failure: self.failure.take(),
            ..Self::default()
        };
        self.fail(problem);
    }
}

/// Whether `problem` means nobody can be named whose rows may be shown.
fn signs_out(problem: &SourceProblem) -> bool {
    matches!(
        problem,
        SourceProblem::GhMissing
            | SourceProblem::GhNotAuthenticated
            | SourceProblem::GlabMissing
            | SourceProblem::GlabNotAuthenticated { .. }
    )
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

/// Where each of `repository`'s Projects stands.
pub(super) fn freshness(
    repository: &Repository,
    fetched_at: Option<i64>,
    failure: Option<&SourceProblem>,
    failure_since: Option<i64>,
) -> impl Iterator<Item = SourceFreshness> {
    repository.projects.iter().map(move |&project| {
        let repo = &repository.repo;
        SourceFreshness {
            source: match repo.forge {
                Forge::Github => TrackerSource::Github {
                    project,
                    repo: Some(repo.path.clone()),
                },
                Forge::Gitlab => TrackerSource::Gitlab {
                    project,
                    repo: Some(repo.host_path()),
                },
            },
            fetched_at,
            refreshing: false,
            failure: failure.cloned(),
            failure_since,
        }
    })
}

/// The sources of the Projects whose repository couldn't be named.
pub(super) fn unread(index: &Index) -> impl Iterator<Item = SourceFreshness> {
    index
        .unread()
        .iter()
        .map(|(source, problem)| SourceFreshness {
            source: source.clone(),
            fetched_at: None,
            refreshing: false,
            failure: Some(problem.clone()),
            failure_since: None,
        })
}

/// Every repository's open issues, each read again first when it is due or
/// `force` says so.
pub(super) async fn answer(shared: &Arc<Shared>, force: bool) -> ForgeIssueList {
    let index = index::current(shared, force).await;
    let lists = &shared.integrations.forge_issues.lists;
    lists.keep(&index);
    let viewers = super::viewers(shared, index.repositories()).await;
    let mut runs = JoinSet::new();
    for repository in index.repositories() {
        let Some(viewer) = viewers.get(&repository.repo.host) else {
            continue;
        };
        let (shared, repository) = (Arc::clone(shared), repository.clone());
        let viewer = viewer.clone();
        runs.spawn(async move { refresh(&shared, &repository, viewer, force).await });
    }
    while runs.join_next().await.is_some() {}
    lists.compose(&index)
}

/// Reads `repository`'s list again when it is due, one read at a time.
async fn refresh(
    shared: &Arc<Shared>,
    repository: &Repository,
    viewer: Result<Viewer, SourceProblem>,
    force: bool,
) {
    let listing = shared
        .integrations
        .forge_issues
        .lists
        .listing(&repository.id());
    let due = {
        let mut held = lock(&listing.held);
        match &viewer {
            Err(problem) if signs_out(problem) => {
                held.forget(problem.clone());
                false
            }
            Err(problem) => {
                held.fail(problem.clone());
                false
            }
            Ok(viewer) => {
                if held.viewer.as_ref() != Some(&viewer.login) {
                    *held = Held {
                        viewer: Some(viewer.login.clone()),
                        ..Held::default()
                    };
                }
                force
                    || held
                        .fetched_at
                        .is_none_or(|fetched| now_ms() - fetched > STALE_MS)
            }
        }
    };
    if let Ok(viewer) = viewer
        && due
    {
        single_flight(&listing.flight, read(shared, repository, &viewer, &listing)).await;
    }
}

/// Asks the forge for `repository`'s open issues and keeps what it says for
/// `viewer`.
async fn read(shared: &Arc<Shared>, repository: &Repository, viewer: &Viewer, listing: &Listing) {
    let writes = &shared.integrations.forge_issues.lists.writes;
    let started = writes.load(Ordering::SeqCst);
    let listed = match index::checkout(shared, repository) {
        Some(dir) => {
            let ask = Ask {
                shared,
                dir: &dir,
                waited: false,
            };
            match repository.repo.forge {
                Forge::Github => github(ask, repository).await,
                Forge::Gitlab => gitlab(ask, repository).await,
            }
        }
        None => return,
    };
    if let Ok((issues, _)) = &listed {
        for issue in issues {
            super::learn(shared, repository, &issue.url, issue.number);
        }
    }
    let mut held = lock(&listing.held);
    if held.viewer.as_ref() != Some(&viewer.login) {
        return;
    }
    match listed {
        Ok((issues, cut)) => {
            let mut rows: Vec<_> = issues
                .iter()
                .map(|issue| issue.row(repository, &viewer.login))
                .collect();
            overlay(&mut rows, &mut held.written, started);
            held.rows = rows;
            held.cut = cut;
            held.fetched_at = Some(now_ms());
            held.failure = None;
            held.failure_since = None;
        }
        Err(problem) if signs_out(&problem) => held.forget(problem),
        Err(problem) => held.fail(problem),
    }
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
    /// The list of the repository `id`, made when first asked for.
    fn listing(&self, id: &str) -> Arc<Listing> {
        Arc::clone(lock(&self.listings).entry(id.to_owned()).or_default())
    }

    /// Drops the list of every repository `index` no longer has.
    fn keep(&self, index: &Index) {
        lock(&self.listings).retain(|id, _| index.repository(id).is_some());
    }

    /// How many edits were saved until now, for [`Lists::current`].
    pub(super) fn mark(&self) -> u64 {
        self.writes.load(Ordering::SeqCst)
    }

    /// Takes in an edit saved to `row` of the repository `id`.
    pub(super) fn wrote(&self, id: &str, row: &ForgeIssueRow) {
        let count = self.writes.fetch_add(1, Ordering::SeqCst) + 1;
        let listing = self.listing(id);
        let mut held = lock(&listing.held);
        if held.viewer != row.issue.viewer {
            return;
        }
        held.written.insert(rows::number(row), (count, row.clone()));
        put(&mut held.rows, row.clone());
    }

    /// `found`, a search's row of the repository `id` asked after `mark`
    /// edits, or the edited row when the search is behind it.
    pub(super) fn current(&self, id: &str, found: ForgeIssueRow, mark: u64) -> ForgeIssueRow {
        let listing = lock(&self.listings).get(id).cloned();
        let Some(listing) = listing else {
            return found;
        };
        let held = lock(&listing.held);
        match held.written.get(&rows::number(&found)) {
            Some((count, row))
                if held.viewer == found.issue.viewer
                    && (*count > mark || found.issue.updated_at < row.issue.updated_at) =>
            {
                row.clone()
            }
            _ => found,
        }
    }

    /// The lists of `index`'s repositories as one answer.
    fn compose(&self, index: &Index) -> ForgeIssueList {
        let mut rows = Vec::new();
        let mut sources = Vec::new();
        let mut cut = BTreeSet::new();
        for repository in index.repositories() {
            let id = repository.id();
            let listing = self.listing(&id);
            let held = lock(&listing.held);
            rows.extend(held.rows.iter().map(|row| {
                let mut row = row.clone();
                row.issue.takers.clone_from(&repository.projects);
                row
            }));
            if held.cut {
                cut.insert(id);
            }
            sources.extend(freshness(
                repository,
                held.fetched_at,
                held.failure.as_ref(),
                held.failure_since,
            ));
        }
        sources.extend(unread(index));
        newest_first(&mut rows);
        if rows.len() > MOST_ROWS {
            let dropped = rows.split_off(MOST_ROWS);
            cut.extend(
                dropped
                    .into_iter()
                    .filter_map(|row| row.issue.container)
                    .map(|container| container.id),
            );
        }
        ForgeIssueList {
            rows,
            sources,
            repositories: index
                .repositories()
                .iter()
                .map(Repository::listed)
                .collect(),
            cut: cut.into_iter().collect(),
        }
    }
}

/// Orders `rows` by their update, the newest first.
pub(super) fn newest_first(rows: &mut [ForgeIssueRow]) {
    rows.sort_by(|a, b| b.issue.updated_at.cmp(&a.issue.updated_at));
}

#[cfg(test)]
mod tests;
