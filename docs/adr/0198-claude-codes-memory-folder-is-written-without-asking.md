# Claude Code's memory folder is written without asking

Amends ADR 0109 and ADR 0121.

Claude Code keeps a memory for each project in `~/.claude/projects/<project>/memory/` and writes it with its own Write and Edit tools whenever it learns something worth keeping. The folder is outside the Workspace. Workspace trusted asked the user about each memory, Approval required asked as it does for every write, and AFK refused each one as a write outside the Workspace. The user wants memories saved without a prompt, AFK on or off.

## Decision

**A write into a Claude Code memory folder is the agent's own state.** The daemon's answer to a permission request allows a write whose every path is a file under `<home>/.claude/projects/<project>/memory/`, in Workspace trusted and in Approval required, before the mode would ask. AFK never sees an ask for it, so it doesn't refuse one either.

**Only on Claude Code.** The daemon hands the folder to that answer for Claude Code Sessions, and for the fake Harness that stands in for Claude Code in tests. A Codex or Pi Session asks as before.

**Any project's memory folder.** Claude Code names a worktree's folder after its main checkout, by a rule it doesn't document, so the daemon doesn't work out the name. A file in any project's memory folder passes.

**Read only and Plan Mode still refuse it.** Both promise that nothing is written, and the gate refuses the write before the permission answer runs.

## Considered options

- **Only the Session's own project folder.** Working out Claude Code's name for it means copying an undocumented rule that may change between releases, and a wrong guess brings the prompt back.
- **Memories in Plan Mode and Read only too.** The user asked about prompts, and both modes refuse without one. Letting writes through would loosen the classifier that ADR 0121 makes fail closed.

## Consequences

- A Claude Code Session can change another project's memory without asking.
- The daemon finds the folder from its own `HOME`, as a Move finds `~/.claude/projects` (ADR 0194). A `CLAUDE_CONFIG_DIR` from the login shell, or Claude Code's `autoMemoryDirectory` setting, puts the memory where the daemon doesn't look, and those writes ask as before.
- A Bash command that writes the folder is judged like any other command: Workspace trusted runs it, and Approval required asks.
