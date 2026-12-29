//! Search of the repositories' issues, in every state (ADR 0314): one GitHub
//! search over its repositories, one GitLab call per project, each host's as
//! soon as its sign-in check answers. A source that fails, or isn't done by
//! the search's deadline, keeps the others' hits and says so. Nothing found is
//! kept.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::ContainerId;
use ensemblr_protocol::{ForgeIssueList, SourceFreshness, SourceProblem, TrackerSource};
use serde::Deserialize;
use tokio::task::JoinSet;
use tokio::time::Instant;

use super::call::{self, Ask, Miss, Viewer};
use super::index::{self, Index, Repository};
use super::list::{bounded, signs_out, source_of};
use super::refresh;
use super::rows::{GhRest, GitlabIssue, Issue};
use crate::shared::Shared;

/// The most of the user's words a search takes, GitHub's own limit.
const WORDS: usize = 256;

/// How many repositories one GitHub search names, so its query stays short
/// enough.
const BATCH: usize = 30;

/// How many hits one call returns.
const HITS: usize = 100;

/// GitHub's answer to a search.
#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    total_count: usize,
    items: Vec<GhRest>,
}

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
/// leave, answered within `Config::forge_search_wait`: a source that isn't
/// done by then is failed.
pub(super) async fn answer(
    shared: &Arc<Shared>,
    term: &str,
    forge: Option<Forge>,
    repository: Option<&str>,
) -> ForgeIssueList {
    let deadline = Instant::now() + shared.config.forge_search_wait;
    let (index, snapshot) = refresh::settled(shared, deadline).await;
    let asked: Vec<Repository> = index
        .repositories()
        .iter()
        .filter(|held| forge.is_none_or(|forge| held.repo.forge == forge))
        .filter(|held| repository.is_none_or(|id| held.id().eq_ignore_ascii_case(id)))
        .cloned()
        .collect();
    let mut list = ForgeIssueList {
        repositories: asked.iter().map(|held| held.listed(None)).collect(),
        ..ForgeIssueList::default()
    };
    if repository.is_none() {
        let wanted = |listed: &&SourceFreshness| {
            forge.is_none_or(|forge| {
                matches!(
                    (forge, &listed.source),
                    (Forge::Github, TrackerSource::Github { .. })
                        | (Forge::Gitlab, TrackerSource::Gitlab { .. })
                )
            })
        };
        let unnamed = snapshot.unnamed.iter().filter(wanted);
        list.sources.extend(unnamed.cloned());
    }
    if term.trim().is_empty() {
        return list;
    }
    let mut search = Search {
        shared,
        term: term.to_owned(),
        index: Arc::new(index),
        mark: shared.integrations.forge_issues.lists.mark(),
        unfinished: asked.iter().map(Repository::id).collect(),
        viewers: HashMap::new(),
        logins: HashMap::new(),
        steps: JoinSet::new(),
        list,
        cut: BTreeSet::new(),
    };
    search.run(&asked, deadline).await;
    search.finish(&asked)
}

/// One finished step of a search.
enum Step {
    /// A host's sign-in check.
    Checked(String, Result<Viewer, SourceProblem>),
    /// One search call.
    Searched(Found),
}

/// A search on its way.
struct Search<'a> {
    shared: &'a Arc<Shared>,
    term: String,
    index: Arc<Index>,
    /// How many edits were saved when it began.
    mark: u64,
    /// The repositories no source says anything of yet.
    unfinished: HashSet<ContainerId>,
    /// What each host's sign-in check said.
    viewers: HashMap<String, Result<Viewer, SourceProblem>>,
    /// Whose hits each checked host's are; `None` when nobody can be named.
    logins: HashMap<String, Option<String>>,
    /// The checks and calls under way; dropping them ends their CLIs.
    steps: JoinSet<Step>,
    list: ForgeIssueList,
    /// The repositories with more hits than the list says.
    cut: BTreeSet<ContainerId>,
}

impl Search<'_> {
    /// Checks the sign-in of each host of `asked` and searches it as soon as
    /// that answers, until all is done or `deadline` passes.
    async fn run(&mut self, asked: &[Repository], deadline: Instant) {
        let mut hosts: BTreeMap<&str, Vec<Repository>> = BTreeMap::new();
        for held in asked {
            hosts
                .entry(held.repo.host.as_str())
                .or_default()
                .push(held.clone());
        }
        for (host, held) in &hosts {
            self.check(host, held);
        }
        while let Ok(Some(step)) = tokio::time::timeout_at(deadline, self.steps.join_next()).await {
            match step {
                Ok(Step::Checked(host, viewer)) => {
                    let held = hosts.remove(host.as_str()).unwrap_or_default();
                    self.checked(host, viewer, held);
                }
                Ok(Step::Searched(found)) => self.searched(found),
                Err(error) => tracing::warn!(%error, "a step of a search failed"),
            }
        }
    }

    /// Starts the sign-in check of `host`, whose repositories are `held`;
    /// without a checkout to ask from there is nothing to search.
    fn check(&mut self, host: &str, held: &[Repository]) {
        let checkout = held.iter().find_map(|held| {
            let dir = index::checkout(self.shared, held)?;
            Some((held.repo.forge, dir))
        });
        let Some((forge, dir)) = checkout else {
            for held in held {
                self.report(held, None);
            }
            return;
        };
        let shared = Arc::clone(self.shared);
        let host = host.to_owned();
        self.steps.spawn(async move {
            let ask = Ask {
                shared: &shared,
                dir: &dir,
                waited: false,
            };
            let viewer = call::viewer(ask, forge, &host).await;
            Step::Checked(host, viewer)
        });
    }

    /// Takes in the sign-in check of `host` and searches `held`, its
    /// repositories, as who is signed in, or was last seen when the check
    /// failed in passing. With nobody to search as they are done.
    fn checked(
        &mut self,
        host: String,
        viewer: Result<Viewer, SourceProblem>,
        held: Vec<Repository>,
    ) {
        refresh::checked(self.shared, &host, &viewer);
        let login = match &viewer {
            Ok(viewer) => Some(viewer.login.clone()),
            Err(problem) if signs_out(problem) => None,
            Err(_) => super::known_viewer(self.shared, &host),
        };
        let searched = login.is_some();
        self.logins.insert(host.clone(), login);
        let problem = viewer.as_ref().err().cloned();
        self.viewers.insert(host, viewer);
        if searched {
            self.search(held);
        } else {
            for held in &held {
                self.report(held, problem.as_ref());
            }
        }
    }

    /// Starts the calls that search `held`, which are of one host.
    fn search(&mut self, held: Vec<Repository>) {
        let (github, gitlab): (Vec<_>, Vec<_>) = held
            .into_iter()
            .partition(|held| held.repo.forge == Forge::Github);
        for batch in github.chunks(BATCH) {
            let (shared, index) = (Arc::clone(self.shared), Arc::clone(&self.index));
            let (batch, term) = (batch.to_vec(), self.term.clone());
            self.steps.spawn(async move {
                Step::Searched(search_github(&shared, &index, batch, &term).await)
            });
        }
        for held in gitlab {
            let (shared, term) = (Arc::clone(self.shared), self.term.clone());
            self.steps
                .spawn(async move { Step::Searched(search_gitlab(&shared, held, &term).await) });
        }
    }

    /// Takes in one call: where its sources stand, and its hits.
    fn searched(&mut self, found: Found) {
        for held in &found.asked {
            let problem = match (self.viewers.get(&held.repo.host), &found.hits) {
                (Some(Err(problem)), _) | (_, Err(problem)) => Some(problem.clone()),
                _ => None,
            };
            self.report(held, problem.as_ref());
            if found.cut {
                self.cut.insert(held.id());
            }
        }
        let lists = &self.shared.integrations.forge_issues.lists;
        for (held, issue) in found.hits.into_iter().flatten() {
            if let Some(Some(login)) = self.logins.get(&held.repo.host) {
                let row = issue.row(&held, login);
                let row = lists.current(&held.id(), row, self.mark);
                self.list.rows.push(row);
            }
        }
    }

    /// Says where the sources of `held` stand: done, with `problem` if the
    /// search of it failed.
    fn report(&mut self, held: &Repository, problem: Option<&SourceProblem>) {
        self.unfinished.remove(&held.id());
        let sources = held.projects.iter().map(|&project| SourceFreshness {
            source: source_of(held, project),
            fetched_at: None,
            refreshing: false,
            failure: problem.cloned(),
            failure_since: None,
        });
        self.list.sources.extend(sources);
    }

    /// The answer: what of `asked` isn't done failed, and each repository
    /// names whose hits it has, or who was last seen on a host never checked.
    fn finish(mut self, asked: &[Repository]) -> ForgeIssueList {
        for held in asked {
            if self.unfinished.contains(&held.id()) {
                self.report(held, Some(&call::failed(held.repo.forge)));
            }
        }
        for (listed, held) in self.list.repositories.iter_mut().zip(asked) {
            let host = &held.repo.host;
            listed.viewer = match self.logins.get(host) {
                Some(login) => login.clone(),
                None => super::known_viewer(self.shared, host),
            };
        }
        bounded(&mut self.list.rows, &mut self.cut);
        self.list.cut = self.cut.into_iter().collect();
        self.list
    }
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

/// The issue number `term` is, written `42` or `#42`; `None` for words.
fn numbered(term: &str) -> Option<u64> {
    let term = term.trim();
    term.strip_prefix('#').unwrap_or(term).parse().ok()
}

/// One GitHub search over the repositories `asked`, which are of `index`: the
/// most recently updated hits, or for a number the best matches, which start
/// with the issues of that number.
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
    let order = if numbered(term).is_some() {
        ""
    } else {
        "&sort=updated&order=desc"
    };
    let path = format!(
        "search/issues?q={}{order}&per_page={HITS}",
        index::encoded(&query)
    );
    let ask = Ask {
        shared,
        dir: &dir,
        waited: false,
    };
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
                    (held.repo.forge == Forge::Github).then(|| (held.clone(), issue))
                })
                .collect());
        }
        Err(miss) => found.hits = Err(miss.problem(Forge::Github)),
    }
    found
}

/// The issues of the GitLab project of `held` whose text holds `term`, and
/// the one whose number it is, which GitLab's search doesn't look at. Beside
/// them, whether there were more than one answer holds.
///
/// # Errors
///
/// The [`Miss`] of the call that failed.
async fn gitlab_hits(
    ask: Ask<'_>,
    held: &Repository,
    term: &str,
) -> Result<(Vec<GitlabIssue>, bool), Miss> {
    let host = &held.repo.host;
    let issues = format!(
        "projects/{}/issues?state=all&issue_type=issue&order_by=updated_at&sort=desc&per_page={HITS}",
        index::encoded(&held.repo.path)
    );
    let words: String = term.trim().chars().take(WORDS).collect();
    let words = index::encoded(&words);
    let mut hits: Vec<GitlabIssue> = ask
        .gitlab_get(
            host,
            &format!("{issues}&in=title,description&search={words}"),
        )
        .await?;
    let cut = hits.len() >= HITS;
    if let Some(number) = numbered(term) {
        let named: Vec<GitlabIssue> = ask
            .gitlab_get(host, &format!("{issues}&iids[]={number}"))
            .await?;
        hits.retain(|hit| hit.iid != number);
        hits.extend(named);
    }
    Ok((hits, cut))
}

/// One search of the GitLab project of `held`.
async fn search_gitlab(shared: &Arc<Shared>, held: Repository, term: &str) -> Found {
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
        waited: false,
    };
    let read = gitlab_hits(ask, &held, term).await;
    let cut = read.as_ref().is_ok_and(|(_, cut)| *cut);
    let hits = read
        .map(|(hits, _)| {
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
