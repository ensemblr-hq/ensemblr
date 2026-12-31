# One daemon gate judges every agent tool call

Amended by ADR 0323: Muse Code asks the gate through two hooks, and a call runs only when both agree.

> Amended by ADR 0197: rebases, pulls and merges leave AFK's deny list, and a push with `--force-with-lease` passes, so AFK can resolve a conflict with the base on its own. Amended by ADR 0198: a write into Claude Code's memory folder asks no one, AFK on or off. Amended by ADR 0309: Claude Code no longer has an ask rule for `Bash`; its hook answers `ask` for a call it passes, and a skill's injected commands ask the gate through `PreSkillShellCommand`. Amended by ADR 0321: a plan from Claude Code is taken only when the gate has just passed the root's own call.

Ensemblr 0.2 ran Plan Mode on Claude Code's own `--permission-mode plan` with a classifier in the app beside it (Ensemblr 0.2 ADR 0044), and AFK refused questions and approved confirmations in the renderer (Ensemblr 0.2 ADR 0060). Ensemblr has three equal Harnesses (ADR 0110), and its daemon owns all behaviour (ADR 0105). Phase 6's daemon answers every permission request a Harness sends by the Workspace's Permission mode, but Claude Code never asks about a read, an MCP tool the user allowed, or a call a user hook lets through. Plan Mode has to fail closed on all three Harnesses, Read only has to run Plan Mode's classifier on every call (ADR 0109), and AFK must never merge.

Update (ADR 0169): Codex also asks the gate through its own `PreToolUse` hook, before the user's Codex rules can run a command unasked, every MCP server's tools ask about every call, and Claude Code's hook blocks a call whose callback fails.

## Decision

**One pure function judges every tool call.** `ensemblr_policy::gate(moment, call)`, in a new crate with no I/O, answers pass, refuse, or "this is the plan". A refusal carries a code the timeline records and the app words (ADR 0115), and a sentence the model reads. The moment is the Session's modes, the Workspace's Permission mode, the Session's role, the user's trust lists and the compute queue's settings, all read from the daemon's memory. The gate never waits for a person. Its order: Ensemblr's own control tools pass, since the control layer gates them itself; while classifying, the tool's kind, the read-only shell classifier, then the trust list, which only clears a tool nothing else knows; AFK's refusals; the heavy-command check while the queue is served. A call it can't classify while classifying is refused, and so is any call from a Session whose record can't be read. A write under a linked directory is refused in every mode.

**Every Harness asks it, on every call.** Claude Code gets a `PreToolUse` hook registered over stream-json (`hook_callback`), so the daemon sees every call, reads and user-allowed MCP tools included. Phase 6's ask rules still send every write to `can_use_tool`, where the gate runs a second time before the Permission mode decides. Codex asks through its approval requests under `approvalPolicy: "untrusted"`, and Pi through the shared extension's permission dialog. The shared drivers take these as mechanisms whose defaults leave Concierge unchanged (ADR 0104): `SpawnSettings::gate_tool_calls`, `Event::ToolGate`, `QuestionRequest::refuse`, and `Backend::REFUSAL_REACHES_MODEL`.

**Claude Code's own plan mode stays off.** Every Session keeps `--permission-mode default`, and Plan Mode is the daemon's policy on all three Harnesses. Ensemblr's `exit_plan_mode` submits the plan. ADR 0223 governs when the native tools are hidden and what happens when the control tool is unavailable. The gate still refuses `EnterPlanMode` because Plan Mode is the user's toggle. This supersedes Ensemblr 0.2 ADR 0044's use of the native mode.

**AFK refuses rather than waits.** A question is refused with instructions to act on the best reading and list the assumption, on every Harness. Codex's declined call carries no text, so the daemon steers the reason in after it. AFK approves only what Approval required would ask about. A write outside the Workspace, a change to the app's settings and the other always-ask actions are refused with a reason, since a prompt nobody answers would strand the run. A shell deny list refuses `gh pr merge`, force pushes, `git commit --amend`, rebases, pulling or merging the base, and replying to or resolving review threads.

**A restore puts files back and leaves the conversation alone.** Restoring a checkpoint takes a backup checkpoint first, then writes the checkpoint's files back as unstaged changes, untracked files included, without touching the index, HEAD or any Harness's session files. It is refused while a turn runs in the Workspace. The timeline gets a notice and the next turn's preamble a one-time note. Each Harness's own checkpointing stays off.

## Considered options

- **Claude Code's native plan mode, as in 0.2.** It brings upstream plan-workflow text the daemon argues with every turn, refuses MCP tools unless they're annotated read-only, adds a second enforcer, and does nothing for Codex or Pi.
- **Ask rules for every tool instead of a hook.** Every read would then wait on the permission path meant for people. Ask rules covering `mcp__*` stay the fallback if Claude Code drops `hook_callback`.
- **A classifier in each driver.** Three copies of the same rules would drift, and Concierge would carry Ensemblr's policy.

## Consequences

- Claude Code's hook is registered with `onFailure: "block"`, so a callback whose answer it can't use refuses the call; a CLI older than the field drops it and lets the call through (ADR 0169). The daemon answers it synchronously, registers it with a timeout of a day, holds a call at most an hour less, and denies what a driver can't deliver; writes still meet the gate on `can_use_tool`.
- `hook_callback` is internal to Claude Code's SDK. A recorded fixture and the live test pin its shape.
- A lexical allowlist rots. Every tightening also adds the read-only forms it nearly broke, because over-blocking is what makes users turn a mode off.
- The AFK deny list guards against the model's habits. It isn't a boundary: `python -c` can still run `gh`. The control layer's refusals and the delivery loop's text carry the rule too.
- Codex 0.167 retired `untrusted` in `config.toml` along with its list of safe commands, so every command its rules leave open asks, `ls` included. The app-server still takes the value, and the live test checks that `ls` asks, so a release that drops it fails there first. A command the user's own Codex rules allow never asks; Codex's `PreToolUse` hook brings it to the gate, and every MCP server is set to ask about every call (ADR 0169).
- Until phase 12 serves the control tools, Codex and Pi submit a plan by ending the turn with it, and the heavy-command refusal stays off, since agents would have no `run_queued` to turn to.
