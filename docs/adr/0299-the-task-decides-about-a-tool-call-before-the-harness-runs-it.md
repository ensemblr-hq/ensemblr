# The Task decides about a tool call before the Harness runs it

Amended by ADR 0323: a Muse Task's calls arrive as permission requests, and one whose hooks can't be checked doesn't start.

Applies to Concierge. Amends [ADR 0014](0014-claude-is-told-its-scratch-and-outputs-come-from-file-tools-and-a-scan.md), [ADR 0056](0056-connectors-decide-which-mcp-servers-a-task-gets-whatever-its-access-level.md), [ADR 0169](0169-codex-commands-reach-the-gate-through-its-pretooluse-hook.md) and [ADR 0224](0224-codex-mcp-hooks-refuse-unvouched-calls.md).

Concierge decided only about the calls a Harness passed on to it. A tool that the user's Claude Code settings allowed, or a command that `~/.codex/rules` allowed, ran without a prompt in every Approval mode, deletes included. A Codex Task did that at Sandboxed and in Never ask too, where [ADR 0087](0087-a-task-runs-on-claude-code-or-codex-and-codex-runs-through-its-app-server.md) has every command asked about or refused. The glossary says that in Ask the user approves each write, shell command and outbound action, and no decision made an exception for rules of the user's own or for commands that only read.

## Decision

**Every Claude Code and Codex Task registers the Harness's `PreToolUse` hook,** a warm spare included. Pi already asks about every call and is unchanged.

**The hook decides about shell commands, writes and MCP calls on Claude Code, and about shell commands on Codex.** That includes commands such as `ls`. Reads, Questions and the rest go on to Claude Code's own rules. Codex patches and MCP calls are still judged when Codex asks: its hook gives no patch, and it names an MCP tool without naming its server ([ADR 0224](0224-codex-mcp-hooks-refuse-unvouched-calls.md)). A patch that Codex runs from a shell command carries the command's call id, so a command the user allowed at the hook covers that patch, once per file. A command that went ahead unasked covers nothing: in Auto, a delete in its patch still asks.

**A hook call is decided as a permission request is.** A Connector that is Off refuses it, one set to Ask first asks, and then the Approval mode and the Access level the agent started with decide. A call the hook lets go on is remembered once. If the Harness's own rules then ask about that call, under the same call id and with the same input, the daemon allows it without a second card. Codex's request names only the command, so only the command is compared there.

**A held call never waits for good.** It is refused by a Stop, by the end of the turn or Subagent that made it, when the Task's agent stops, and after 23 hours.

**A Codex whose hook can't run doesn't start.** Codex runs a call whose hook fails or can't start. So before the first message the daemon's session runs the hook once, inside the Task's sandbox, in the shell Codex will use: the account's shell when it is zsh, bash or sh, else the platform's, with `-c`. The Task fails with the reason if that doesn't work. Codex 0.173 or later is also told to block a call whose hook fails (`onFailure`). A Codex older than 0.166, which can't report the hook, fails with a message that names both versions, before a thread is started or resumed. A refusal reaches Codex as exit code 2 with the reason on stderr, because Codex ignores a JSON refusal on stdout when anything else was printed there first. Ensemblr's daemon starts Codex the same way, for Sessions and for the titles it asks for.

**The hook's relay goes where the sandboxed script can write it.** Below Full access that is the Task's own Codex state directory, which the Task can write. The daemon holds the directory open and reaches everything in it relative to that handle. It follows no link, never waits to open an entry, reads only a regular file of at most 16 MiB, writes only to a FIFO, and removes only the names the script makes, never a whole tree.

## Considered options

- **`ask` rules for every Claude Code tool.** Claude Code's documentation says an `ask` rule for `Bash` stops a skill that runs a command while it loads.
- **Turning off the user's rules, or choosing launch flags by Approval mode.** The mode can change during a turn, the user's deny rules would be lost with their allow rules, and skills would break.
- **Judging Codex's MCP calls at the hook.** The name it gives is normalised and can't be trusted to select a Connector, and each call would be asked about twice.
- **Requiring Codex 0.173.** Older releases work. Running the hook before the first message catches a hook that can't start on them.

## Consequences

- An Automation in Ask or Auto can now wait for the user where a rule used to let it go on.
- A Sandboxed Codex Task in Never ask is refused commands its rules let through before.
- Every start of a Codex Task runs the user's shell once more, and every call waits for the daemon's answer.
- The hook and the agent's commands share one sandbox. A process the Task started can answer its own hook or raise a card of its own. The hook is how the user gets asked; the Access level is what limits reach.
- A sandboxed Task on macOS now shows each link where it really is, so a shell under `/run/current-system`, as nix-darwin has it, can start.

## Known limits

The Approval mode doesn't cover these:

- Commands a Claude Code skill runs while it loads. `PreToolUse` isn't called for them. From 2.1.332 Claude Code has a hook that is, `PreSkillShellCommand`, which Ensemblr uses ([ADR 0309](0309-a-skills-injected-commands-ask-the-gate-through-a-hook-of-their-own.md)). Concierge doesn't register it yet.
- Claude Code's tools other than shell, write and MCP. They follow Claude Code's own rules.
- What Codex types into a shell it already started. Codex calls no hook for it, so in a running `bash` a later command, a delete included, isn't asked about.
- Calls of Codex plugin servers and managed apps that send no approval request.
- Another `PreToolUse` hook of the user's that rewrites a call after Concierge's saw it.

One more:

- On Codex 0.166 to 0.172, a hook that starts failing after the check lets its call run.
