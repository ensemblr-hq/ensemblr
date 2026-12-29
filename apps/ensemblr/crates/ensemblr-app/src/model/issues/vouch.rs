//! Whether an Environment still vouches for what one of its users read of a
//! forge repository (ADR 0314): the one decision behind held and incoming
//! search hits, saved rows and late write answers.

use ensemblr_client::integrations::{
    ForgeIssueList, ForgeRepository, SourceProblem, TrackerSource,
};
use ensemblr_core::ProjectId;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::ContainerId;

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

/// Returns the Project of `source` when it is a forge Project whose repository
/// isn't named.
fn unnamed(source: &TrackerSource) -> Option<ProjectId> {
    match source {
        TrackerSource::Github {
            project,
            repo: None,
        }
        | TrackerSource::Gitlab {
            project,
            repo: None,
        } => Some(*project),
        _ => None,
    }
}

/// Returns the Projects `list` says read `repository`.
pub(super) fn readers(list: &ForgeIssueList, repository: &ForgeRepository) -> Vec<ProjectId> {
    list.sources
        .iter()
        .filter(|held| reads(&held.source, repository))
        .filter_map(|held| match held.source {
            TrackerSource::Github { project, .. } | TrackerSource::Gitlab { project, .. } => {
                Some(project)
            }
            TrackerSource::Linear { .. } | TrackerSource::Kaneo { .. } => None,
        })
        .collect()
}

/// Returns whether the daemon is still naming a repository of `list`.
pub(super) fn naming(list: &ForgeIssueList) -> bool {
    list.sources
        .iter()
        .any(|held| held.refreshing && unnamed(&held.source).is_some())
}

/// Returns whether a repository `list` doesn't name may yet be in it: one of
/// `takers`, the Projects it is known to belong to, is still being named or
/// couldn't be for a passing reason.
fn may_return(list: &ForgeIssueList, takers: &[ProjectId]) -> bool {
    list.sources.iter().any(|held| {
        let passing = held
            .failure
            .as_ref()
            .is_some_and(|problem| !problem.signs_out());
        unnamed(&held.source).is_some_and(|project| takers.contains(&project))
            && (held.refreshing || passing)
    })
}

/// Returns whether `list` says nobody is signed in to read `repository`.
fn signed_out(list: &ForgeIssueList, repository: &ForgeRepository) -> bool {
    list.sources
        .iter()
        .filter(|held| reads(&held.source, repository))
        .any(|held| held.failure.as_ref().is_some_and(SourceProblem::signs_out))
}

/// Returns whether who reads `repository` is unresolved in `list`: nobody is
/// signed out of it, and it is being read or failed for a passing reason.
fn unresolved(list: &ForgeIssueList, repository: &ForgeRepository) -> bool {
    !signed_out(list, repository)
        && list
            .sources
            .iter()
            .filter(|held| reads(&held.source, repository))
            .any(|held| held.refreshing || held.failure.is_some())
}

/// Returns whether `list`, an Environment's latest answer, still lets it show
/// what `viewer` read in the repository `id` of the Projects `takers`: that
/// user reads it, or who does is not known yet. A confirmed sign-out, another
/// user or a removal ends it.
pub(super) fn vouches(list: &ForgeIssueList, id: &str, viewer: &str, takers: &[ProjectId]) -> bool {
    let held = list
        .repositories
        .iter()
        .find(|held| held.container.id == id);
    let Some(repository) = held else {
        return may_return(list, takers);
    };
    repository
        .viewer
        .as_ref()
        .map_or_else(|| unresolved(list, repository), |now| now == viewer)
}

/// Returns each repository `answer`, a search's, read otherwise than `list`
/// says, with the user it named: one `list` doesn't vouch for, or nobody,
/// signed out, of a repository `list` doesn't say that of.
pub(super) fn disputed(
    list: &ForgeIssueList,
    answer: &ForgeIssueList,
) -> Vec<(Option<ContainerId>, Option<String>)> {
    let disagrees = |read: &&ForgeRepository| {
        let id = &read.container.id;
        let Some(viewer) = &read.viewer else {
            let listed = list
                .repositories
                .iter()
                .find(|held| held.container.id == *id);
            return signed_out(answer, read)
                && listed.is_some_and(|held| held.viewer.is_some() || !signed_out(list, held));
        };
        !vouches(list, id.as_str(), viewer, &readers(answer, read))
    };
    answer
        .repositories
        .iter()
        .filter(disagrees)
        .map(|read| (Some(read.container.id.clone()), read.viewer.clone()))
        .collect()
}
