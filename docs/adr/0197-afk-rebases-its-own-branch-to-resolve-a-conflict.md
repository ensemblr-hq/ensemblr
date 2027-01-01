# AFK rebases its own branch to resolve a conflict

Amends ADR 0121. Amended by [ADR 0332](0332-afk-and-the-factory-bring-in-the-base-whenever-it-has-moved.md): AFK rebases whenever the branch is behind its base, with or without a conflict, and the delivery loop looks for that twice.

ADR 0121's deny list refused rebases, pulls, merges of the base and every forced push while AFK is on, and the delivery loop put a merge conflict in the report. The app's Resolve conflicts action asks the agent to rebase onto the base and push with `git push --force-with-lease`, so under AFK its first step was refused. The user wants an AFK run to bring a conflicted pull request back to green on its own.

## Decision

**Bringing in the base is AFK's to do.** `git rebase`, `git pull` and `git merge` leave the deny list, so an AFK Session can rebase onto the base, resolve the conflicts and continue the rebase.

**A lease is the only force that passes.** `git push --force-with-lease` passes, with or without an expected value and with or without `--force-if-includes`. The gate still refuses `--force`, `-f`, a `+` refspec and a push that deletes, mirrors or prunes, and also `git commit --amend`, `git filter-branch` and `git filter-repo`.

**The delivery loop says when.** When the pull request conflicts with its base, the agent fetches, rebases, resolves each conflict so that what both sides meant still happens, runs the checks, pushes with a lease and says in its report how it resolved each one. A failed check is still fixed with a new commit.

## Considered options

- **Merging the base in, with no forced push.** Resolve conflicts rebases, so it would still be refused under AFK, and the app's prompt and AFK's brief would give two answers to one conflict.
- **Requiring `--force-if-includes` beside the lease.** It would also catch a commit someone else pushed to the branch between the agent's fetch and its push. The app's own prompts push with the lease alone, and ADR 0121 already treats the deny list as a guard against the model's habits, which the lease satisfies.

## Consequences

- An AFK run can now rewrite its own published branch, and a reviewer's line comments on the rewritten commits show as outdated.
- The lease compares against the remote-tracking branch, which `git fetch` updates. A commit someone else pushed to the Workspace's branch before the agent fetched is lost if the rebase leaves it out.
- The list can't tell the Workspace's branch from any other, so a lease push to the base passes the gate. Only the brief and the host's branch protection stop it.
- `git commit --amend` stays refused although a rebase can do the same. On an open pull request a fix goes in a new commit, so the reviewer sees what changed.
