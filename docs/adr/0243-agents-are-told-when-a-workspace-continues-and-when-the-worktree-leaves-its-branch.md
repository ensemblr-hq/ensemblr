# Agents are told when a Workspace continues and when the worktree leaves its branch

Amends [ADR 0156](0156-a-merged-workspace-continues-on-a-numbered-successor-branch.md) and [ADR 0121](0121-one-daemon-gate-judges-every-agent-tool-call.md)'s per-turn preamble.

When pull request #112 of a Workspace merged, the user pressed Continue and the daemon moved the Workspace to `…-v1`, cut from the base. The agent in that Workspace heard nothing about it. The user then asked for a fresh branch, the agent ran `git switch -c` and opened #113 from a branch the daemon didn't know. Ensemblr kept following `…-v1`, found no pull request there, and showed Create PR with no pill. It came right only when the user renamed the Workspace onto the new branch.

Two facts were missing from the agent's context: Continue had changed the Workspace's branch, and Ensemblr tracks the pull request and Checks of one branch only, the Owned branch. The same holds on GitLab, with merge requests.

## Decision

**The per-turn preamble says so.** `ensemblr-policy`'s `BriefFacts` gains two optional facts and two blocks, placed after the worktree block and before the restore note. The daemon fills them in `sessions::modes::preamble`. Both name the change request by the Workspace's forge: pull request and `#` on GitHub, merge request and `!` on GitLab.

**The Continue note is told once to each Session, and only to a root.** It says that the Workspace's pull or merge request (with its number) merged, that the Workspace now works on branch X cut from base Y, that the agent should keep working on X and open the next request from it, and that it should not cut another branch unless the user asks. If the user does ask, the agent tells them Ensemblr follows only X, so a request from another branch won't show until they adopt that branch. When Continue forked from the old `HEAD` because the base couldn't take the work (`Notice::ForkedFromHead`), the note says "cut from where the old branch ended".

- `ContinueWorkspace` records the note in memory, in `Agent.continued`, after the `Named` event. Nothing is persisted and no event or protocol type changes.
- A Session that hasn't had the note gets it on its next turn: a Session opened before Continue, or after it.
- The note goes stale and is dropped when the Workspace's Owned branch is no longer the one it names, for instance after the user renamed it.
- A sub-agent, and a Session in a Child worktree, whose branch is its own (ADR 0206), don't take it.

**The mismatch note is told every turn the condition holds.** The daemon reads `<git_dir>/HEAD`, the file the watcher already follows, with a bounded read and no `git` process. When it names a branch other than the Owned branch, the brief says the worktree is on X, that Ensemblr follows the request and Checks of the Owned branch only, and that the agent should switch back with `git switch` or ask the user to adopt X. A detached `HEAD` says nothing, so a rebase or a bisect never reads as a mismatch. Neither does a difference seen while an operation holds the Workspace, or one the record has caught up with since: Ensemblr's own rename moves git first and the record after. A Session in a Child worktree gets no note.

**Ensemblr still doesn't follow `HEAD`.** The Owned branch moves only by an event (a rename, Continue). The notes inform the agent and leave the choice to it and the user.

The glossary's entry for the Owned branch now says it is the branch the Workspace's record names, normally the one checked out in its worktree.

## Considered options

- **The daemon follows `HEAD` and adopts whatever branch the agent switches to.** It would have shown #113 at once, but an agent's stray `git checkout` would silently change which pull request a Workspace owns, and ADR 0156's rule that Continue and rename are the only moves would go. The mismatch note leaves that call to the user.
- **Persist the Continue note per Session, as an event or a table.** It would survive a daemon restart. It needs a new event kind that Machines on older builds can't read (the reason ADR 0156 reused `Named`), or a migration, for a note whose failure mode the mismatch note already covers.
- **Repeat the Continue note every turn while it applies.** An agent's transcript already holds it, so every later turn would pay for the same paragraph. The mismatch note, whose condition can return after the agent has read it, does repeat.
- **Refuse `git switch -c` in the gate.** A user may ask for a fresh branch, and the gate can't tell that request from a stray one.

## Consequences

- A daemon that restarts forgets the Continue note. An agent that has left the Owned branch is still told on each turn by the mismatch note.
- The first turn of a Session opened after Continue repeats what the Workspace's name and branch already imply. That is one short paragraph, once.
- `ensemblr-policy` tests render both notes on both forges. `ensemblr-daemon` tests check that a continued Workspace's next brief carries the note once per Session, and that a worktree switched to another branch is told every turn until it switches back.
- Core, protocol and event types are unchanged.
