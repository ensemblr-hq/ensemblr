# AFK and the factory bring in the base whenever it has moved

Applies to Ensemblr. Amends [ADR 0197](0197-afk-rebases-its-own-branch-to-resolve-a-conflict.md), which let an AFK agent rebase only when its open pull request conflicts with the base. Extends [ADR 0284](0284-the-factory-is-built-in-as-a-second-plugin.md).

With several Workspaces running, merging one leaves the others behind (PS-537). An AFK agent wasn't told to look, and the factory looked once, before its gates and CI ran. So the user turned AFK off, asked for a rebase, and turned AFK on again. The gate never stood in the way: since ADR 0197 it passes `git rebase` and `git push --force-with-lease`. Only the instructions held the agent back.

## Decision

**AFK may rebase whenever the branch is behind its base.** It needs no conflict and no open pull request. AFK's brief, the playbook's git rule and the `ensemblr` skill's git reference all say so. The gate doesn't change.

**The delivery loop looks twice.** It fetches the base before it pushes, and again once the checks settle. When the branch is behind, the agent rebases, resolves each conflict so that what both sides meant still happens, and runs the checks. After the second look it pushes and watches the checks again.

**The loop's forced push is `git push --force-with-lease --force-if-includes <remote> <branch>`.** It names one branch, so no push setting widens it to others. All Workspaces of a Project share their remote-tracking branches, so any of them can fetch a commit someone else pushed to this branch. A lease alone then lets the push drop that commit. With `--force-if-includes` git refuses the push while the local branch has never held that commit. ADR 0197 left the flag out of the loop, when a rebase was the exception. The gate still takes a lease without it.

**A conflict on an open pull request doesn't wait for the checks.** GitHub starts no `pull_request` workflow while the request conflicts, so the checks might never settle.

**The factory looks again between CI and Ready, and merges.** Its delivery steps get a step of their own for it, which `build`, `maintain` and `adopt` share. The run merges the base in, runs every local gate, has its conflict resolutions reviewed, pushes and watches CI again.

**Two rounds, then only conflicts.** After two rounds on an open pull request, a base that only moved is left alone and the report says so. A conflict is still resolved.

**The report says when the base came in** and how each conflict was resolved.

**A merge of the base keeps the factory's approval.** Reviewers read only the conflict resolutions (`git show --remerge-diff`), and what those touch is verified again. With no conflict, the approval and the verdicts the merge's first parent had carry over to the merge commit once the local gates pass. Commits that had none still need them.

**Commits carried from another repository keep their ids.** Such a branch still gets the base merged in, with no rebase and no forced push ([ADR 0272](0272-a-pull-request-from-another-repository-gets-a-branch-of-our-own.md)).

## Alternatives weighed

- **Have the daemon watch the base and message the Session.** It would also reach a run that has already reported. It needs a watcher, a rule for which Sessions to wake and a limit on what they spend, so it is an issue of its own.
- **Rebase in the factory too.** Both loops would then do the same. But a rebase gives the commits its reviewers approved new ids, and it needs a forced push, which the factory never makes.
- **Merge the base in under AFK too, with no forced push.** ADR 0197 weighed this. Resolve conflicts rebases, so the app and AFK's brief would give two answers to one conflict.
- **A lease on a commit id the agent wrote down** (`--force-with-lease=<branch>:<id>`). It protects as well, but the agent has to keep the right id through a rebase and a round of checks.
- **No limit on the rounds.** In a repository where something lands every few minutes, a run would never report.

## Consequences

- AFK rewrites its published branch more often, so a reviewer's line comments show as outdated more often.
- ADR 0197 names a loss this makes more likely: a commit someone else pushed to the branch is dropped when a rebase leaves it out. The loop now tells the agent to take such commits in before it rebases, and git refuses its push when the branch never held them.
- A rebase drops merge commits, and with them what one changed by hand, such as a fix made while merging a Child worktree. No push flag catches that, so the loop tells the agent to carry those changes over.
- A run can take up to two more rounds of checks for a base that moved, and one more for each later conflict.
- A run that has already reported isn't woken when the base moves later.
- These are instructions. No code checks that an agent followed them.
