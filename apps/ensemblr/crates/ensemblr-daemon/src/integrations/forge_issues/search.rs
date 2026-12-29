//! Search of the repositories' issues, in every state (ADR 0313): one GitHub
//! search over its repositories, one GitLab call per project. A source that
//! fails keeps the others' hits and says so. Nothing found is kept.

use std::sync::Arc;

use ensemblr_core::forge::{Forge, GITHUB_HOST};
use ensemblr_protocol::{ForgeIssueList, SourceProblem};
use serde::Deserialize;
use tokio::task::JoinSet;

use super::call::{self, Ask, Viewer};
use super::index::{self, Index, Repository};
use super::list::{freshness, newest_first, unread};
use super::rows::{GhRest, GitlabIssue, Issue};
use crate::shared::Shared;

/// The most of the user's words a search takes, GitHub's own limit.
const WORDS: usize = 256;

/// How many repositories one GitHub search names, so its query stays short
/// enough.
const BATCH: usize = 30;

/// How many hits one call returns.
const HITS: usize = 100;

/// What one call found.
struct Found {
    /// The repositories it asked.
    asked: Vec<Repository>,
    /// Each hit and which of them it is in, or why the call gave none.
    hits: Result<Vec<(Repository, Issue)>, SourceProblem>,
    /// Whether there were more hits than it returned.
    cut: bool,
}

/// The issues `term` finds in the repositories that `forge` and `repository`
/// leave.
pub(super) async fn answer(
    shared: &Arc<Shared>,
    term: &str,
    forge: Option<Forge>,
    repository: Option<&str>,
) -> ForgeIssueList {
    let index = index::current(shared, false).await;
    let asked: Vec<Repository> = index
        .repositories()
        .iter()
        .filter(|held| forge.is_none_or(|forge| held.repo.forge == forge))
        .filter(|held| repository.is_none_or(|id| held.id().eq_ignore_ascii_case(id)))
        .cloned()
        .collect();
    let mut list = ForgeIssueList {
        repositories: asked.iter().map(Repository::listed).collect(),
        ..ForgeIssueList::default()
    };
    if repository.is_none() {
        let wanted = |listed: &ensemblr_protocol::SourceFreshness| {
            use ensemblr_protocol::TrackerSource;
            forge.is_none_or(|forge| {
                matches!(
                    (forge, &listed.source),
                    (Forge::Github, TrackerSource::Github { .. })
                        | (Forge::Gitlab, TrackerSource::Gitlab { .. })
                )
            })
        };
        list.sources.extend(unread(&index).filter(wanted));
    }
    if term.trim().is_empty() {
        return list;
    }
    let lists = &shared.integrations.forge_issues.lists;
    let mark = lists.mark();
    let viewers = super::viewers(shared, &asked).await;
    let index = Arc::new(index);
    let (github, gitlab): (Vec<_>, Vec<_>) = asked
        .into_iter()
        .partition(|held| held.repo.forge == Forge::Github);
    let mut calls = JoinSet::new();
    for batch in github.chunks(BATCH) {
        let (shared, index) = (Arc::clone(shared), Arc::clone(&index));
        let (batch, term) = (batch.to_vec(), term.to_owned());
        calls.spawn(async move { search_github(&shared, &index, batch, &term).await });
    }
    for held in gitlab {
        let (shared, term) = (Arc::clone(shared), term.to_owned());
        calls.spawn(async move { search_gitlab(&shared, held, &term).await });
    }
    while let Some(found) = calls.join_next().await {
        let Ok(found) = found else {
            continue;
        };
        for held in &found.asked {
            let problem = match (viewers.get(&held.repo.host), &found.hits) {
                (Some(Err(problem)), _) | (_, Err(problem)) => Some(problem),
                _ => None,
            };
            list.sources
                .extend(freshness(held, None, problem, None));
            if found.cut {
                list.cut.push(held.id());
            }
        }
        for (held, issue) in found.hits.into_iter().flatten() {
            if let Some(Ok(Viewer { login, .. })) = viewers.get(&held.repo.host) {
                let row = issue.row(&held, login);
                list.rows.push(lists.current(&held.id(), row, mark));
            }
        }
    }
    newest_first(&mut list.rows);
    list
}

/// The user's words as GitHub's search takes them: each one quoted, so none
/// is read as a qualifier or an operator.
fn quoted(term: &str) -> String {
    let mut left = WORDS;
    let words: Vec<String> = term
        .split_whitespace()
        .map(|word| word.replace(['"', '\\'], ""))
        .filter(|word| !word.is_empty())
        .map_while(|word| {
            left = left.checked_sub(word.chars().count() + 1)?;
            Some(format!("\"{word}\""))
        })
        .collect();
    words.join(" ")
}

/// One GitHub search over the repositories `asked`, which are of `index`.
async fn search_github(
    shared: &Arc<Shared>,
    index: &Index,
    asked: Vec<Repository>,
    term: &str,
) -> Found {
    let mut found = Found {
        asked,
        hits: Ok(Vec::new()),
        cut: false,
    };
    let words = quoted(term);
    let Some(dir) = found
        .asked
        .first()
        .and_then(|held| index::checkout(shared, held))
    else {
        return found;
    };
    if words.is_empty() {
        return found;
    }
    let repos: Vec<String> = found
        .asked
        .iter()
        .map(|held| format!("repo:{}", super::path_now(shared, held)))
        .collect();
    let query = format!("{words} {} is:issue", repos.join(" "));
    let path = format!(
        "search/issues?q={}&sort=updated&order=desc&per_page={HITS}",
        index::encoded(&query)
    );
    let ask = Ask {
        shared,
        dir: &dir,
        waited: true,
    };
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        total_count: usize,
        items: Vec<GhRest>,
    }
    let read = ask
        .github("GET", &path, None)
        .await
        .and_then(|answer| call::read::<Answer>(&answer, Forge::Github));
    match read {
        Ok(answer) => {
            found.cut = answer.total_count > answer.items.len();
            let issues = answer
                .items
                .iter()
                .filter(|item| item.pull_request.is_none())
                .map(Issue::from);
            found.hits = Ok(issues
                .filter_map(|issue| {
                    let (held, _) = index.issue(&issue.url)?;
                    (held.repo.host == GITHUB_HOST).then(|| (held.clone(), issue))
                })
                .collect());
        }
        Err(miss) => found.hits = Err(miss.problem(Forge::Github)),
    }
    found
}

/// One search of the GitLab project of `held`.
async fn search_gitlab(shared: &Arc<Shared>, held: Repository, term: &str) -> Found {
    let words: String = term.trim().chars().take(WORDS).collect();
    let path = format!(
        "projects/{}/issues?search={}&in=title,description&state=all&issue_type=issue&order_by=updated_at&sort=desc&per_page={HITS}",
        index::encoded(&held.repo.path),
        index::encoded(&words),
    );
    let Some(dir) = index::checkout(shared, &held) else {
        return Found {
            asked: vec![held],
            hits: Ok(Vec::new()),
            cut: false,
        };
    };
    let ask = Ask {
        shared,
        dir: &dir,
        waited: true,
    };
    let read: Result<Vec<GitlabIssue>, _> = ask.gitlab_get(&held.repo.host, &path).await;
    let cut = read.as_ref().is_ok_and(|hits| hits.len() >= HITS);
    let hits = read
        .map(|hits| {
            hits.iter()
                .filter(|hit| hit.is_issue())
                .map(|hit| (held.clone(), Issue::from(hit)))
                .collect()
        })
        .map_err(|miss| miss.problem(Forge::Gitlab));
    Found {
        asked: vec![held],
        hits,
        cut,
    }
}
