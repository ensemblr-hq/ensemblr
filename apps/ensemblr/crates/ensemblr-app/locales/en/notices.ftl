## Daemon notices: what went differently from what was asked, without failing. Each shows in a toast.

# A toast when the base branch wasn't refreshed first. $reason is one of the notices-refresh-skip messages.
notices-base-refresh-skipped = The base branch wasn't refreshed first: { $reason }.
# A toast when a new Workspace started from the local base branch.
notices-forked-from-local-base = Started from your local base branch, which is ahead of its upstream.
# A toast when no base branch is known.
notices-no-base-branch = No base branch is known, so changes can't be compared yet.
# A toast when archiving kept a branch the Workspace adopted.
notices-branch-kept-adopted = The branch stays: the Workspace adopted it.
# A toast when setup didn't run again.
notices-setup-skipped = Setup didn't run again: nothing it depends on changed.
# A toast when the archive script failed. $status is its exit status.
notices-archive-script-failed = The archive script failed with status { $status }.
# A toast when the archive script was cut short without a status.
notices-archive-script-unfinished = The archive script didn't finish.
# A toast when restoring couldn't put the archived changes back.
notices-archived-changes-not-applied = The branch moved since it was archived, so the archived changes weren't put back.
# A toast when a rename was refused and the Workspace kept its name.
notices-name-kept = The Workspace kept its name.
# A toast when Continue started a branch from this one. $reason is one of the notices-forked-because messages.
notices-forked-from-head = The new branch starts from this one and keeps the previous base: { $reason }.

# Why Continue kept the previous base; reads after a colon, lowercase.
notices-forked-because-base-unresolved = the base branch couldn't be fetched
notices-forked-because-diverged = the branch holds commits the merged pull or merge request doesn't
notices-forked-because-replay-conflicted = the commits made after the request's head conflicted with the new base

# Why the base branch wasn't refreshed; reads after a colon, lowercase.
notices-refresh-skip-offline = you're offline
notices-refresh-skip-no-upstream = it has no upstream
notices-refresh-skip-diverged = it has diverged from its upstream
notices-refresh-skip-dirty = its checkout has changes
notices-refresh-skip-checked-out = it's checked out elsewhere
notices-refresh-skip-fetch-failed = fetching failed
