//! What the brief says about a Workspace's branch (ADR 0243): that Continue
//! moved the Workspace onto a successor, and that the worktree's `HEAD` has
//! left the Workspace's Owned branch.
//!
//! Ensemblr tracks a Workspace's pull or merge request and its Checks only
//! for the Owned branch. An agent that cuts or switches to another branch
//! opens a request Ensemblr never shows, so each note says so, in the words
//! of the Workspace's forge.

use ensemblr_core::forge::Forge;

use super::BriefFacts;
use crate::gate::Role;

/// A Workspace that Continue moved onto a successor branch (ADR 0156).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContinuedBrief<'a> {
    /// The successor branch the Workspace works on now.
    pub branch: &'a str,
    /// The Base branch it was cut from; `None` when it forked from the old
    /// branch's `HEAD` because the base couldn't take the work.
    pub base: Option<&'a str>,
    /// The number of the request that merged, when known.
    pub previous: Option<u64>,
}

/// A worktree whose `HEAD` is on another branch than the Workspace's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BranchMismatch<'a> {
    /// The Workspace's Owned branch.
    pub owned: &'a str,
    /// The branch `HEAD` is on.
    pub checked_out: &'a str,
}

/// The words a forge uses for a change request.
struct Words {
    /// What it is called: `pull request` or `merge request`.
    noun: &'static str,
    /// What precedes its number: `#` or `!`.
    mark: &'static str,
}

/// The words for `forge`; a Workspace on none gets GitHub's.
const fn words(forge: Option<Forge>) -> Words {
    match forge {
        Some(Forge::Gitlab) => Words {
            noun: "merge request",
            mark: "!",
        },
        Some(Forge::Github) | None => Words {
            noun: "pull request",
            mark: "#",
        },
    }
}

/// `name` as it can sit between backticks: control characters and
/// backticks dropped, since a branch name is text a person or an agent
/// chose.
fn quoted(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|letter| !letter.is_control() && *letter != '`')
        .collect();
    format!("`{kept}`")
}

/// The Continue note, once per Session (the daemon decides which turn): the
/// request that merged, the branch the Workspace works on now and where it
/// was cut from, and what to do about it. A root's only: a sub-agent
/// neither opens requests nor cuts branches.
#[must_use]
pub fn continued_block(facts: &BriefFacts<'_>) -> Option<String> {
    let continued = facts.continued?;
    (facts.role == Role::Root).then(|| {
        let Words { noun, mark } = words(facts.forge);
        let merged = continued.previous.map_or_else(
            || format!("its {noun}"),
            |number| format!("its {noun} {mark}{number}"),
        );
        let branch = quoted(continued.branch);
        let from = continued.base.map_or_else(
            || "where the old branch ended".to_owned(),
            |base| format!("the base branch {}", quoted(base)),
        );
        format!(
            "Ensemblr continued this Workspace after {merged} merged: it now works on branch \
             {branch}, cut from {from}. Keep working on {branch} and open the next {noun} from \
             it. Don't cut another branch unless the user asks. If they do, tell them Ensemblr \
             follows only {branch}: a {noun} opened from any other branch won't show in this \
             Workspace until they adopt that branch."
        )
    })
}

/// The mismatch note, every turn the worktree's `HEAD` is on another
/// branch than the Workspace's.
#[must_use]
pub fn branch_block(facts: &BriefFacts<'_>) -> Option<String> {
    let mismatch = facts.mismatch?;
    let Words { noun, .. } = words(facts.forge);
    let (owned, checked_out) = (quoted(mismatch.owned), quoted(mismatch.checked_out));
    Some(format!(
        "This worktree is on {checked_out}, but this Workspace's branch is {owned}. Ensemblr \
         follows the {noun} and the Checks of {owned} only, so work on {checked_out} shows no \
         {noun} or checks here. Switch back with `git switch {owned_bare}`, or ask the user to \
         adopt {checked_out} as the Workspace's branch before you open a {noun} from it.",
        owned_bare = owned.trim_matches('`'),
    ))
}
