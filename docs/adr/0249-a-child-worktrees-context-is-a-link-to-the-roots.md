# A child worktree's `.context/` is a link to the root's

Amends ADR 0205 and 0207.

ADR 0207 lets a child's agent write the root's `.context/`, and ADR 0205 gives each child a `.context/` of its own, which moves to the root's `.context/worktrees/<slug>/` when the child ends. So a child's scratch files lived somewhere the Orchestrator and the user couldn't see until the child was gone, and a path an Orchestrator named in a brief meant something different to the child.

## Decision

**At the cut, a child's `.context` becomes a symbolic link to the root worktree's `.context/`.** Right after `git worktree add`, and before the files are copied and the setup script runs, the daemon makes the root's `.context/` when it is missing (with its `.gitignore`, as ever) and links `<child>/.context` to it. The target is absolute and canonical, because a Workspace with live children can't Move (ADR 0194). If something sits at `<child>/.context` already, the daemon leaves it, as before, and logs a warning.

**Git doesn't see the link.** A `.context/` pattern matches only a directory, so the link would show as an untracked file and merge back would refuse the child for "uncommitted files". The daemon adds `/.context` to the repository's `info/exclude`, which every worktree of it shares.

**The gate is unchanged.** It already resolves a write's path as the disk has it, so `<child>/.context/x` resolves to `<root>/.context/x` and is allowed without asking, and a link anywhere else in the child that points into the root is still refused with `other_worktree`.

**The daemon follows that one link, and no other.** Its own files under `.context/` (summaries, attachments, plans, terminal and queue logs) are made one component at a time and never through a link, because the sandboxed agent can plant one. `context_files::dir_inside` now follows a child's `.context` when the link is the one the daemon made: it remembers each child's link at the cut and, at start, for every live child whose link points exactly at its root's `.context/`. A link planted since, or a root `.context/` that has become a link, is refused as before.

**Ending a child removes only the link.** Merge back and discard unlink `.context` before anything removes the folder, so the root's `.context/` and its files stay. A child cut before this change has a real `.context/`, which still moves to `.context/worktrees/<slug>/`.

**The brief says so.** The child writes its worktree and `.context/`, which is the Workspace's, shared with the root and every other child, and names its files so they don't collide.

## Considered options

- **A link to a per-child sub-folder** (`.context/worktrees/<slug>/`). Nothing could collide, and nothing would move at the end. A path an Orchestrator names in a brief would still differ from the child's, and the Orchestrator and the user would read the files in a folder per child. The user chose one shared folder.
- **Keep it as it is.** The child's files stay invisible until the child ends, and the end is a move that can fail.

## Consequences

- Two children, or a child and the root, that write the same file name overwrite each other. The brief tells agents to name their files so they don't. The user accepted this.
- A child's `.context/tmp` and `.context/summaries/<session>.md` land in the root's. Summaries are per Session id, so they don't collide.
- A daemon update that forgets the registry (a restart) rebuilds it from the links on disk, so a child cut before the restart keeps working.
- A repository whose own `info/exclude` the user edits by hand keeps the `/.context` line; removing it makes merge back refuse the child until the line is back.
- `/.context` in `info/exclude` also hides `.context` in the user's own checkout of the repository and in worktrees Ensemblr doesn't manage. Nothing removes the line.
