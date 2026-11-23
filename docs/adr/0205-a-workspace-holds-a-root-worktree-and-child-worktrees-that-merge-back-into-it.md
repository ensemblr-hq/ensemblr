# A Workspace holds a root worktree and child worktrees that merge back into it

Amends ADR 0105's Workspace and Ensemblr 0.2 ADR 0043.

A Workspace was one git worktree. When an Orchestrator hands work to several sub-agents, they all write in that one checkout. Two of them editing the same file overwrite each other, a build one starts picks up another's half-written change, and the user can't tell from the diff which agent did what. The user wants a Workspace to run like a small factory: each sub-agent gets a checkout of its own, and its work comes back into the Workspace's branch, never straight into `master`. The Sidebar and the Board keep one entry per Workspace, because the user still thinks of the whole thing as one stream of work.

## Decision

**A Workspace is a root worktree plus any number of child worktrees.** The root worktree is what a Workspace has always had: its folder, its Owned branch and its Base branch, the one that opens the pull request. A child worktree is cut from the root's HEAD commit for one stream of agent work. It lives outside the root, at `<root>/worktrees/<repo-slug>/<workspace-slug>/<child-slug>`, so the root's watcher, its searches and its builds never see a copy of the code inside it. Its branch is `<root branch>--<child slug>`, which git accepts even when the root branch has a `/` in it, and the daemon cuts it, so the daemon may delete it.

**A child gets the Workspace's files and Setup script.** The cut copies the files `.ensemblr/settings.toml` lists and runs the Setup script in the child, as creating a Workspace does. Uncommitted files in the root are not part of the cut. The answer says how many there were.

**Each Session runs in one worktree for its whole life.** `SessionOpened` records it, and `None` means the root. The Harness starts there, the gate judges paths from there, and the terminals and compute-queue jobs the Session starts run there. The Dock's Run slot stays one per Workspace, in the root (ADR 0177).

**Merge back is a merge commit made without touching either checkout until it is known to apply.** Under the Workspace's lock, the daemon:

1. refuses while a Session in the child runs a turn, or while the child has uncommitted files;
2. runs `git merge-tree --write-tree <root branch> <child branch>`, and refuses with the conflicting files when there are any, so neither side changes;
3. writes the merge commit with `git commit-tree`, the root's HEAD and the child's HEAD as its parents;
4. runs `git merge --ff-only <commit>` in the root, which git refuses without changing anything when dirty files there would be overwritten;
5. records `WorktreeMerged`, closes the child's Sessions, stops its terminals, removes the worktree and deletes its branch.

A child whose tip the root already contains but which has no `WorktreeMerged` is recorded as merged when the daemon starts, so a crash between steps 4 and 5 loses nothing. The merge target is the root's current branch, read when the merge runs. It is never stored, so a renamed branch or a successor branch (ADR 0156) needs nothing more.

**Discard keeps a snapshot.** Discarding a child records its tip and its uncommitted files with the checkpoint plumbing under `refs/ensemblr/worktrees/<id>`, then removes it.

**The rest of a Workspace's life takes children into account.** Archiving a Workspace discards its live children first. Restoring brings back the root only. A Workspace with live children can't Move (ADR 0194); the Move answers `has-child-worktrees`. The pull request's merge preview warns, without blocking, when children haven't merged back.

**AFK may merge a child back.** The delivery loop's rule that AFK never merges is about pull requests into the Base branch, which merging back never touches.

**Git 2.38 or later.** `merge-tree --write-tree` arrived in git 2.38. The git Setup check warns below it, and merging back answers `git-too-old`.

## Considered options

- **Each child as a Workspace of its own, with the parent's branch as its Base branch.** It reused the most code, but every sub-agent's checkout became a Sidebar entry and a Board card, and delegation trees would cross Workspaces, which ADR 0111's lineage refuses on purpose.
- **`git merge` run straight in the root.** A conflict would leave the root mid-merge under an Orchestrator that may be writing there.
- **Squash merges.** The user chose merge commits, which keep the child's commits and checkpoints in the root's history.
- **Child worktrees inside the root's `.context/`.** Git ignores the folder, but the root's watcher, file index and some build tools don't.
- **Keeping a child after it merges.** Its agent could carry on and merge again, but the user chose to remove it, which keeps the disk and the Agents panel small.

## Consequences

- Each child runs the Setup script and builds from cold. In a Rust repository that means gigabytes of `target/` per child.
- Agents in the root see files change under them when a child merges back. Their next turn's brief says which.
- Children nest one level. Only a root Session or the user cuts and merges them (ADR 0206).
- The rules are pure, in `ensemblr-core`'s `worktree.rs`. The daemon's side is `workspaces/children/`, and the app's is the Agents panel's grouping (ADR 0206).
