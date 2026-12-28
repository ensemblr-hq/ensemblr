//! The merge and discard dialogs, and what a merge did.

use ensemblr_core::forge::Forge;
use ensemblr_core::review::merge::{
    BaseSyncPlan, Blocker, IssueCloseOut, LocalBaseSync, MergeMethod, MergeOutcome,
    ProjectMergeMethod, UnconnectedTracker,
};
use ensemblr_lang::Msg;

use crate::strings::forge::forge_arg;
use crate::strings::review::closing;
use crate::strings::{msg, tr, tr_with};

/// The merge dialog's title.
pub(crate) fn merge_title(number: u64, forge: Option<Forge>) -> String {
    tr_with(
        "review-dialogs-merge-title",
        &[forge_arg(forge), ("number", number.into())],
    )
}

/// The line that names a GitLab project's merge method, which no
/// per-merge choice changes.
pub(crate) fn gitlab_method(method: ProjectMergeMethod) -> String {
    let key = match method {
        ProjectMergeMethod::MergeCommit => "merge-commit",
        ProjectMergeMethod::SemiLinear => "semi-linear",
        ProjectMergeMethod::FastForward => "fast-forward",
    };
    tr_with("review-dialogs-gitlab-method", &[("method", key.into())])
}

/// The squash toggle's label.
pub(crate) const SQUASH: Msg = msg("review-dialogs-squash");
/// Beside the squash toggle when the project always squashes.
pub(crate) const SQUASH_ALWAYS: Msg = msg("review-dialogs-squash-always");
/// Beside the squash toggle when the project never squashes.
pub(crate) const SQUASH_NEVER: Msg = msg("review-dialogs-squash-never");

/// A merge method.
pub(crate) fn method(method: MergeMethod) -> &'static str {
    match method {
        MergeMethod::Squash => tr("review-dialogs-method-squash"),
        MergeMethod::Merge => tr("review-dialogs-method-merge"),
        MergeMethod::Rebase => tr("review-dialogs-method-rebase"),
    }
}

/// The summary's labels.
pub(crate) const CHECKS: Msg = msg("review-dialogs-checks");
/// Unresolved comments.
pub(crate) const COMMENTS: Msg = msg("review-dialogs-comments");
/// Open todos.
pub(crate) const TODOS: Msg = msg("review-dialogs-todos");
/// What follows.
pub(crate) const AFTER: Msg = msg("review-dialogs-after");
/// The branches.
pub(crate) const BRANCH: Msg = msg("review-dialogs-branch");
/// Deleting a comment.
pub(crate) const DELETE_COMMENT_TITLE: Msg = msg("review-dialogs-delete-comment-title");
/// What goes with it.
pub(crate) const DELETE_COMMENT_BODY: Msg = msg("review-dialogs-delete-comment-body");
/// How.
pub(crate) const METHOD: Msg = msg("review-dialogs-method");

/// How many unresolved comments.
pub(crate) fn comments(count: u32) -> String {
    match count {
        0 => tr("review-dialogs-comments-none").to_owned(),
        count => tr_with("review-dialogs-comments-count", &[("count", count.into())]),
    }
}

/// How many open todos.
pub(crate) fn todos(count: u32) -> String {
    match count {
        0 => tr("review-dialogs-todos-none").to_owned(),
        count => tr_with("review-dialogs-todos-count", &[("count", count.into())]),
    }
}

/// What stands in the way, in the words of `forge`.
pub(crate) fn blocker(blocker: &Blocker, forge: Option<Forge>) -> String {
    match blocker {
        Blocker::Draft => tr("review-dialogs-blocker-draft").to_owned(),
        Blocker::ChecksFailing { names } => tr_with(
            "review-dialogs-blocker-checks-failing",
            &[("names", names.join(", ").into())],
        ),
        Blocker::ChecksPending { count } => tr_with(
            "review-dialogs-blocker-checks-pending",
            &[("count", (*count).into())],
        ),
        Blocker::Conflicts => tr_with("review-dialogs-blocker-conflicts", &[forge_arg(forge)]),
        Blocker::NotOpen => tr("review-dialogs-blocker-not-open").to_owned(),
    }
}

/// The card's step.
pub(crate) const CARD_DONE: Msg = msg("review-dialogs-card-done");

/// The issue's step.
pub(crate) fn closes(url: &str) -> String {
    tr_with("review-dialogs-closes", &[("url", url.into())])
}

/// The base's step.
pub(crate) fn base_sync(plan: BaseSyncPlan, base: &str) -> String {
    match plan {
        BaseSyncPlan::FastForward => {
            tr_with("review-dialogs-base-fast-forward", &[("base", base.into())])
        }
        BaseSyncPlan::UpToDate => {
            tr_with("review-dialogs-base-up-to-date", &[("base", base.into())])
        }
        BaseSyncPlan::Diverged => tr_with("review-dialogs-base-diverged", &[("base", base.into())]),
        BaseSyncPlan::CheckedOutElsewhere => tr_with(
            "review-dialogs-base-checked-out-elsewhere",
            &[("base", base.into())],
        ),
        BaseSyncPlan::Disabled => tr_with("review-dialogs-base-disabled", &[("base", base.into())]),
        BaseSyncPlan::NoUpstream => {
            tr_with("review-dialogs-base-no-upstream", &[("base", base.into())])
        }
        BaseSyncPlan::Unknown => tr_with("review-dialogs-base-unknown", &[("base", base.into())]),
    }
}

/// The Workspace's step.
pub(crate) fn archive(archive: bool) -> &'static str {
    if archive {
        tr("review-dialogs-archive-yes")
    } else {
        tr("review-dialogs-archive-no")
    }
}

/// The override, with its warning: GitHub's.
pub(crate) const OVERRIDE: Msg = msg("review-dialogs-override");
pub(crate) const MERGE: Msg = msg("review-dialogs-merge");
/// While it merges.
pub(crate) const MERGING: Msg = msg("review-dialogs-merging");

/// The discard confirm while the discard runs.
pub(crate) const DISCARDING: Msg = msg("review-dialogs-discarding");
/// The summary is on its way, asked of `forge`.
pub(crate) fn preparing(forge: Option<Forge>) -> String {
    tr_with("review-dialogs-preparing", &[forge_arg(forge)])
}

/// What a merge did, in its toast, in the words of `forge`.
pub(crate) fn merged_on(outcome: &MergeOutcome, forge: Option<Forge>) -> String {
    match outcome {
        MergeOutcome::Queued { number } => tr_with(
            "review-dialogs-merged-queued",
            &[forge_arg(forge), ("number", (*number).into())],
        ),
        MergeOutcome::Merged {
            number,
            issue,
            unconnected,
            further,
            base,
            archived,
        } => {
            let mut said = vec![tr_with(
                "review-dialogs-merged",
                &[forge_arg(forge), ("number", (*number).into())],
            )];
            said.extend(issue_said(*issue, *unconnected).map(str::to_owned));
            said.extend(closing::done(further));
            said.extend(base_said(base));
            if *archived {
                said.push(tr("review-dialogs-archive-yes").to_owned());
            }
            let parts: Vec<&str> = said.iter().map(String::as_str).collect();
            ensemblr_lang::join_sentences(&parts)
        }
    }
}

/// What became of the linked `issue`, when there was one: with `unconnected`,
/// that it stayed open for want of that tracker's account. Returns the
/// sentence.
fn issue_said(
    issue: IssueCloseOut,
    unconnected: Option<UnconnectedTracker>,
) -> Option<&'static str> {
    match unconnected {
        Some(UnconnectedTracker::Linear) => {
            return Some(tr("review-dialogs-issue-unconnected-linear"));
        }
        Some(UnconnectedTracker::Kaneo) => {
            return Some(tr("review-dialogs-issue-unconnected-kaneo"));
        }
        None => {}
    }
    match issue {
        IssueCloseOut::NoLinkedIssue => None,
        IssueCloseOut::Closed => Some(tr("review-dialogs-issue-closed")),
        IssueCloseOut::AlreadyDone => Some(tr("review-dialogs-issue-already-done")),
        IssueCloseOut::Deferred => Some(tr("review-dialogs-issue-deferred")),
        IssueCloseOut::Failed => Some(tr("review-dialogs-issue-failed")),
    }
}

/// What became of the local base.
fn base_said(base: &LocalBaseSync) -> Option<String> {
    let said = match base {
        LocalBaseSync::FastForwarded => tr("review-dialogs-local-base-fast-forwarded"),
        LocalBaseSync::UpToDate | LocalBaseSync::Disabled => return None,
        LocalBaseSync::Diverged => tr("review-dialogs-local-base-diverged"),
        LocalBaseSync::Blocked { .. } => tr("review-dialogs-local-base-blocked"),
        LocalBaseSync::CheckedOutElsewhere => tr("review-dialogs-local-base-elsewhere"),
        LocalBaseSync::Unavailable => tr("review-dialogs-local-base-unavailable"),
        LocalBaseSync::NoUpstream => tr("review-dialogs-local-base-no-upstream"),
    };
    Some(said.to_owned())
}

/// The discard dialog's button while it asks what would go.
pub(crate) const DISCARD: Msg = msg("review-dialogs-discard");

/// The discard dialog's title once it couldn't ask: the daemon is gone.
pub(crate) const DISCARD_FAILED: Msg = msg("review-dialogs-discard-failed");

/// The merge dialog's title once its summary couldn't be made.
pub(crate) const MERGE_FAILED: Msg = msg("review-dialogs-merge-failed");
/// The same, leading the reason under Merge… in Checks.
pub(crate) const MERGE_FAILED_LINE: Msg = msg("review-dialogs-merge-failed-line");

/// The discard dialog's title, for one file or every uncommitted change.
pub(crate) fn discard_title(file: Option<&str>) -> String {
    file.map_or_else(
        || tr("review-dialogs-discard-title-all").to_owned(),
        |file| {
            tr_with(
                "review-dialogs-discard-title-file",
                &[("file", file.into())],
            )
        },
    )
}

/// What a discard would do.
pub(crate) fn discard_body(tracked: u32, untracked: u32) -> String {
    match (tracked, untracked) {
        (0, 0) => tr("review-dialogs-discard-body-nothing").to_owned(),
        (tracked, 0) => tr_with(
            "review-dialogs-discard-body-tracked",
            &[("count", tracked.into())],
        ),
        (0, untracked) => tr_with(
            "review-dialogs-discard-body-untracked",
            &[("count", untracked.into())],
        ),
        (tracked, untracked) => tr_with(
            "review-dialogs-discard-body-both",
            &[("tracked", tracked.into()), ("untracked", untracked.into())],
        ),
    }
}

/// The agents that work in the Workspace meanwhile.
pub(crate) fn running(sessions: u32) -> Option<String> {
    match sessions {
        0 => None,
        sessions => Some(tr_with(
            "review-dialogs-running",
            &[("count", sessions.into())],
        )),
    }
}

/// The files changed between the preview and the confirm.
pub(crate) const STALE: Msg = msg("review-dialogs-stale");
/// The confirm button.
pub(crate) fn discard(tracked: u32, untracked: u32) -> String {
    tr_with(
        "review-dialogs-discard-button",
        &[("count", (tracked + untracked).into())],
    )
}

#[cfg(test)]
mod tests {
    use ensemblr_core::review::merge::{
        IssueCloseOut, LocalBaseSync, MergeOutcome, UnconnectedTracker,
    };

    use ensemblr_core::review::closing::{ClosingFate, ClosingIssue, ClosingIssues, ClosingReason};

    use super::{discard_body, merged_on};

    #[test]
    fn a_merge_says_each_step_that_did_something() {
        let outcome = MergeOutcome::Merged {
            number: 482,
            issue: IssueCloseOut::Closed,
            unconnected: None,
            further: ClosingIssues::default(),
            base: LocalBaseSync::FastForwarded,
            archived: false,
        };
        assert_eq!(
            merged_on(&outcome, None),
            "Merged #482. Its issue is closed. The local base is fast-forwarded."
        );
    }

    #[test]
    fn a_merge_says_what_became_of_each_further_issue() {
        let issue = |name: &str, fate| ClosingIssue {
            name: name.to_owned(),
            url: None,
            fate,
            reason: None,
        };
        let refused = |name: &str| ClosingIssue {
            reason: Some(ClosingReason::Refused),
            ..issue(name, ClosingFate::Failed)
        };
        let further = ClosingIssues {
            issues: vec![
                issue("PS-2", ClosingFate::Completes),
                issue("PS-3", ClosingFate::Failed),
                issue("PS-4", ClosingFate::Completes),
                issue("PS-5", ClosingFate::AlreadyDone),
                issue("PS-6", ClosingFate::OutOfScope),
                issue("PS-7", ClosingFate::OverLimit),
                issue("PS-8", ClosingFate::Ambiguous),
                issue("PS-9", ClosingFate::NotFound),
                refused("PS-10"),
                refused("PS-11"),
            ],
            unnamed: 2,
        };
        let said = merged_on(
            &MergeOutcome::Merged {
                number: 7,
                issue: IssueCloseOut::Closed,
                unconnected: None,
                further,
                base: LocalBaseSync::UpToDate,
                archived: false,
            },
            None,
        );

        for sentence in [
            "Also closed: PS-2, PS-4.",
            "Already done: PS-5.",
            "Not in this repository's Issue links, so left open: PS-6.",
            "Over the limit of 25 issues, so left open: PS-7.",
            "In more than one connected account, so left open: PS-8.",
            "Not found in a connected account: PS-9.",
            "Couldn't be closed: PS-3. Ensemblr's log says why.",
            "Couldn't be closed: PS-10, PS-11. The tracker refused access.",
            "2 more issues stay open.",
        ] {
            assert!(said.contains(sentence), "{sentence}: {said}");
        }
    }

    #[test]
    fn the_discard_counts_tracked_and_untracked_apart() {
        assert_eq!(
            discard_body(2, 1),
            "Reverts 2 files to the last commit and deletes 1 file, which git doesn't track. \
             This can't be undone."
        );
    }

    #[test]
    fn a_merge_says_why_its_issue_stayed_open_and_promises_nothing() {
        let said = |issue, unconnected| {
            merged_on(
                &MergeOutcome::Merged {
                    number: 7,
                    issue,
                    unconnected,
                    further: ClosingIssues::default(),
                    base: LocalBaseSync::UpToDate,
                    archived: false,
                },
                None,
            )
        };
        let failed = IssueCloseOut::Failed;

        assert!(said(failed, Some(UnconnectedTracker::Linear)).contains("no Linear account"));
        assert!(said(failed, Some(UnconnectedTracker::Kaneo)).contains("Kaneo account"));
        assert!(said(failed, None).contains("log says why"));
        assert!(said(IssueCloseOut::Deferred, None).ends_with("Its issue was left open."));
    }
}
