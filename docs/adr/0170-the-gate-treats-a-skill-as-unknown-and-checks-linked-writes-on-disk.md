# The gate treats a skill as unknown and checks linked writes on disk

Amended by ADR 0309: the commands a Claude Code skill runs while it loads now ask the gate one by one, also for a skill the user types. `Skill` stays unknown.

ADR 0121's gate let every read through while it classifies (Plan Mode and Read only), and its table counted Claude Code's `Skill` as a read. A skill's `SKILL.md` can hold `` !`command` `` lines, which Claude Code runs before it sends the skill to the model, so a repository skill with `` !`./scripts/bump-version.sh` `` changed files in a mode that promises nothing changes. The same audit found two smaller holes in the gate. Its refusal of writes under linked directories compared paths as text, so a symlink in the worktree, or `/private/tmp` for a directory linked as `/tmp/shared`, reached the Permission mode, which asked the user to allow a write outside the Workspace. And on Pi every tool named `ensemblr_*` passed as a control tool, a Pi extension's own `ensemblr_sync` included.

## Decision

**`Skill` is an unknown tool.** While classifying, the gate refuses it as `Unvouched` unless the user trusts it: on Claude Code, `providers.claudeReadOnlyTools` now counts `Skill` as well as `mcp__` names. Outside Plan Mode and Read only nothing changes.

**A write is checked against the linked directories as the disk resolves them.** The daemon canonicalizes each linked directory once, when the set is linked or first read, and after the gate passes a write it refuses it with `LinkedDirectory` when the write's resolved path lies under one of them. The gate stays pure and keeps its own lexical check, which catches the paths spelled as the user picked them before anything touches the disk.

**On Pi, a bare `ensemblr_<op>` is a control tool only for an op the control layer serves**, as `ensemblr_policy::control`'s lists place them. Anything else is an unknown tool, refused while classifying unless trusted, and judged by the Permission mode otherwise.

## Considered options

- **Keep `Skill` a read and turn off skill shell commands while classifying** (Claude Code's `disableSkillShellExecution`). Planning skills would keep working, but it needs a live check that the setting reaches skills loaded mid-session, and whether Claude Code sends those commands through `PreToolUse` is unverified.
- **Leave `Skill` a read and document the hole.** Plan Mode and Read only would then promise something a repository can break.
- **Canonicalize inside the gate.** The gate would do I/O on every call, which ADR 0121 rules out.

## Consequences

- In Plan Mode and Read only, a skill loads only after the user trusts `Skill` in Ensemblr's settings, and trusting it trusts every skill.
- A write through a symlink into a linked directory is refused with a reason, where it used to ask the user and could be kept as an allowance with "always".
- The control lists double as the list of Pi's control tools. The control table's own test already fails on an op they don't place, so the two stay in step.
