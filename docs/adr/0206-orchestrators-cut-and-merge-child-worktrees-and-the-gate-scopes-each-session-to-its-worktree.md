# Orchestrators cut and merge child worktrees, and the gate scopes each Session to its worktree

Amends ADR 0111 and ADR 0121.

ADR 0205 gives a Workspace child worktrees. Agents need a way to use them, and the user needs to see which agent works where. The gate already refuses Claude Code's own `EnterWorktree`, because a Harness that moves itself to another checkout leaves the daemon judging paths against the wrong one.

## Decision

**One call cuts a child and starts a sub-agent in it.** `ensemblr_start_conversation` takes `worktree`: `"new"`, with a `worktreeName`, or the id of a live child. Left out, the Session opens in the caller's own worktree, as before. Only a root Session (depth 0) may pass either. A sub-agent that passes one is refused with `denied-scope`, and a Manager's Leaves open in the Manager's worktree. The answer adds `worktreeId`, `branch`, `path` and `rootUncommitted`.

**Three more tools.** `ensemblr_list_worktrees` reads each child: its branch, path, how far it is ahead of and behind the root, its uncommitted files, its Sessions and whether it is merged or discarded. `ensemblr_merge_worktree` and `ensemblr_discard_worktree` are writes withheld from sub-agents. `ensemblr_get_workspace_diff` takes a `worktreeId` and diffs that child against its merge base with the root branch.

**The modes treat them as writes.** Plan Mode refuses cutting, merging and discarding, Approval required asks first, and Read only refuses. AFK may do all three (ADR 0205).

**The gate judges a Session's paths from its own worktree.** The `worktree` of the gate's `Moment` is the Session's worktree, so an agent in a child writes only there. For a Session in the root, a child's folder counts as outside the Workspace. The refusal of `EnterWorktree` now names `ensemblr_start_conversation` with `worktree: "new"`.

**The brief says where an agent works.** A Session in a child gets a block that names the child, its folder and its branch. It says the work merges into the root's branch when the Orchestrator merges it, and that the agent never pushes, opens a pull request or touches the Base branch. It also says to commit before reporting and to merge the root's branch into its own only when asked to resolve a conflict. A root Session gets one line when its children change, and a note after a merge back saying which files changed under it.

**The Agents panel shows the worktrees.** It groups Sessions under Root and under each child. A child's header carries its name, branch, ahead and behind, uncommitted files, a state mark, and the Merge, Discard, Open terminal and Reveal actions. Delegation trees keep their hues (ADR 0160) and nest inside their worktree's group. Elsewhere a worktree is a glyph and a name, with no colour of its own (ADR 0119, 0138):

- A chat tab of a Session in a child carries the glyph.
- A sub-agent's read-only header says where it works and where its work merges.
- The title band's branch chip follows the open tab's worktree.
- The Sidebar row and the Board card count the children.
- Cutting, merging and discarding each get a timeline card.
- The Changes header gets a worktree picker.
- Dock terminals started in a child carry its name.

## Considered options

- **A separate `create_worktree` tool, then `start_conversation` with its id.** Two calls where one does, and a child cut but never started is a checkout nobody works in.
- **Letting Managers cut children for their Leaves.** The user chose one level of nesting, cut and merged only by a root Session or the user.
- **Letting a child's agent merge itself.** The Orchestrator is the one that knows when the work is done and in what order the children should land.
- **A new Worktrees tab in the right panel.** The user chose to group the Agents panel, which answers "who works where" in one place.

## Consequences

- A child's agent can't fix a file in the root, even a small one. It reports, and the Orchestrator makes the change.
- `start_conversation`'s answer grows by four fields, and the protocol version and its fingerprint move (ADR 0174).
- The control side is `ensemblr-control`'s `args/conversation.rs`, `table.rs` and playbooks, and the daemon's `control/ops/`. The gate's side is `ensemblr-policy`'s `gate.rs` and `brief.rs`. The app's is `model/agents.rs` and `ui/review/agents.rs`.
