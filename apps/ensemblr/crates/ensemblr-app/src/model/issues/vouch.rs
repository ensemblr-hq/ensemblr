//! Whether an Environment still vouches for what one of its users read of a
//! forge repository (ADR 0314): the one decision behind held and incoming
//! search hits, saved rows and late write answers.

use ensemblr_client::integrations::{
    ForgeIssueList, ForgeRepository, SourceFreshness, SourceProblem, TrackerSource,
};
use ensemblr_core::forge::Forge;

/// Returns whether `problem` means nobody is signed in who could be shown
/// these rows: no user, or no program to ask as one.
fn signs_out(problem: &SourceProblem) -> bool {
    matches!(
        problem,
        SourceProblem::GhMissing
            | SourceProblem::GhNotAuthenticated
            | SourceProblem::GlabMissing
            | SourceProblem::GlabNotAuthenticated { .. }
    )
}

/// Returns the repository `source` reads, `None` while it isn't named.
fn repo_of(source: &TrackerSource) -> Option<(Forge, &str)> {
    let (forge, repo) = match source {
        TrackerSource::Github { repo, .. } => (Forge::Github, repo),
        TrackerSource::Gitlab { repo, .. } => (Forge::Gitlab, repo),
        TrackerSource::Linear { .. } | TrackerSource::Kaneo { .. } => return None,
    };
    repo.as_deref().map(|repo| (forge, repo))
}

/// Returns whether `source` reads `repository`: GitHub names it by its path,
/// GitLab by its host and path.
fn reads(source: &TrackerSource, repository: &ForgeRepository) -> bool {
    repo_of(source).is_some_and(|(forge, repo)| {
        let held = match forge {
            Forge::Github => &repository.container.key,
            Forge::Gitlab => &repository.container.id,
        };
        forge == repository.forge && repo.eq_ignore_ascii_case(held)
    })
}

/// Returns whether `source` is a forge Project whose repository isn't named.
fn unnamed(source: &TrackerSource) -> bool {
    matches!(
        source,
        TrackerSource::Github { repo: None, .. } | TrackerSource::Gitlab { repo: None, .. }
    )
}

/// Returns whether the daemon is still naming a repository of `list`.
pub(super) fn naming(list: &ForgeIssueList) -> bool {
    list.sources
        .iter()
        .any(|held| held.refreshing && unnamed(&held.source))
}

/// Returns whether a repository `list` doesn't name may yet be in it:
/// something is being read, or a Project couldn't be named for a passing
/// reason.
fn may_return(list: &ForgeIssueList) -> bool {
    list.sources.iter().any(|held| {
        let passing = held
            .failure
            .as_ref()
            .is_some_and(|problem| !signs_out(problem));
        held.refreshing || (passing && unnamed(&held.source))
    })
}

/// Returns whether who reads `repository` is unresolved in `list`: nobody is
/// signed out of it, and it is being read or failed for a passing reason.
fn unresolved(list: &ForgeIssueList, repository: &ForgeRepository) -> bool {
    let sources = || {
        list.sources
            .iter()
            .filter(|held| reads(&held.source, repository))
    };
    let signed_out = |held: &SourceFreshness| held.failure.as_ref().is_some_and(signs_out);
    !sources().any(signed_out) && sources().any(|held| held.refreshing || held.failure.is_some())
}

/// Returns whether `list`, an Environment's latest answer, still lets it show
/// what `viewer` read in the repository `id`: that user reads it, or who does
/// is not known yet. A confirmed sign-out, another user or a removal ends it.
pub(super) fn vouches(list: &ForgeIssueList, id: &str, viewer: &str) -> bool {
    let held = list
        .repositories
        .iter()
        .find(|held| held.container.id == id);
    let Some(repository) = held else {
        return may_return(list);
    };
    repository
        .viewer
        .as_ref()
        .map_or_else(|| unresolved(list, repository), |now| now == viewer)
}
