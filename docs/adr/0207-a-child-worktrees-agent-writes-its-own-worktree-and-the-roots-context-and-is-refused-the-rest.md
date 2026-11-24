# A child worktree's agent writes its own worktree and the root's `.context/`, and is refused the rest

Amends ADR 0206.

ADR 0206 says a child's agent can't fix a file in the root: it reports, and the Orchestrator makes the change. The gate didn't hold to that. It judged a Session in a child against the child's folder, so a write into the root counted as outside the Workspace and asked the user, and "Allow for this session" then let every later write into the root through. The ask was also wrong for the one place in the root a child does need, the root's `.context/`, where the Workspace keeps the notes, logs and scratch files its agents hand on.

## Decision

**A Session in a Child worktree writes its own worktree and the root worktree's `.context/` without asking.** The daemon places such a Session with the root's `.context/` as its `.context/` (its own `.context/` already lies inside its worktree), so the Permission mode allows both, as it allows any write inside the Workspace.

**Everything else in the root, and every sibling child, is refused** in every mode, with no ask. The gate (`ensemblr_policy::gate`) refuses it next to a write under a linked directory, with the new code `other_worktree`, and tells the model to report what should change so its Orchestrator makes the change. The gate's `Moment` carries the root worktree for a Session in a child. Sibling children are the folders beside the Session's own (`<root>/worktrees/<repo>/<workspace>/<child>`, ADR 0205). The gate compares paths as the call spells them, so the daemon asks the same question again of the path as the disk resolves it, as it does for a linked directory: a symlink inside the child, or a path under `~`, is refused there instead of asking.

**The child's brief says so** before the agent tries: it writes only in its worktree and under the root's `.context/`.

A Session in the root still asks before writing into a child's folder, as ADR 0206 has it. The root's agent is the Orchestrator, which may have a reason to, and the user decides.

## Considered options

- **Keep asking.** One prompt per child Session, and an "Allow for this session" that opens the whole root to it, which merge back exists to prevent.
- **Refuse the root's `.context/` too.** The child would keep scratch files in its own `.context/`, which moves to the root's `.context/worktrees/<child>/` when the child ends. Agents are told the Workspace's `.context/` is where to hand things on, though, and a refusal there costs a turn for nothing.
- **Allow the whole root.** Writes that skip merge back collide with the root's own uncommitted work, and the Orchestrator never sees them land.

## Consequences

- Like the linked-directory refusal, this judges the paths a file tool names (`Write`, `Edit`, `MultiEdit`, `NotebookEdit`). The gate doesn't read a shell command's redirections, so `echo > ../root/file` from a child still runs: without a sandbox, nothing stops it. Codex reports a patch's deletion as `Bash`, so it falls in the same gap.
- `RefuseReason` gains `OtherWorktree`, and the app words it in the timeline. A timeline entry carries it, so the protocol version moves (ADR 0174).
- The gate's side is `ensemblr-policy`'s `gate.rs` and `brief.rs`. The daemon's is `sessions/approvals.rs`, which finds the root and the `.context/` it places a Session with and checks the resolved paths, and `sessions/gate.rs`.
