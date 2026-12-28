//! Merging a pull request in two steps, and the close-out that follows a
//! merge however it happened (Builder B; Ensemblr 0.2 ADR 0023, 0082,
//! 0086). The preview shows what would block the merge and what happens
//! after it; the merge itself runs `gh pr merge` against the previewed
//! head.
use serde::{Deserialize, Serialize};

use super::CommitId;
use super::closing::ClosingIssues;
use super::pr::{Check, CheckState, PrRef, PrState, failed};
use crate::{BaseBranch, RepoPath, Source, Tracker};

/// How a pull request merges.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeMethod {
    /// One squashed commit: the default.
    #[default]
    Squash,
    /// A merge commit.
    Merge,
    /// The commits rebased onto the base.
    Rebase,
}

/// A GitLab project's merge method: what its settings force, which no
/// per-merge choice overrides (ADR 0242).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectMergeMethod {
    /// A merge commit (`merge`).
    MergeCommit,
    /// A merge commit, only when the branch is rebased (`rebase_merge`).
    SemiLinear,
    /// A fast-forward merge (`ff`).
    FastForward,
}

/// A GitLab project's squash setting (`squash_option`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SquashOption {
    /// Never: the merge dialog offers no squash.
    Never,
    /// Always: the merge squashes and the dialog can't turn it off.
    Always,
    /// The dialog offers it, on.
    DefaultOn,
    /// The dialog offers it, off.
    DefaultOff,
}

/// What a GitLab project's settings force on a merge request's merge: the
/// merge dialog names the method and offers the squash only as
/// [`SquashOption`] allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GitlabMergePolicy {
    /// The project's merge method.
    pub method: ProjectMergeMethod,
    /// Its squash setting.
    pub squash: SquashOption,
}

/// Who merged it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeOrigin {
    /// The user, with the merge dialog or the CLI.
    Button,
    /// An agent, through the Control layer (phase 12). It never archives.
    Agent,
    /// Nobody here: a refresh saw it merged on the forge.
    Observed,
}

/// What stands in a merge's way.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "blocker", rename_all = "snake_case")]
pub enum Blocker {
    /// It is a draft: Mark ready comes first.
    Draft,
    /// Checks failed; merging anyway is the warned override.
    ChecksFailing {
        /// Their names.
        names: Vec<String>,
    },
    /// Checks still run; merging anyway is the warned override.
    ChecksPending {
        /// How many.
        count: u32,
    },
    /// It conflicts with its base: GitHub refuses it.
    Conflicts,
    /// It isn't open.
    NotOpen,
}

/// The issue a Workspace came from, which the close-out completes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkedIssue {
    /// Its page.
    pub url: String,
    /// Where it is tracked.
    pub tracker: Tracker,
}

/// What the preview expects of the local Base branch after the merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BaseSyncPlan {
    /// It will be fast-forwarded.
    FastForward,
    /// It is the remote's already.
    UpToDate,
    /// It has commits of its own, so it is left alone.
    Diverged,
    /// Another worktree has it checked out, so it is left alone.
    CheckedOutElsewhere,
    /// `update_base_after_merge` is off.
    Disabled,
    /// It has no upstream to follow.
    NoUpstream,
    /// That can't be known before the merge.
    Unknown,
}

/// What happens after the merge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AfterMerge {
    /// The card moves to Done.
    pub card_done: bool,
    /// The issue that closes, if any.
    pub issue: Option<LinkedIssue>,
    /// The other issues the description's closing lines name (ADR 0300).
    #[serde(default, skip_serializing_if = "ClosingIssues::is_empty")]
    pub further: ClosingIssues,
    /// The local Base branch.
    pub base: Option<BaseBranch>,
    /// What becomes of it.
    pub base_sync: BaseSyncPlan,
    /// The Workspace is archived (`archive_after_merge`, never for an
    /// agent's merge).
    pub archive: bool,
}

/// The merge dialog's summary: the first step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergePreview {
    /// This head carries commits whose ids must be preserved.
    pub preserve_commits: bool,
    /// The pull request.
    pub pr: PrRef,
    /// Its title.
    pub title: String,
    /// Where it stands.
    pub state: PrState,
    /// The head the merge will insist on (`--match-head-commit`).
    pub head: CommitId,
    /// Its checks, required ones marked.
    pub checks: Vec<Check>,
    /// How many checks still run.
    pub pending: u32,
    /// The Workspace's unresolved comments.
    pub unresolved_comments: u32,
    /// Its todos not done.
    pub open_todos: u32,
    /// The files that conflict with the base.
    pub conflicts: Vec<RepoPath>,
    /// What stands in the way.
    pub blockers: Vec<Blocker>,
    /// What happens after.
    pub after: AfterMerge,
    /// The methods the repository allows, the default first.
    pub methods: Vec<MergeMethod>,
    /// How many Child worktrees of the Workspace haven't merged back. The
    /// dialog warns; it never blocks (ADR 0205).
    pub unmerged_worktrees: u32,
    /// What a GitLab project forces on the merge; `None` on GitHub.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge_policy: Option<GitlabMergePolicy>,
    /// Whether the dialog may offer to merge past failing or pending checks
    /// (GitHub's `--admin`); false on GitLab, which has no such override.
    pub override_available: bool,
}

/// What became of the linked issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueCloseOut {
    /// The Workspace has none.
    NoLinkedIssue,
    /// It was completed.
    Closed,
    /// It was done or canceled already, and left alone.
    AlreadyDone,
    /// Left open without a reason on record. Only old records hold it.
    Deferred,
    /// Completing it failed; the daemon's log says why.
    Failed,
}

/// The tracker whose missing account left a linked issue open. It stands
/// beside [`IssueCloseOut::Failed`] rather than being a value of it: a build
/// without the field still reads the record, and skips one with a value it
/// doesn't know.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnconnectedTracker {
    /// The issue's Linear organization isn't connected, or has to be
    /// connected again.
    Linear,
    /// No Kaneo account, or more than one, matches the issue.
    Kaneo,
}

/// What became of the local Base branch (Ensemblr 0.2 ADR 0086).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum LocalBaseSync {
    /// It was fast-forwarded.
    FastForwarded,
    /// It was the remote's already.
    UpToDate,
    /// It has commits of its own: never touched.
    Diverged,
    /// The root clone has it checked out and git refused the fast-forward.
    Blocked {
        /// Git's first line on its error output.
        detail: Option<String>,
    },
    /// Another worktree has it checked out.
    CheckedOutElsewhere,
    /// The worktrees couldn't be listed, or the fetch failed.
    Unavailable,
    /// `update_base_after_merge` is off.
    Disabled,
    /// It has no upstream.
    NoUpstream,
}

/// What a merge did. A refusal is a `Failure` code; phase 12 turns it into
/// its tool's `Failed { code }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum MergeOutcome {
    /// It merged, and was closed out.
    Merged {
        /// The pull request.
        number: u64,
        /// The linked issue.
        issue: IssueCloseOut,
        /// Why `issue` failed, when no account reached it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unconnected: Option<UnconnectedTracker>,
        /// The other issues the description's closing lines name (ADR 0300).
        #[serde(default, skip_serializing_if = "ClosingIssues::is_empty")]
        further: ClosingIssues,
        /// The local Base branch.
        base: LocalBaseSync,
        /// Whether the Workspace was archived.
        archived: bool,
    },
    /// A merge queue took it; the close-out follows when a refresh sees it
    /// merged.
    Queued {
        /// The pull request.
        number: u64,
    },
}

/// The issue `source` links, if it is one.
#[must_use]
pub fn linked_issue(source: &Source) -> Option<LinkedIssue> {
    match source {
        Source::Issue { url, tracker, .. } => Some(LinkedIssue {
            url: url.clone(),
            tracker: tracker.clone(),
        }),
        _ => None,
    }
}

/// What blocks merging a pull request in `state` with `checks`, conflicting
/// with its base or not. A check branch protection doesn't require
/// (`required: Some(false)`) blocks nothing; one not known to be either
/// counts.
#[must_use]
pub fn blockers(state: &PrState, checks: &[Check], conflicting: bool) -> Vec<Blocker> {
    if matches!(state, PrState::Merged { .. } | PrState::Closed) {
        return vec![Blocker::NotOpen];
    }
    let mut blockers = Vec::new();
    if *state == PrState::Draft {
        blockers.push(Blocker::Draft);
    }
    let counted = || checks.iter().filter(|check| check.required != Some(false));
    let names: Vec<String> = counted()
        .filter(|check| failed(check))
        .map(|check| check.name.clone())
        .collect();
    if !names.is_empty() {
        blockers.push(Blocker::ChecksFailing { names });
    }
    let pending = counted()
        .filter(|check| check.state == CheckState::Pending)
        .count();
    if pending > 0 {
        blockers.push(Blocker::ChecksPending {
            count: u32::try_from(pending).unwrap_or(u32::MAX),
        });
    }
    if conflicting {
        blockers.push(Blocker::Conflicts);
    }
    blockers
}

#[cfg(test)]
mod tests {
    use super::{Blocker, blockers};
    use crate::review::pr::{Check, CheckState, PrState};

    fn check(name: &str, state: CheckState, required: Option<bool>) -> Check {
        Check {
            name: name.to_owned(),
            state,
            required,
            link: None,
            workflow: None,
        }
    }

    #[test]
    fn a_closed_or_merged_pull_request_is_blocked_by_that_alone() {
        let failing = [check("ci", CheckState::Fail, None)];
        assert_eq!(
            blockers(&PrState::Closed, &failing, true),
            [Blocker::NotOpen]
        );
        assert_eq!(
            blockers(&PrState::Merged { at: 1 }, &[], false),
            [Blocker::NotOpen]
        );
    }

    #[test]
    fn a_draft_failing_and_pending_checks_and_conflicts_each_block() {
        let checks = [
            check("lint", CheckState::Fail, Some(true)),
            check("docs", CheckState::Cancelled, None),
            check("test", CheckState::Pending, None),
            check("build", CheckState::Pending, Some(true)),
            check("pass", CheckState::Pass, Some(true)),
            check("skip", CheckState::Skipped, None),
        ];

        assert_eq!(
            blockers(&PrState::Draft, &checks, true),
            [
                Blocker::Draft,
                Blocker::ChecksFailing {
                    names: vec!["lint".to_owned(), "docs".to_owned()],
                },
                Blocker::ChecksPending { count: 2 },
                Blocker::Conflicts,
            ]
        );
        assert_eq!(blockers(&PrState::Open, &checks[4..], false), []);
    }

    #[test]
    fn a_check_protection_doesnt_require_blocks_nothing() {
        let checks = [
            check("optional", CheckState::Fail, Some(false)),
            check("slow", CheckState::Pending, Some(false)),
        ];

        assert_eq!(blockers(&PrState::Open, &checks, false), []);
    }
}
