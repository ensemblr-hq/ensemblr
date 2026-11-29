## The Checks tab's words: the pull request and its pill, the sections.

# The repository isn't on GitHub: the Checks tab's first line.
review-checks-not-github = Not on GitHub: no PR to follow

# The tab is on its way.
review-checks-loading = Asking GitHub…

# The title field.
review-checks-title-placeholder = Title

# The description field.
review-checks-body-placeholder = Description

# The buttons.
review-checks-create-pr = Create PR

# The open pull request, with the editor's words.
review-checks-update-pr = Update pull request

# Out of draft.
review-checks-mark-ready = Mark ready

# The merge dialog.
review-checks-merge = Merge

# The failing checks, to the agent: the band says they fail beside it.
review-checks-fix = Fix

# The conflicts, to the agent.
review-checks-resolve = Resolve conflicts

# Ask GitHub now.
review-checks-refresh = Refresh

review-checks-edit-pr = Edit title and description

# The pull request on GitHub, as a tooltip and as a menu row.
review-checks-open-on-github = Open on GitHub
# The pull request's tooltip: its state, then the way to GitHub. $state is the state in words.
review-checks-state-open-on-github = { $state } · Open on GitHub

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = More

# The band's button and its menu's row for Update pull request.
review-checks-short-update-pr = Update PR

# The spinner in the action's place while the Workspace's agents work.
review-checks-agents-working = Agents working: merging waits for them

# A merged PR's first action (ADR 0156).
review-checks-continue = Continue

# Continue, in its tooltip.
review-checks-continue-tip = Keep working here, on a new branch from the updated base

# The comments, to the chat.
review-checks-add-all = Add all to chat

# Push.
review-checks-push = Push

# Commit and push.
review-checks-commit-push = Commit and push

# The deployment preview.
review-checks-preview = Preview

# The preview's link.
review-checks-open-preview = Open preview

# The new todo's field.
review-checks-todo-placeholder = Add a todo

# A todo's toggle, while it isn't done.
review-checks-todo-done = Mark done

# A todo's toggle, once it is done.
review-checks-todo-undone = Mark not done

# A todo's remove button.
review-checks-remove-todo = Remove

# An outdated comment's pill.
review-checks-outdated = Outdated

# A resolved thread's pill.
review-checks-resolved = Resolved

# A pull request's pill: draft.
review-checks-pill-draft = Draft

# A pull request's pill: open.
review-checks-pill-open = Open

# A pull request's pill: checking.
review-checks-pill-checking = Checks running

# A pull request's pill: failing.
review-checks-pill-failing = Checks failing

# A pull request's pill: conflicting.
review-checks-pill-conflicting = Conflicts

# A pull request's pill: ready.
review-checks-pill-ready = Ready to merge

# A pull request's pill: merged.
review-checks-pill-merged = Merged

# A pull request's pill: closed.
review-checks-pill-closed = Closed

# The band's words over what is left: uncommitted.
review-checks-band-uncommitted = Uncommitted changes

# The band's words over what is left: unpushed.
review-checks-band-unpushed = Changes not pushed

# The band's words over what is left: conflicts.
review-checks-band-conflicts = Conflicts

# A Checks section's heading: checks.
review-checks-section-checks = Checks

# A Checks section's heading: comments.
review-checks-section-comments = Comments

# A Checks section's heading: todos.
review-checks-section-todos = Your todos

# A Checks section's heading: branch.
review-checks-section-branch = Git status

# A Checks section's heading: conflicts.
review-checks-section-conflicts = Conflicts

# What an empty Checks section says: checks.
review-checks-empty-checks = GitHub reports no checks on this pull request.

# What an empty Checks section says: comments.
review-checks-empty-comments = No comments yet. Click a line's number in a diff to leave one.

# What an empty Checks section says: todos.
review-checks-empty-todos = Nothing to do.

# What an empty Checks section says: conflicts.
review-checks-empty-conflicts = Nothing conflicts.

# A check's state in words: pass.
review-checks-state-pass = Passed

# A check's state in words: fail.
review-checks-state-fail = Failed

# A check's state in words: pending.
review-checks-state-pending = Running

# A check's state in words: skipped.
review-checks-state-skipped = Skipped

# A check's state in words: cancelled.
review-checks-state-cancelled = Cancelled

# The Checks tally, one part: how many checks fail. Parts are joined with ' · '.
review-checks-tally-failing = { $count } failing

# The Checks tally, one part: how many checks are running.
review-checks-tally-running = { $count } running

# The Checks tally, one part: how many checks passed.
review-checks-tally-passed = { $count } passed

# The Checks tally, one part: how many checks were skipped.
review-checks-tally-skipped = { $count } skipped

# A check row's accessible name. $name is the check, $state its state in words.
review-checks-check-label = { $name }: { $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names.
review-checks-branches = #{ $number } · { $head } → { $base }

# The Checks tab when GitHub couldn't be asked: gh isn't installed. $since says since when, such as '4 min ago'.
review-checks-refresh-failed-unavailable = Can't ask GitHub: GitHub's CLI, gh, isn't installed or won't start. First failed { $since }; what shows may be out of date.

# The Checks tab when GitHub couldn't be asked: gh isn't signed in. $since says since when.
review-checks-refresh-failed-not-authenticated = Can't ask GitHub: gh isn't signed in; run the command below. First failed { $since }; what shows may be out of date.

# The Checks tab when GitHub couldn't be asked: rate limited. $since says since when.
review-checks-refresh-failed-rate-limited = Can't ask GitHub: GitHub is limiting requests. First failed { $since }; what shows may be out of date.

# The Checks tab when GitHub couldn't be asked: gh failed. $since says since when.
review-checks-refresh-failed-failed = Can't ask GitHub: gh failed, and Ensemblr's log says why. First failed { $since }; what shows may be out of date.

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = Open Vercel preview

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = Open Netlify preview

# A row of the band's overflow menu: create a pull request. Keep it short.
review-checks-menu-create-pr = Create PR

# A row of the band's overflow menu: create a draft pull request. Keep it short.
review-checks-menu-create-draft-pr = Create Draft PR…

# A row of the band's overflow menu: create the pull request on GitHub's site. Keep it short.
review-checks-menu-create-pr-on-github = Create PR on GitHub

# The branch facts: nothing is uncommitted.
review-checks-uncommitted-none = Nothing uncommitted

# The branch facts: how many files are uncommitted.
review-checks-uncommitted = { $count ->
    [one] { $count } file uncommitted
   *[other] { $count } files uncommitted
}

# The merge summary when files conflict. $count is how many.
review-checks-merge-blocked-conflicts = Blocked by { $count ->
    [one] { $count } conflicting file
   *[other] { $count } conflicting files
}

# The merge summary when checks fail. $count is how many.
review-checks-merge-blocked-failing = Blocked by { $count ->
    [one] { $count } failing check
   *[other] { $count } failing checks
}

# The merge summary while checks run. $count is how many.
review-checks-merge-waiting = Waiting for { $count ->
    [one] { $count } running check
   *[other] { $count } running checks
}

# The merge summary when nothing blocks. $count is the commits ahead, $base the base branch.
review-checks-merge-merges = Merges { $count ->
    [one] { $count } commit
   *[other] { $count } commits
} into { $base }

# One item of the merge summary's second line: open todos. The items are joined with ' · ' and the first letter of the line is capitalised.
review-checks-merge-open-todos = { $count ->
    [one] { $count } open todo
   *[other] { $count } open todos
}

# One item of the merge summary's second line: unresolved comments.
review-checks-merge-unresolved-comments = { $count ->
    [one] { $count } unresolved comment
   *[other] { $count } unresolved comments
}

# The branch facts: the branch was never pushed.
review-checks-unpushed-never = Not pushed yet

# The branch facts: nothing to push. $upstream is the upstream branch.
review-checks-unpushed-up-to-date = Up to date with { $upstream }

# The branch facts: commits not pushed. $count is how many, $upstream the upstream branch.
review-checks-unpushed = { $count ->
    [one] { $count } commit not pushed to { $upstream }
   *[other] { $count } commits not pushed to { $upstream }
}

# The branch against its base. $ahead and $behind are commit counts, $base is the base branch.
review-checks-against = { $ahead } ahead, { $behind } behind { $base }

# A conflict's kind after its file: a merge or rebase is in progress.
review-checks-conflict-unmerged = Unmerged

# A conflict's kind after its file: it conflicts with the base branch.
review-checks-conflict-with-base = Conflicts with the base

# Who wrote a comment: the user.
review-checks-author-you = You

# Who wrote a comment: an agent whose Session has no name.
review-checks-author-agent = Agent

# The Comments heading's count of unresolved threads.
review-checks-unresolved = { $count } unresolved

# A fold's count row for checks that passed or were skipped.
review-checks-fold-passed = { $count } passed or skipped

# A fold's count row for resolved threads.
review-checks-fold-resolved = { $count ->
    [one] { $count } resolved thread
   *[other] { $count } resolved threads
}
