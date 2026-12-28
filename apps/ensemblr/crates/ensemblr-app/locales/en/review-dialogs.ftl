## The merge and discard dialogs, and what a merge did.

# The summary's labels.
review-dialogs-checks = Checks

# Unresolved comments.
review-dialogs-comments = Comments

# Open todos.
review-dialogs-todos = Todos

# What follows.
review-dialogs-after = After merging

# The branches.
review-dialogs-branch = Branch

# Deleting a comment.
review-dialogs-delete-comment-title = Delete this comment?

# What goes with it.
review-dialogs-delete-comment-body = Its replies go with it. This can't be undone.

# How.
review-dialogs-method = Method

# The merge dialog's Method row on GitLab: the project's merge method, which no per-merge choice changes. $method is merge-commit, semi-linear (a merge commit, only after a rebase) or fast-forward.
review-dialogs-gitlab-method = { $method ->
    [merge-commit] Merge commit
    [semi-linear] Merge commit, rebased first
   *[fast-forward] Fast-forward
}

# The merge dialog's squash toggle (GitLab): squash the commits into one.
review-dialogs-squash = Squash commits

# Beside the squash toggle when the project's settings make it always squash.
review-dialogs-squash-always = This repository always squashes.

# Beside the squash toggle when the project's settings never allow a squash.
review-dialogs-squash-never = This repository doesn't squash.

# The card's step.
review-dialogs-card-done = The card moves to Done.

# The override, with its warning. GitHub only: GitLab has no override.
review-dialogs-override = Merge anyway; GitHub may still refuse

# Merge.
review-dialogs-merge = Merge

# While it merges.
review-dialogs-merging = Merging…

# The discard confirm while the discard runs.
review-dialogs-discarding = Discarding…

# The summary is on its way. $forge is github, gitlab or other.
review-dialogs-preparing = Asking { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] the forge
} what a merge would do…

# The discard dialog's title once it couldn't ask: the daemon is gone.
review-dialogs-discard-failed = Couldn't discard changes

# The discard dialog's button while it asks for the counts; keep it short.
review-dialogs-discard = Discard

# The merge dialog's title once its summary couldn't be made.
review-dialogs-merge-failed = Couldn't prepare the merge

# The same, leading the reason under Merge… in Checks.
review-dialogs-merge-failed-line = Couldn't prepare the merge.

# The files changed between the preview and the confirm.
review-dialogs-stale = The files changed since this opened. Here is what a discard does now.

# The merge dialog's title. $number is the pull request's number, $forge is github, gitlab or other.
review-dialogs-merge-title = { $forge ->
    [gitlab] Merge MR !{ $number }
   *[other] Merge pull request #{ $number }
}

# A merge method in the dialog: squash the commits into one.
review-dialogs-method-squash = Squash

# A merge method in the dialog: a merge commit.
review-dialogs-method-merge = Merge commit

# A merge method in the dialog: rebase.
review-dialogs-method-rebase = Rebase

# The merge summary's Comments row when no comment is unresolved.
review-dialogs-comments-none = None unresolved

# The merge summary's Comments row. $count is the number of unresolved comments.
review-dialogs-comments-count = { $count } unresolved

# The merge summary's Todos row when every todo is done.
review-dialogs-todos-none = All done

# The merge summary's Todos row. $count is the number of open todos.
review-dialogs-todos-count = { $count } open

# Why a pull request can't merge: it is a draft.
review-dialogs-blocker-draft = It's a draft. Mark it ready first.

# Why a pull request can't merge: checks fail. $names is a comma-separated list of check names.
review-dialogs-blocker-checks-failing = Failing: { $names }.

# Why a pull request can't merge: checks are still running. $count is how many.
review-dialogs-blocker-checks-pending = { $count ->
    [one] { $count } check is still running.
   *[other] { $count } checks are still running.
}

# Why a pull request can't merge: it conflicts with its base. $forge is github, gitlab or other.
review-dialogs-blocker-conflicts = It conflicts with its { $forge ->
    [gitlab] target; GitLab won't merge it.
    [github] base; GitHub won't merge it.
   *[other] base; the forge won't merge it.
}

# Why a pull request can't merge: it isn't open.
review-dialogs-blocker-not-open = It isn't open.

# A line in the merge summary: the issue the pull request closes. $url is the issue's address.
review-dialogs-closes = Closes { $url }.

# A line in the merge summary: further issues the merge also closes. $names is a comma-separated list of issue keys.
review-dialogs-closing-closes = Also closes { $names }.

# A sentence in the post-merge toast: the further issues that were closed. $names is a comma-separated list of issue keys.
review-dialogs-closing-closed = Also closed: { $names }.

# The merge summary and toast: further issues that were completed or canceled already. $names is a comma-separated list.
review-dialogs-closing-already-done = Already done: { $names }.

# The merge summary and toast: further issues left open because the repository's Issue links don't take them. $names is a comma-separated list.
review-dialogs-closing-out-of-scope = Not in this repository's Issue links, so left open: { $names }.

# The merge summary and toast: further issues past the limit. $limit is the limit, $names a comma-separated list.
review-dialogs-closing-over-limit = Over the limit of { $limit } issues, so left open: { $names }.

# The merge summary and toast: keys more than one connected account knows. $names is a comma-separated list.
review-dialogs-closing-ambiguous = In more than one connected account, so left open: { $names }.

# The merge summary and toast: keys or pages no connected account knows. $names is a comma-separated list.
review-dialogs-closing-not-found = Not found in a connected account: { $names }.

# The merge summary: further issues that couldn't be checked before the merge. $names is a comma-separated list, $reason says why.
review-dialogs-closing-unread = Couldn't be checked, so left open: { $names }. { $reason ->
    [not-connected] No single connected account matches them.
    [sign-in] The tracker account has to sign in again.
    [refused] The tracker refused access.
    [rate-limited] The tracker is limiting requests.
    [unreachable] The tracker couldn't be reached.
    [rejected] The tracker didn't accept the change.
    [no-done-state] There is no done state to move them to.
    [timed-out] Time ran out.
   *[other] Ensemblr's log says why.
}

# A sentence in the post-merge toast: further issues that couldn't be closed. $names is a comma-separated list, $reason says why.
review-dialogs-closing-failed = Couldn't be closed: { $names }. { $reason ->
    [not-connected] No single connected account matches them.
    [sign-in] The tracker account has to sign in again.
    [refused] The tracker refused access.
    [rate-limited] The tracker is limiting requests.
    [unreachable] The tracker couldn't be reached.
    [rejected] The tracker didn't accept the change.
    [no-done-state] There is no done state to move them to.
    [timed-out] Time ran out.
   *[other] Ensemblr's log says why.
}

# The merge summary and toast: how many further issues past the named ones stay open. $count is the number.
review-dialogs-closing-unnamed = { $count ->
    [one] { $count } more issue stays open.
   *[other] { $count } more issues stay open.
}

# The merge summary on the local base branch: it will be fast-forwarded. $base is the branch name.
review-dialogs-base-fast-forward = Local { $base } will be fast-forwarded.

# The merge summary on the local base branch: already up to date. $base is the branch name.
review-dialogs-base-up-to-date = Local { $base } is up to date already.

# The merge summary on the local base branch: it has its own commits. $base is the branch name.
review-dialogs-base-diverged = Local { $base } has commits of its own; it's left alone.

# The merge summary on the local base branch: checked out in another worktree. $base is the branch name.
review-dialogs-base-checked-out-elsewhere = Local { $base } is checked out in another worktree; it's left alone.

# The merge summary on the local base branch: the setting is off. $base is the branch name.
review-dialogs-base-disabled = Local { $base } is left as it is (Settings).

# The merge summary on the local base branch: it has no upstream. $base is the branch name.
review-dialogs-base-no-upstream = Local { $base } has no upstream to follow.

# The merge summary on the local base branch: not known until the merge. $base is the branch name.
review-dialogs-base-unknown = Whether local { $base } can follow shows after the merge.

# The merge dialog's line, and a toast sentence: the Workspace is archived.
review-dialogs-archive-yes = The Workspace is archived.

# The merge dialog's line: the Workspace stays open.
review-dialogs-archive-no = The Workspace stays open.

# A toast: the pull request joined the merge queue. $number is its number, $forge is github, gitlab or other: GitLab calls it a merge train.
review-dialogs-merged-queued = { $forge ->
    [gitlab] Merge request !{ $number } joined the merge train. The rest follows once it merges.
   *[other] Pull request #{ $number } joined the merge queue. The rest follows once it merges.
}

# The first sentence of the toast after a merge. $number is the pull request's number, $forge is github, gitlab or other. Later sentences are appended after a space.
review-dialogs-merged = { $forge ->
    [gitlab] Merged !{ $number }.
   *[other] Merged #{ $number }.
}

# A sentence in the post-merge toast: the linked issue was closed.
review-dialogs-issue-closed = Its issue is closed.

# A sentence in the post-merge toast: the linked issue was already done.
review-dialogs-issue-already-done = Its issue was done already.

# A sentence in the post-merge toast: the issue stayed open, with no reason on record (an old merge).
review-dialogs-issue-deferred = Its issue was left open.

# A sentence in the post-merge toast: the Linear issue stayed open because its account isn't connected.
review-dialogs-issue-unconnected-linear = Its Linear issue stayed open: no Linear account is connected for it.

# A sentence in the post-merge toast: the Kaneo issue stayed open because no account, or more than one, matches it.
review-dialogs-issue-unconnected-kaneo = Its Kaneo issue stayed open: no single connected Kaneo account matches it.

# A sentence in the post-merge toast: the issue couldn't be closed.
review-dialogs-issue-failed = Its issue couldn't be closed; Ensemblr's log says why.

# A sentence in the post-merge toast: the local base was fast-forwarded.
review-dialogs-local-base-fast-forwarded = The local base is fast-forwarded.

# A sentence in the post-merge toast: the local base has its own commits.
review-dialogs-local-base-diverged = The local base has commits of its own, so it was left alone.

# A sentence in the post-merge toast: the base's checkout has changes.
review-dialogs-local-base-blocked = The local base couldn't fast-forward: its checkout has changes.

# A sentence in the post-merge toast: the base is checked out elsewhere.
review-dialogs-local-base-elsewhere = The local base is checked out elsewhere, so it was left alone.

# A sentence in the post-merge toast: the base couldn't be updated.
review-dialogs-local-base-unavailable = The local base couldn't be updated; Ensemblr's log says why.

# A sentence in the post-merge toast: the base has no upstream.
review-dialogs-local-base-no-upstream = The local base has no upstream to follow.

# The discard dialog's title for every uncommitted change.
review-dialogs-discard-title-all = Discard all uncommitted changes?

# The discard dialog's title for one file. $file is its path.
review-dialogs-discard-title-file = Discard changes to { $file }?

# The discard dialog's body when there is nothing to discard.
review-dialogs-discard-body-nothing = There's nothing to discard.

# The discard dialog's body: tracked files go back to the last commit. $count is how many.
review-dialogs-discard-body-tracked = Reverts { $count ->
    [one] { $count } file
   *[other] { $count } files
} to the last commit. This can't be undone.

# The discard dialog's body: untracked files are deleted. $count is how many.
review-dialogs-discard-body-untracked = Deletes { $count ->
    [one] { $count } file
   *[other] { $count } files
}, which git doesn't track. This can't be undone.

# The discard dialog's body: tracked files revert, untracked ones are deleted. $tracked and $untracked are the counts.
review-dialogs-discard-body-both = Reverts { $tracked ->
    [one] { $tracked } file
   *[other] { $tracked } files
} to the last commit and deletes { $untracked ->
    [one] { $untracked } file
   *[other] { $untracked } files
}, which git doesn't track. This can't be undone.

# The agents that work in the Workspace while a discard is asked. $count is how many.
review-dialogs-running = { $count ->
    [one] An agent is working in this Workspace and may write again.
   *[other] { $count } agents are working in this Workspace and may write again.
}

# The discard dialog's confirm button. $count is the number of files.
review-dialogs-discard-button = Discard { $count ->
    [one] { $count } file
   *[other] { $count } files
}
