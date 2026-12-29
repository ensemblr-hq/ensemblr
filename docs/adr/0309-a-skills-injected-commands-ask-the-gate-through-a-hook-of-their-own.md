# A skill's injected commands ask the gate through a hook of their own

A Claude Code skill can hold a line such as `` !`git status` ``, whose output Claude Code puts into the skill's text while it loads. Claude Code checks that command against the permission rules and never prompts: anything but an allow aborts the whole skill. Ensemblr put an `ask` rule for `Bash` under `--settings` (ADR 0121), and an ask rule wins over the skill's own `allowed-tools`, so every such skill failed in every Session on Claude Code (PS-504).

The rule was there for Approval required. The `PreToolUse` hook answers `{}` for a call the gate passes, and only the `can_use_tool` that follows applies the Permission mode's Ask. Without the rule, a call the user's Claude Code settings allow would run unasked. `PreToolUse` also never fires for an injected command, so removing the rule alone would let a typed skill run commands the gate never saw, in Read only and Plan Mode too.

## Decision

**`SpawnSettings::gate_shell` hands the shell to the gate's hooks.** On Claude Code 2.1.332 or later the driver registers `PreSkillShellCommand` beside `PreToolUse`, and answers an allowed `PreToolUse` for `Bash`, `Monitor` or `PowerShell` with `permissionDecision: "ask"`, which sends the `can_use_tool` the ask rule used to force. `Monitor` is in because Claude Code checks its commands against the `Bash` rules. On an older or unknown version it puts `Bash` back under `permissions.ask` and registers nothing new, so such skills still abort there. It also sets `sandbox.autoAllowBashIfSandboxed: false` under the same `--settings`, keeping the caller's other `sandbox` fields, because that auto-allow skips an ask rule. Nothing is assumed about an older CLI's hooks. The switch is off by default: Concierge is unchanged.

**The daemon drops `Bash` from its ask rules** and sets the switch. The other tools stay in the rule, since no injected command uses them.

**The Permission mode decides about every injected command, whoever loaded the skill.** The gate judges it as a `Bash` call. A refusal blocks the command and the skill loads without its output. A pass goes to the Permission mode, on the hook, so Approval required shows a card that is refused at the hook's deadline.

## What was seen on Claude Code 2.1.358

The driver's live tests (`crates/ensemblr-claude/tests/live/shell.rs`) and the daemon's table (`modes_live`) pass with `Bash` out of the rule:

- With the ask rule, `/probe` ends with `Shell command permission check failed`.
- `PreSkillShellCommand` reaches an SDK callback for a typed skill, a skill the model loads, a forked skill, a `.claude/commands` file and the fenced form. A deny blocks the command and the skill still loads.
- The hook's `ask` raises `can_use_tool` past an allow rule, a settings hook that answers `allow`, a built-in read-only command, a skill's `allowed-tools`, a subagent in `acceptEdits` and, for a `Monitor` command, a `Bash` allow rule.
- With Claude Code's sandbox and `autoAllowBashIfSandboxed` on, the bare ask rule asked nothing, so Approval required was skipped. The hook's `ask` still asks.
- The fallback, forced on the installed CLI with no gate registered, asks under that sandbox once its auto-allow is off.

## Considered options

- **Let a skill the user typed run its commands without a card**, as a terminal does. Claude Code reports `invoked_by: "user"` for any message the SDK app sends, and another agent's follow-up `/skill` arrives that way, so an agent could write a skill and have it run commands that Approval required would have asked about. Telling the two apart means tracking who wrote every message through the queue.
- **Keep the ask rule and document the failure.** Skills that run a command would stay unusable.
- **Narrow the rule to the commands that write.** A content rule can't list them, and it would still abort skills that run one.

## Consequences

- In Approval required, a skill asks about each command it runs while loading.
- A repository's skill can't run a command in Read only or Plan Mode unless the gate shows it only reads.
- On the ask-rule path a user's sandboxed commands ask again, their auto-allow being off for that process. Claude Code's managed settings outrank `--settings`, so an organisation that turns the auto-allow on keeps it.
- The guarantee for agent calls now rests on the hook's answer where it rested on a settings rule. A `PreToolUse` callback that fails still blocks the call (`onFailure: "block"`, ADR 0169).
- `Skill` stays an unknown tool (ADR 0170). This gates the commands a skill runs, not what its text tells the agent to do.
