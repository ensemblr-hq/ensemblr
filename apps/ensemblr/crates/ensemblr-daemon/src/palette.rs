//! The command palette's matches (phase 15 §1.8, §2.5, Builder B):
//! `nucleo-matcher` over Workspaces (name, then branch; the better of the
//! two), Projects and Sessions by name, and one Workspace's files from
//! phase 8's file index (`files::index`), reused rather than asked again.
//! One matcher is reused and nothing is allocated per item; the answer
//! carries ids, scores and positions, as the app has every label.
//!
//! Within a group the best score comes first, then the newest (ids are
//! `UUIDv7`, so a larger id is a younger thing). Files keep the index's own
//! order and positions; their score is the same matcher's, so the app can
//! rank the Files group against the others.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ensemblr_core::{Lifecycle, WorkspaceId};
use ensemblr_protocol::settings::{FilesIndex, Hit, MatchedOn, PaletteResults, SettingsResponse};
use ensemblr_protocol::{Failure, FileMatch, IndexState, Response};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Matcher, Utf32Str};

use crate::config::Config;
use crate::shared::Shared;

/// The matcher and its buffers, reused between queries.
#[derive(Debug)]
pub(crate) struct Service {
    scorer: Mutex<Scorer>,
}

/// One query's matcher, with the buffers each item reuses.
struct Scorer {
    matcher: Matcher,
    chars: Vec<char>,
    indices: Vec<u32>,
}

impl std::fmt::Debug for Scorer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scorer").finish_non_exhaustive()
    }
}

impl Scorer {
    /// `text`'s score against `pattern`, with its matched positions in
    /// `self.indices`, sorted, once each.
    fn score(&mut self, pattern: &Pattern, text: &str) -> Option<u32> {
        self.indices.clear();
        let haystack = Utf32Str::new(text, &mut self.chars);
        let score = pattern.indices(haystack, &mut self.matcher, &mut self.indices)?;
        self.indices.sort_unstable();
        self.indices.dedup();
        Some(score)
    }
}

impl Service {
    /// The service for a daemon run with `config`.
    pub(crate) fn new(config: &Config) -> Self {
        let _ = config;
        Self {
            scorer: Mutex::new(Scorer {
                matcher: Matcher::new(nucleo_matcher::Config::DEFAULT),
                chars: Vec::new(),
                indices: Vec::new(),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Scorer> {
        self.scorer.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The best `limit` hits, best first and then newest, kept as they come.
struct Best<T> {
    limit: usize,
    hits: Vec<Hit<T>>,
}

impl<T: Ord> Best<T> {
    const fn new(limit: usize) -> Self {
        Self {
            limit,
            hits: Vec::new(),
        }
    }

    /// Keeps `id` if it is among the best so far.
    fn offer(&mut self, id: T, score: u32, positions: &[u32], on: MatchedOn) {
        let worse = |hit: &Hit<T>| (hit.score, &hit.id) < (score, &id);
        if self.hits.len() == self.limit && !self.hits.last().is_some_and(worse) {
            return;
        }
        let at = self.hits.partition_point(|hit| !worse(hit));
        self.hits.insert(
            at,
            Hit {
                id,
                score,
                positions: positions.to_vec(),
                on,
            },
        );
        self.hits.truncate(self.limit);
    }
}

/// The matches for `query`, number `seq` → `PaletteResults`.
///
/// # Errors
///
/// `unknown_workspace` when `workspace` names none.
pub(crate) async fn search(
    shared: &Arc<Shared>,
    seq: u32,
    query: &str,
    workspace: Option<WorkspaceId>,
    limit: u16,
) -> Result<Response, Failure> {
    if let Some(workspace) = workspace
        && !shared.state.records().workspaces.contains_key(&workspace)
    {
        return Err(Failure::UnknownWorkspace { workspace });
    }
    let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
    let mut results = PaletteResults {
        seq,
        workspaces: Vec::new(),
        projects: Vec::new(),
        sessions: Vec::new(),
        files: Vec::new(),
        files_index: FilesIndex::NoWorkspace,
    };
    if pattern.atoms.is_empty() {
        return Ok(answer(results));
    }
    match_records(shared, &pattern, usize::from(limit), &mut results);
    if let Some(workspace) = workspace {
        let found = crate::files::index::search(shared, workspace, query, limit, false).await;
        (results.files, results.files_index) = files(shared, &pattern, found)?;
    }
    Ok(answer(results))
}

fn answer(results: PaletteResults) -> Response {
    Response::Settings(SettingsResponse::PaletteResults { results })
}

/// Workspaces, Projects and Sessions matched under the records' lock,
/// which no item's text leaves.
fn match_records(shared: &Shared, pattern: &Pattern, limit: usize, results: &mut PaletteResults) {
    let mut scorer = shared.settings.palette.lock();
    let records = shared.state.records();
    let mut projects = Best::new(limit);
    for entry in records.projects.values() {
        let project = &entry.project;
        if let Some(score) = scorer.score(pattern, project.name.as_str()) {
            projects.offer(project.id, score, &scorer.indices, MatchedOn::Name);
        }
    }
    let mut workspaces = Best::new(limit);
    let mut sessions = Best::new(limit);
    let live = records
        .workspaces
        .values()
        .map(|entry| &entry.workspace)
        .filter(|workspace| workspace.lifecycle == Lifecycle::Live);
    for workspace in live {
        let name = scorer
            .score(pattern, workspace.name.as_str())
            .map(|score| (score, scorer.indices.clone(), MatchedOn::Name));
        let branch = scorer
            .score(pattern, workspace.branch.as_str())
            .map(|score| (score, MatchedOn::Branch));
        match (name, branch) {
            (Some((named, _, _)), Some((score, on))) if score > named => {
                workspaces.offer(workspace.id, score, &scorer.indices, on);
            }
            (Some((score, positions, on)), _) => {
                workspaces.offer(workspace.id, score, &positions, on);
            }
            (None, Some((score, on))) => workspaces.offer(workspace.id, score, &scorer.indices, on),
            (None, None) => {}
        }
        for (id, record) in &workspace.sessions {
            let Some(name) = record.name.as_deref().filter(|_| !record.closed) else {
                continue;
            };
            if let Some(score) = scorer.score(pattern, name) {
                sessions.offer(*id, score, &scorer.indices, MatchedOn::Name);
            }
        }
    }
    results.projects = projects.hits;
    results.workspaces = workspaces.hits;
    results.sessions = sessions.hits;
}

/// The index's answer as the palette's Files group: its order and
/// positions, each scored by the same matcher; an archived Workspace's
/// files are unavailable.
fn files(
    shared: &Shared,
    pattern: &Pattern,
    found: Result<(Vec<FileMatch>, IndexState), Failure>,
) -> Result<(Vec<Hit<String>>, FilesIndex), Failure> {
    let (matches, state) = match found {
        Ok(found) => found,
        Err(failure @ Failure::UnknownWorkspace { .. }) => return Err(failure),
        Err(failure) => {
            tracing::debug!(%failure, "the palette's files are unavailable");
            return Ok((Vec::new(), FilesIndex::Unavailable));
        }
    };
    let mut scorer = shared.settings.palette.lock();
    let hits: Vec<Hit<String>> = matches
        .into_iter()
        .map(|found| {
            let path = found.path.to_string_lossy().into_owned();
            let score = scorer.score(pattern, &path).unwrap_or(0);
            Hit {
                id: path,
                score,
                positions: found.positions,
                on: MatchedOn::Path,
            }
        })
        .collect();
    let index = match state {
        IndexState::Building => FilesIndex::Building,
        // shortcut: phase 8's `Ready` carries no size, so this is the hits'
        // count; give it the index's once `IndexState` has one.
        IndexState::Ready => FilesIndex::Ready {
            count: u32::try_from(hits.len()).unwrap_or(u32::MAX),
        },
        IndexState::Capped { cap } => FilesIndex::Ready { count: cap },
    };
    Ok((hits, index))
}

#[cfg(test)]
mod tests {
    use ensemblr_protocol::settings::MatchedOn;

    use super::Best;

    #[test]
    fn the_best_keeps_the_top_scores_then_the_newest() {
        let mut best = Best::new(3);
        for (id, score) in [(1, 10), (2, 30), (3, 20), (4, 30), (5, 5), (6, 20)] {
            best.offer(id, score, &[], MatchedOn::Name);
        }

        let kept: Vec<(u32, u32)> = best.hits.iter().map(|hit| (hit.id, hit.score)).collect();

        assert_eq!(kept, [(4, 30), (2, 30), (6, 20)]);
    }
}
