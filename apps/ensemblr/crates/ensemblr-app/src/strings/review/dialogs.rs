//! The merge and discard dialogs, and what a merge did.

use ensemblr_core::review::merge::{
    BaseSyncPlan, Blocker, IssueCloseOut, LocalBaseSync, MergeMethod, MergeOutcome,
};

/// The merge dialog's title.
pub(crate) fn merge_title(number: u64) -> String {
    format!("Merge pull request #{number}")
}

/// A merge method.
pub(crate) const fn method(method: MergeMethod) -> &'static str {
    match method {
        MergeMethod::Squash => "Squash",
        MergeMethod::Merge => "Merge commit",
        MergeMethod::Rebase => "Rebase",
    }
}

/// The summary's labels.
pub(crate) const CHECKS: &str = "Checks";
/// Unresolved comments.
pub(crate) const COMMENTS: &str = "Comments";
/// Open todos.
pub(crate) const TODOS: &str = "Todos";
/// What follows.
pub(crate) const AFTER: &str = "After merging";
/// The branches.
pub(crate) const BRANCH: &str = "Branch";
/// Deleting a comment.
pub(crate) const DELETE_COMMENT_TITLE: &str = "Delete this comment?";
/// What goes with it.
pub(crate) const DELETE_COMMENT_BODY: &str = "Its replies go with it. This can't be undone.";
/// How.
pub(crate) const METHOD: &str = "Method";

/// How many unresolved comments.
pub(crate) fn comments(count: u32) -> String {
    match count {
        0 => "None unresolved".to_owned(),
        1 => "1 unresolved".to_owned(),
        count => format!("{count} unresolved"),
    }
}

/// How many open todos.
pub(crate) fn todos(count: u32) -> String {
    match count {
        0 => "All done".to_owned(),
        1 => "1 open".to_owned(),
        count => format!("{count} open"),
    }
}

/// What stands in the way.
pub(crate) fn blocker(blocker: &Blocker) -> String {
    match blocker {
        Blocker::Draft => "It's a draft. Mark it ready first.".to_owned(),
        Blocker::ChecksFailing { names } => format!("Failing: {}.", names.join(", ")),
        Blocker::ChecksPending { count: 1 } => "1 check is still running.".to_owned(),
        Blocker::ChecksPending { count } => format!("{count} checks are still running."),
        Blocker::Conflicts => "It conflicts with its base; GitHub won't merge it.".to_owned(),
        Blocker::NotOpen => "It isn't open.".to_owned(),
    }
}

/// The card's step.
pub(crate) const CARD_DONE: &str = "The card moves to Done.";

/// The issue's step.
pub(crate) fn closes(url: &str) -> String {
    format!("Closes {url}.")
}

/// The base's step.
pub(crate) fn base_sync(plan: BaseSyncPlan, base: &str) -> String {
    match plan {
        BaseSyncPlan::FastForward => format!("Local {base} will be fast-forwarded."),
        BaseSyncPlan::UpToDate => format!("Local {base} is up to date already."),
        BaseSyncPlan::Diverged => format!("Local {base} has commits of its own; it's left alone."),
        BaseSyncPlan::CheckedOutElsewhere => {
            format!("Local {base} is checked out in another worktree; it's left alone.")
        }
        BaseSyncPlan::Disabled => format!("Local {base} is left as it is (Settings)."),
        BaseSyncPlan::NoUpstream => format!("Local {base} has no upstream to follow."),
        BaseSyncPlan::Unknown => format!("Whether local {base} can follow shows after the merge."),
    }
}

/// The Workspace's step.
pub(crate) const fn archive(archive: bool) -> &'static str {
    if archive {
        "The Workspace is archived."
    } else {
        "The Workspace stays open."
    }
}

/// The override, with its warning.
pub(crate) const OVERRIDE: &str = "Merge anyway; GitHub may still refuse";
/// The buttons.
pub(crate) const CANCEL: &str = "Cancel";
/// Merge.
pub(crate) const MERGE: &str = "Merge";
/// While it merges.
pub(crate) const MERGING: &str = "Merging…";

/// The discard confirm while the discard runs.
pub(crate) const DISCARDING: &str = "Discarding…";
/// The summary is on its way.
pub(crate) const PREPARING: &str = "Asking GitHub what a merge would do…";

/// What a merge did, in its toast.
pub(crate) fn merged(outcome: &MergeOutcome) -> String {
    match outcome {
        MergeOutcome::Queued { number } => {
            format!(
                "Pull request #{number} joined the merge queue. The rest follows once it merges."
            )
        }
        MergeOutcome::Merged {
            number,
            issue,
            base,
            archived,
        } => {
            let mut said = vec![format!("Merged #{number}.")];
            said.extend(issue_said(*issue).map(str::to_owned));
            said.extend(base_said(base));
            if *archived {
                said.push("The Workspace is archived.".to_owned());
            }
            said.join(" ")
        }
    }
}

/// What became of the linked issue, when there was one.
const fn issue_said(issue: IssueCloseOut) -> Option<&'static str> {
    match issue {
        IssueCloseOut::NoLinkedIssue => None,
        IssueCloseOut::Closed => Some("Its issue is closed."),
        IssueCloseOut::AlreadyDone => Some("Its issue was done already."),
        IssueCloseOut::Deferred => Some("Its Linear issue closes once Linear is connected."),
        IssueCloseOut::Failed => Some("Its issue couldn't be closed; Ensemblr's log says why."),
    }
}

/// What became of the local base.
fn base_said(base: &LocalBaseSync) -> Option<String> {
    let said = match base {
        LocalBaseSync::FastForwarded => "The local base is fast-forwarded.",
        LocalBaseSync::UpToDate | LocalBaseSync::Disabled => return None,
        LocalBaseSync::Diverged => "The local base has commits of its own, so it was left alone.",
        LocalBaseSync::Blocked { .. } => {
            "The local base couldn't fast-forward: its checkout has changes."
        }
        LocalBaseSync::CheckedOutElsewhere => {
            "The local base is checked out elsewhere, so it was left alone."
        }
        LocalBaseSync::Unavailable => {
            "The local base couldn't be updated; Ensemblr's log says why."
        }
        LocalBaseSync::NoUpstream => "The local base has no upstream to follow.",
    };
    Some(said.to_owned())
}

/// The discard dialog's title once it couldn't ask: the daemon is gone.
pub(crate) const DISCARD_FAILED: &str = "Couldn't discard changes";

/// The merge dialog's title once its summary couldn't be made.
pub(crate) const MERGE_FAILED: &str = "Couldn't prepare the merge";
/// The same, leading the reason under Merge… in Checks.
pub(crate) const MERGE_FAILED_LINE: &str = "Couldn't prepare the merge.";

/// The discard dialog's title, for one file or every uncommitted change.
pub(crate) fn discard_title(file: Option<&str>) -> String {
    file.map_or_else(
        || "Discard all uncommitted changes?".to_owned(),
        |file| format!("Discard changes to {file}?"),
    )
}

/// What a discard would do.
pub(crate) fn discard_body(tracked: u32, untracked: u32) -> String {
    let files = super::said::files;
    let what = match (tracked, untracked) {
        (0, 0) => return "There's nothing to discard.".to_owned(),
        (tracked, 0) => format!("Reverts {} to the last commit.", files(tracked)),
        (0, untracked) => format!("Deletes {}, which git doesn't track.", files(untracked)),
        (tracked, untracked) => format!(
            "Reverts {} to the last commit and deletes {}, which git doesn't track.",
            files(tracked),
            files(untracked)
        ),
    };
    format!("{what} This can't be undone.")
}

/// The agents that work in the Workspace meanwhile.
pub(crate) fn running(sessions: u32) -> Option<String> {
    match sessions {
        0 => None,
        1 => Some("An agent is working in this Workspace and may write again.".to_owned()),
        sessions => Some(format!(
            "{sessions} agents are working in this Workspace and may write again."
        )),
    }
}

/// The files changed between the preview and the confirm.
pub(crate) const STALE: &str =
    "The files changed since this opened. Here is what a discard does now.";
/// The confirm button.
pub(crate) fn discard(tracked: u32, untracked: u32) -> String {
    format!("Discard {}", super::said::files(tracked + untracked))
}

#[cfg(test)]
mod tests {
    use ensemblr_core::review::merge::{IssueCloseOut, LocalBaseSync, MergeOutcome};

    use super::{discard_body, merged};

    #[test]
    fn a_merge_says_each_step_that_did_something() {
        let outcome = MergeOutcome::Merged {
            number: 482,
            issue: IssueCloseOut::Closed,
            base: LocalBaseSync::FastForwarded,
            archived: false,
        };
        assert_eq!(
            merged(&outcome),
            "Merged #482. Its issue is closed. The local base is fast-forwarded."
        );
    }

    #[test]
    fn the_discard_counts_tracked_and_untracked_apart() {
        assert_eq!(
            discard_body(2, 1),
            "Reverts 2 files to the last commit and deletes 1 file, which git doesn't track. \
             This can't be undone."
        );
    }
}
