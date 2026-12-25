# A merged Workspace continues on a numbered successor branch

Once a Workspace's PR merged, the only ways to keep working there were a new Workspace or a branch whose PR was already closed. Ensemblr 0.2 offers **Continue** beside Archive on a merged PR (its ADR 0035, guide 05 "Continuing finished work"), and the owner asked for it after ADR 0155 left it out.

## Decision

**Continue moves the Workspace onto `<branch>-v1`, forked from its freshly fetched Base branch.** `ContinueWorkspace` is refused unless the Workspace is live and Ready and its stored PR is merged (`Failure::NotMerged`). The successor's name bumps a `-v<n>` marker instead of stacking one (`bach-v1` becomes `bach-v2`), keeps the prefix (`octocat/bach` becomes `octocat/bach-v1`), and skips names a local branch already holds. The merged branch stays where it is, and the successor tracks nothing until it is pushed.

**Work after the merged head comes along.** When `HEAD` is ahead of the PR's merged head, those commits are replayed onto the base in the object store (`git merge-tree --merge-base`, then `git commit-tree`), keeping each commit's author and message. The worktree changes once, through `git switch -c`, which carries uncommitted work over or refuses with `Failure::UncommittedWouldBeOverwritten` naming the files, before any branch exists.

**When the base can't take the work, the successor forks from `HEAD`** and the answer carries `Notice::ForkedFromHead`: the base couldn't be fetched or resolved (`BaseUnresolved`), `HEAD` and the merged head diverged (`Diverged`), or a replayed commit conflicted or was a merge (`ReplayConflicted`). git older than 2.40 has no `merge-tree --merge-base`, so it takes the last path.

**The branch moves through the event log** as `WorkspaceEvent::Named { name: None, branch }`, which older builds already read, so there is no new event kind. `NamedBy` is chosen so the naming state stays; a placeholder name becomes provisional, which an agent may still rename.

**The merged PR stops being the Workspace's.** Its snapshot and threads are cleared under the refresh lock, and `linked()` ignores a PR whose head isn't the Workspace's current branch, so the poller, which asks GitHub by branch, can't find it again. A card in Done moves back to In progress.

**The app offers it on a merged PR's band**, as Continue beside Archive (ADR 0155).

## Considered options

- **Rename the merged branch in place and reset it to the base.** One branch per Workspace, but it rewrites a branch the merged PR still points at, and a later push would land on that PR.
- **A new `Continued` event.** Clearer in the log, but other Machines on older builds couldn't read it, and `Named` already carries a branch change.
- **Replay with `git rebase` in the worktree.** Simpler, but it refuses a dirty worktree and can stop mid-conflict, leaving the Workspace half moved.

## Consequences

- `ensemblr-daemon`'s `workspaces::successor` holds the op, its naming and its git; `tests/it/workspace_continue.rs` covers the cases above.
- An adopted Workspace may continue. It stays marked Adopted, so Ensemblr never deletes or renames the successor it cut.
- The protocol gains `Failure::NotMerged`, `Failure::UncommittedWouldBeOverwritten`, `Notice::ForkedFromHead` with `ForkedBecause`, and `GitStatusView.head`, which tells the app whether there is work past a merged PR's head.
