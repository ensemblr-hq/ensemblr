# The daemon takes a Claude Code plan only from a call its gate passed

Applies to Ensemblr. Amends [ADR 0121](0121-one-daemon-gate-judges-every-agent-tool-call.md), [ADR 0223](0223-claude-code-submits-ensemblr-plans-through-the-control-tool.md), and [ADR 0318](0318-ensemblr-keeps-one-memory-for-every-harness-and-machine.md), whose check it shares. PS-520.

A native Claude Code sub-agent runs in its root's process and has the root's control token. The gate refuses its `exit_plan_mode` call, but it only sees named tools. A post to `/invoke` or `/mcp` with that token never reached the gate, so the daemon saved the plan and showed it for review as the root's own. A test that posted to the server reproduced this.

It was hard to reach. In Plan Mode the gate refuses `curl` and every interpreter, so it took a process that was already running when Plan Mode was turned on, or a trusted MCP tool that can send requests. The user still had to approve the plan.

## Decision

**On a Claude Code Session, `exit_plan_mode` runs only when the gate has just passed that call from the root.** The gate notes the root's call with its input. The daemon looks for a note with the same Session, tool and input, and uses it up. Without one it answers `denied-scope`, writes no plan file, and leaves a plan that waits for review as it was. A native sub-agent's call leaves no note.

**An unused note goes when the turn ends or when the hook's answer can't be delivered.** The daemon keeps eight notes per tool and Session, and a ninth drops the oldest of that tool. The limit of eight used to cover both memory tools together. With one limit per tool, a plan and a memory can't push each other out.

**Plans and memories for all repositories share this check.** It is the one ADR 0318 brought in for saving and deleting those memories. Each has its own refusal text.

**Codex and Pi submit plans as before.** They don't tell the daemon which calls come from a native sub-agent.

## Considered options

- **A check of its own in the plan's handler.** It would be a second copy of the same rule, and the handler doesn't get the call's original input.
- **Leave it, since the user reviews every plan.** The user would be reviewing a plan the root never wrote, under the root's name, and it could replace one already waiting.

## Consequences

- A script the root runs can't submit a plan by posting it. The root has to call the tool.
- A hook of the user's that changes the tool's input makes the call differ from its note, so the plan is refused. The refusal says to call the tool again and to tell the user if that fails too.
- When a user's own hook denies a call the gate passed, its note stays like any unused one. An identical post before the note goes would be taken once, as with memories.
