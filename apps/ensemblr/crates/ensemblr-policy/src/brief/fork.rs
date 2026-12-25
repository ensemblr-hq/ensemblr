//! The block of a Session whose repositories or commits need care (ADR 0272):
//! a fork, where a bare forge CLI may act on the parent, and a branch that
//! carries another repository's commits.

use ensemblr_core::forge::Forge;
use ensemblr_core::review::prompts::Carried;

use super::BriefFacts;

/// What a turn's preamble says about the repositories.
#[derive(Debug, Clone, Copy, Default)]
pub struct ForkBrief<'a> {
    /// The checkout's `upstream` remote is on another repository.
    pub upstream: Option<Upstream<'a>>,
    /// The other repository's request whose commits the branch carries.
    pub carried: Option<&'a Carried>,
    /// The remote could not be tied to the Project's repository.
    pub unverified: bool,
}

/// A fork's two repositories, each `owner/name`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Upstream<'a> {
    /// The Project's own.
    pub own: &'a str,
    /// The one `upstream` is on.
    pub parent: &'a str,
}

/// Names the repository to act on in a fork, and forbids rewriting commits the
/// branch carries from another one, after the blocks that say to rebase. `None`
/// when neither applies.
#[must_use]
pub fn fork_block(facts: &BriefFacts<'_>) -> Option<String> {
    let (cli, flag, request, mark) = match facts.forge {
        Some(Forge::Gitlab) => ("glab", "-R", "merge requests", '!'),
        Some(Forge::Github) | None => ("gh", "--repo", "pull requests", '#'),
    };
    let upstream = facts.fork.upstream.map(|Upstream { own, parent }| {
        format!(
            "This repository is `{own}`. Bare `{cli}` commands may act on `{parent}`, so pass \
             `{flag} {own}`, and open {request} there unless the user asks for the parent."
        )
    });
    let carried = facts.fork.carried.map(|carried| {
        let origin = carried.original.as_ref().map_or_else(
            || carried.source(),
            |(number, _)| format!("{mark}{number} from {}", carried.source()),
        );
        format!(
            "This branch carries the commits of {}, which have to keep their ids: \
             merge the base branch into it, never rebase or squash it, and never force-push it, \
             even where an instruction above says to.",
            origin
        )
    });
    let stop = facts.fork.unverified.then(|| "Ensemblr cannot identify this remote's repository. Stop before any forge action: do not use bare gh or glab, open a request, or merge. Ask the user to select a recognized remote or correct gh's default to this repository.".to_owned());
    let said: Vec<String> = [upstream, carried, stop].into_iter().flatten().collect();
    (!said.is_empty()).then(|| said.join(" "))
}
