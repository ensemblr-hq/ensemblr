# A pull request from another repository gets a branch of our own

Amends ADR 0263 on what a new Workspace may ask. ADR 0109 and 0175 stand.

A Project can be a fork the user keeps as their own version. The parent's changes then arrive as a pull request whose head is the parent's `main`. Ensemblr refused every pull request from another repository because it could only adopt the head branch, and this one can't be pushed to. In the same clones a bare `gh` acts on the parent.

## Decision

**The Workspace cuts its own branch at the request's head commit**, fetched through the Project's `origin`, independently of its configured push remote (`refs/pull/<n>/head`, `refs/merge-requests/<iid>/head`). Its Base branch is the request's. It pushes to the Project's repository and opens its own request there, so push, Checks, merge, Continue and Move treat it like any cut Workspace.

**While the branch carries commits its Base branch lacks, they keep their ids.** Resolve conflicts merges the base in, the merge dialog starts on a merge commit, and agents are told not to rebase, squash or force-push. The preview states this protection explicitly: the agent merge tool defaults to an available merge commit and refuses squash, rebase or a repository policy that forbids merge. The app dialog and an explicit CLI method remain the user's exceptions; an omitted CLI method uses merge for carried history and squash otherwise. A squash would leave the original request open and bring the same conflicts back.

**Code from a repository that is neither the user's nor the Project's parent runs only after the user agrees to that commit.** The daemon refuses before it fetches anything. Only the app can answer; agents, automations and the CLI can't. The parent isn't asked about: the Project is a copy of it, and its code already runs here. An organization the user belongs to is not their own, since others push there. A parent the forge can't name counts as no parent. Ownership compares the full nonempty repository namespace with one fresh login on the request's verified host, ignoring ASCII case. A missing repository, an empty or failed login, an organization or a subgroup confers no ownership; branch-naming caches never authorize execution.

**`gh` acts on the Project's repository.** The daemon names its host and path in every call. A remote is classified by its configured address, and by the address git's `insteadOf` makes of it when the first names no forge. When neither does, the daemon accepts `gh repo view` only if the returned path matches the full path of the address git fetches from, ignoring ASCII case. A different path or a failed lookup refuses forge reads and actions and tells agents to stop before using the forge, but keeps what is stored: the pull request is erased only when the forge is off or no address of the remote names a repository. A matching answer is kept in memory, whatever each Workspace's `git.forge` setting, while the remote's address and what `gh` picks its default from are unchanged: each remote's name, its `gh-resolved` mark, and the addresses it fetches from and pushes to. Those are the addresses in effect after `insteadOf` and `pushInsteadOf`, included files too, without credentials, so a comment, a fetch refspec, the order of sections or a new token changes nothing. The push address counts because `gh` falls back to it when the fetch address names no host it knows. Anything else is kept for a minute for reads nobody asked for, and a request from the user, Check again or a sign-in asks at once. A new clone of a fork gets `gh repo set-default origin` after cloning; a pin failure is logged and preserves the clone, and an agent in a fork is told to name it. The Backlog's `show_upstream_issues` reads the `upstream` remote before that default, so it still lists the parent's issues.

**A stored pull request is shown or acted on after one local comparison.** A refresh that verified the repository stores its name beside the request, after any redirect, with digests of what the remote said: the `git.forge` setting, the remote's name and addresses without their credentials, and, when `gh` was asked, what it picks its default from. From then on the request counts only while those still hold, its head is the Owned branch and its link is that repository's. Without such a record, or once the remote says something else, only a repository the address names by itself counts. Every reader goes by this: the sidebar, Checks, threads, prompts, Mark ready, retargeting, Continue, the change stats and the timers. None of them waits for a forge, so a restart offline shows what was verified, and a remote that moved hides it at the next read. A change to the refs or the git configuration has a stored request read again, also when nobody has Checks open, so the sidebar follows. A request that may not be shown stays stored and is asked about on a timer, which the read that hides it starts. A refresh whose remote, settings or branch changed while it ran is thrown away and asked again. Creating, merging and every other forge call still identifies its target afresh.

The record is one more field in the snapshot's JSON, which 0.3.4 reads past, so the history schema stays at 26.

## Considered options

- **Adopt the head, as `gh pr checkout` does.** Right for a head the user can push to, and it may come later. For the parent's `main` it makes a branch with nowhere to go.
- **Make the Workspace and hold its code back.** Every path that starts a process would need the check. A sandboxed Workspace (ADR 0109) is the way to run code nobody vouched for.
- **Remember trusted repositories.** The next commit from the same place is code nobody looked at.
- **Work out again whose a stored request is at each start and each view.** It needs `gh` for an alias and for a renamed repository, so a start offline hid reviews that were right, and a comment waited for the network.
- **Push the merge straight to `main`.** It skips Checks and review and fails on a protected branch.

## Consequences

- After the user agrees, the code has everything the user has: their files, sign-ins and the repository's secrets. The question says so.
- The original request closes by itself only when its commits reach the base unchanged.
- A head that moves after a Workspace was made is not followed. Creating again takes the newer commits, and asks again for a stranger's.
- Protocol versions 89 and 90.

When a branch is adopted again, locally fetched history from a distinct parent repository can still establish that its commits must keep their ids. The Owned branch, rather than the worktree's current HEAD, decides local instructions; a refreshed request head decides merge protection. Unreadable admitted history stays protected. Another clone with neither recorded provenance nor relevant fetched refs cannot infer that history: if a branch may carry another repository's commits, keep their ids until the user can establish otherwise.
