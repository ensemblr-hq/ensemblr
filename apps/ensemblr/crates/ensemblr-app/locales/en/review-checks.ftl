## The Checks tab's words: the pull request and its pill, the sections.

# The Project's remote is on neither GitHub nor GitLab: the Checks tab's first line.
review-checks-no-forge = No GitHub or GitLab remote: nothing to follow

# The tab is on its way. $forge is github, gitlab or other (the forge isn't known yet): the forge being asked.
review-checks-loading = Asking { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] the forge
}…

# The title field.
review-checks-title-placeholder = Title

# The description field.
review-checks-body-placeholder = Description

# The buttons. $forge is github, gitlab or other: GitLab says merge request (MR).
review-checks-create-pr = { $forge ->
    [gitlab] Create MR
   *[other] Create PR
}

# The open pull request, with the editor's words. $forge is github, gitlab or other.
review-checks-update-pr = { $forge ->
    [gitlab] Update merge request
   *[other] Update pull request
}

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

# When the forge last answered; $ago is a time such as "2 min ago".
review-checks-updated = Updated { $ago }

# The same place while the forge is being asked.
review-checks-updating = Updating…

# The same place on neither GitHub nor GitLab, or when neither ever answered.
review-checks-nothing = No checks here

review-checks-edit-pr = Edit title and description

# The pull request on its forge, as a tooltip and as a menu row. $forge is github, gitlab or other.
review-checks-open-on-forge = Open on { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] the forge
}

# The pull request's tooltip: its state, then the way to its forge. $state is the state in words, $forge is github, gitlab or other.
review-checks-state-open-on-forge = { $state } · Open on { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] the forge
}

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = More

# The band's button and its menu's row for Update pull request. $forge is github, gitlab or other.
review-checks-short-update-pr = { $forge ->
    [gitlab] Update MR
   *[other] Update PR
}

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

# What an empty Checks section says: checks. $forge is github, gitlab or other.
review-checks-empty-checks = { $forge ->
    [github] GitHub reports no checks on this pull request.
    [gitlab] GitLab reports no pipeline jobs on this merge request.
   *[other] The forge reports no checks on this pull request.
}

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

# A check's state in words: it failed but is allowed to fail (a GitLab job with allow_failure).
review-checks-state-warning = Failed, allowed to fail

# A check's state in words: it waits for someone to start it (a GitLab manual job).
review-checks-state-manual = Waiting to be started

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

# The Checks tally, one part: how many checks failed but are allowed to (GitLab).
review-checks-tally-warning = { $count } allowed to fail

# The Checks tally, one part: how many checks wait for someone to start them (GitLab manual jobs).
review-checks-tally-manual = { $count } manual

# A check row's accessible name. $name is the check, $state its state in words.
review-checks-check-label = { $name }: { $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names, $forge is github, gitlab or other: GitLab numbers merge requests with !.
review-checks-branches = { $forge ->
    [gitlab] !{ $number } · { $head } → { $base }
   *[other] #{ $number } · { $head } → { $base }
}

# The Checks tab when the forge couldn't be asked: its CLI isn't installed. $since says since when, such as '4 min ago'. $forge is github (gh) or gitlab (glab).
review-checks-refresh-failed-unavailable = { $forge ->
    [gitlab] Can't ask GitLab: GitLab's CLI, glab, isn't installed or won't start. First failed { $since }; what shows may be out of date.
   *[other] Can't ask GitHub: GitHub's CLI, gh, isn't installed or won't start. First failed { $since }; what shows may be out of date.
}

# The Checks tab when the forge couldn't be asked: its CLI isn't signed in. $since says since when. $forge is github (gh) or gitlab (glab).
review-checks-refresh-failed-not-authenticated = { $forge ->
    [gitlab] Can't ask GitLab: glab isn't signed in; run the command below. First failed { $since }; what shows may be out of date.
   *[other] Can't ask GitHub: gh isn't signed in; run the command below. First failed { $since }; what shows may be out of date.
}

# The Checks tab when the forge couldn't be asked: rate limited. $since says since when. $forge is github or gitlab.
review-checks-refresh-failed-rate-limited = { $forge ->
    [gitlab] Can't ask GitLab: GitLab is limiting requests. First failed { $since }; what shows may be out of date.
   *[other] Can't ask GitHub: GitHub is limiting requests. First failed { $since }; what shows may be out of date.
}

# The Checks tab when the forge couldn't be asked: its CLI failed. $since says since when. $forge is github (gh) or gitlab (glab).
review-checks-refresh-failed-failed = { $forge ->
    [gitlab] Can't ask GitLab: glab failed, and Ensemblr's log says why. First failed { $since }; what shows may be out of date.
   *[other] Can't ask GitHub: gh failed, and Ensemblr's log says why. First failed { $since }; what shows may be out of date.
}

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = Open Vercel preview

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = Open Netlify preview

# A row of the band's overflow menu: create a pull request. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-pr = { $forge ->
    [gitlab] Create MR
   *[other] Create PR
}

# A row of the band's overflow menu: create a draft pull request. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-draft-pr = { $forge ->
    [gitlab] Create Draft MR…
   *[other] Create Draft PR…
}

# A row of the band's overflow menu: create the pull request on its forge's site. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-pr-on-forge = { $forge ->
    [github] Create PR on GitHub
    [gitlab] Create MR on GitLab
   *[other] Create PR on Forge
}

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

# A line under the Checks heading: the forge still shows the head from before a push, so these checks are the previous run's.
review-checks-previous-run = From the previous run. The new run isn't reported yet.

# The merge request's approvals: it has all it needs (GitLab).
review-checks-approvals-approved = Approved

# The merge request's approvals: how many are missing (GitLab). $count is zero when GitLab says it isn't approved without counting.
review-checks-approvals-missing = { $count ->
    [0] Not approved yet
    [one] 1 approval missing
   *[other] { $count } approvals missing
}

# The merge request's approvals: GitLab didn't say how many are missing, so it is not known.
review-checks-approvals-unknown = Approvals: unknown

# What GitLab says of a merge request's merge: the source branch has to be rebased.
review-checks-detail-needs-rebase = GitLab: the branch needs a rebase

# What GitLab says of a merge request's merge: it is a draft.
review-checks-detail-draft = GitLab: it is a draft

# What GitLab says of a merge request's merge: its pipeline runs.
review-checks-detail-checks-running = GitLab: the pipeline is running

# What GitLab says of a merge request's merge: the pipeline has to pass first.
review-checks-detail-checks-must-pass = GitLab: the pipeline has to pass first

# What GitLab says of a merge request's merge: it needs approvals.
review-checks-detail-not-approved = GitLab: it needs approvals

# What GitLab says of a merge request's merge: a reviewer asked for changes.
review-checks-detail-changes-requested = GitLab: a reviewer asked for changes

# What GitLab says of a merge request's merge: discussions are unresolved.
review-checks-detail-discussions-unresolved = GitLab: discussions are unresolved

# What GitLab says of a merge request's merge: a merge policy or an external check blocks it.
review-checks-detail-policy = GitLab: a merge policy or an external check blocks it

# What GitLab says of a merge request's merge: it conflicts with its target.
review-checks-detail-conflict = GitLab: it conflicts with its target branch

# What GitLab says of a merge request's merge: it is still working it out.
review-checks-detail-checking = GitLab: still working out whether it can merge

# What GitLab says of a merge request's merge: it can merge.
review-checks-detail-mergeable = GitLab: it can merge

# What GitLab says of a merge request's merge, in a status this version doesn't know. $status is GitLab's own spelling.
review-checks-detail-other = GitLab says: { $status }
