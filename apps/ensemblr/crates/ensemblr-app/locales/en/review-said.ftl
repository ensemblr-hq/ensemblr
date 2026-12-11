## What a review action says once it is done, in a quiet toast; a refusal.

# The Session was busy and the Workspace holds follow-ups back.
review-said-refused-while-busy = The agent is busy, and this Workspace holds follow-ups until its turn ends.

# Nothing was unresolved to attach.
review-said-nothing-to-attach = There's nothing unresolved to attach.

# Nothing conflicts, so there was nothing to resolve.
review-said-nothing-conflicts = Nothing conflicts.

# A toast: the branch was pushed and its upstream set.
review-said-pushed-with-upstream = Pushed the branch and set its upstream.

# A toast: the branch was pushed.
review-said-pushed = Pushed the branch.

# A toast: the agent was asked to commit and push.
review-said-asked-commit-and-push = Asked the agent to commit and push.

# A toast: the agent was asked to open a draft pull request. $forge is github, gitlab or other.
review-said-asked-create-draft-pr = { $forge ->
    [gitlab] Asked the agent to open a draft merge request.
   *[other] Asked the agent to open a draft pull request.
}

# A toast: the agent was asked to open the pull request. $forge is github, gitlab or other.
review-said-asked-create-pr = { $forge ->
    [gitlab] Asked the agent to open the merge request.
   *[other] Asked the agent to open the pull request.
}

# A toast: the agent was asked to update the pull request. $forge is github, gitlab or other.
review-said-asked-update-pr = { $forge ->
    [gitlab] Asked the agent to update the merge request.
   *[other] Asked the agent to update the pull request.
}

# A toast: the agent was asked to resolve the conflicts.
review-said-asked-resolve-conflicts = Asked the agent to resolve the conflicts.

# A toast: the agent was asked to fix the failing checks.
review-said-asked-fix-errors = Asked the agent to fix the failing checks.

# A toast: a review of the changes was started.
review-said-asked-review = Started a review of the changes.

# A toast: Add all to chat took ten threads. $of is how many were unresolved.
review-said-capped = Attached the first 10 of { $of } unresolved threads.

# A toast: a discard found nothing to discard.
review-said-discarded-nothing = There was nothing to discard.

# A toast: tracked files were reverted. $count is how many.
review-said-discarded-reverted = Reverted { $count ->
    [one] { $count } file
   *[other] { $count } files
}.

# A toast: untracked files were deleted. $count is how many.
review-said-discarded-deleted = Deleted { $count ->
    [one] { $count } file
   *[other] { $count } files
}.

# A toast: some files were reverted and others deleted. $tracked and $untracked are the counts.
review-said-discarded-both = Reverted { $tracked ->
    [one] { $tracked } file
   *[other] { $tracked } files
} and deleted { $untracked ->
    [one] { $untracked } file
   *[other] { $untracked } files
}.
