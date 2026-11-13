# Create from offers Continue and New branch, and a new branch merges into the one it came from

Amends the 2026-10-28 QA pass 3 entry in `docs/plan/ensemblr/ASSUMPTIONS.md`, which settled what Create from's rows do.

Create from… took a branch or pull request head over only when no other worktree had it. When one did, even a worktree Ensemblr no longer knew about, the row offered only Create, which cut a new branch from the head and left the pull request behind. The user hit this twice on an open pull request whose head was still checked out in an old worktree: each new Workspace got a fresh branch at the same commit, with no pull request linked and its diff against `master`.

A branch cut from another also took the Project's default branch as its Base branch, so its diff and any pull request it opened held every commit of the branch it came from.

## Decision

**A branch or pull request head that no live Workspace has offers Continue and New branch.** Continue (Enter) takes the branch over, as Use branch did, and a pull request comes with it: its Base branch is the pull request's, and the Workspace links the pull request. New branch cuts a branch from the head's tip. A head a live Workspace has still offers Open and New branch (Duplicate branch before). The default branch still only cuts.

**When another worktree has the branch, Continue is still offered.** The daemon refuses it, and the row says where the branch is checked out: the Project's own folder, another Workspace, or the path of a worktree Ensemblr didn't make. Picking New branch instead stays the user's call.

**A branch cut from another merges back into it.** `SourceRequest::Branch { duplicate: true }` makes the source branch the new Workspace's Base branch, unless the request names a `base`. The title band then reads "into <that branch>", the diff holds only the new work, and a new pull request opens into that branch.

## Considered options

- **Keep cutting a new branch when another worktree has the head, and say why on the row.** The user asked for the choice, and the silent fallback is what left their pull request behind.
- **Free the branch by detaching the other worktree.** That changes a checkout Ensemblr may not own, and could surprise whoever works there.
- **Keep the default branch as a cut branch's Base branch.** The title band would keep saying "into master" for work stacked on another branch, and its pull request would open into `master` with the other branch's commits in it.

## Consequences

- The CLI's `ensemblr workspace create --branch <b> --duplicate` gets `<b>` as its Base branch too.
- Create from no longer reads `BranchInfo::checked_out`. The daemon checks who holds the branch when it creates the Workspace, which is the check that counts.
- Pressing Continue on a branch another worktree has fails once, with the reason on the row, instead of making a Workspace the user didn't ask for.
