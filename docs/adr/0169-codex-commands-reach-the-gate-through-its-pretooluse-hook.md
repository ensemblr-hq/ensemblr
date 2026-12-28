# Codex commands reach the gate through its PreToolUse hook

ADR 0121 has the daemon judge every tool call, and on Codex it sees a call only when Codex sends an approval request. Codex 0.167 skips that request in two cases. A command that matches a `prefix_rule(..., decision = "allow")` in the user's `~/.codex/rules` runs at once (`ExecApprovalRequirement::Skip` in `codex-rs/core/src/exec_policy.rs`), and Codex writes such a rule each time the user picks "always allow" in its terminal UI. An MCP tool whose server leaves `default_tools_approval_mode` at `auto` runs unasked when the tool says it only reads. In both cases Plan Mode, Read only, AFK and the compute queue never see the call. Claude Code's hook has a gap of its own: a callback whose answer it can't use lets the call through.

ADR 0224 extends the hook to ordinary model MCP calls and adds plugin server overrides. [ADR 0299](0299-the-task-decides-about-a-tool-call-before-the-harness-runs-it.md) turns it on for Concierge.

## Decision

**Codex gets a `PreToolUse` hook when the caller gates tool calls.** With `SpawnSettings::gate_tool_calls`, the driver adds a command hook with matcher `Bash` to the thread's config. Codex runs `PreToolUse` in its tool dispatch, before its exec policy, so the hook also sees commands the user's rules allow. Each call reaches the caller as `Event::ToolGate`, as on Claude Code, and the daemon answers it on its existing path. `apply_patch` still goes through approval requests. ADR 0224 describes the MCP hook and the remaining gaps.

**The hook is a small `sh` script that talks to the session over FIFOs.** Codex runs hooks only as programs, through the user's login shell. The session makes a private directory (mode 0700) holding a FIFO it reads. For each call the script makes its own directory with an answer FIFO, writes the hook's input there, posts the directory's path and waits. The session answers `allow`, or a deny with its reason. The script exits 2, which blocks the call, on a deny, with the reason on stderr, and on anything else, so a session that can't answer fails closed.

Update (ADR 0299): Codex runs a hook with the account's shell and `-c`, not as a login shell. A deny used to be JSON on stdout, which Codex ignores when a shell's startup file printed something first, and then the call ran.

**The thread trusts the hook, and the start checks that Codex agrees.** Codex skips a hook it hasn't trusted by the hash of its definition. The thread's config sets `hooks.state` for the hook's key (`/<session-flags>/config.toml:pre_tool_use:0:0`) with the hash Codex computes (SHA-256 of the definition as JSON with sorted keys), turns on `features.hooks`, and sets the hook's timeout to `TOOL_GATE_TIMEOUT`. After the thread opens, `hooks/list` must report the hook enabled and trusted, or the session fails to start.

**The driver sets configured MCP servers to prompt.** The servers the driver adds get `default_tools_approval_mode = "prompt"`. The user's own servers, read with `config/read`, get the same key in the thread's config, and so does each tool the user gave an `approval_mode`, because a tool's own mode beats the server's. Codex merges these partial entries into the user's (`merge_toml_values`), so their commands and settings stay. A gated session that can't read the config doesn't start.

**Claude Code's gate hook blocks when its callback fails.** The `initialize` request registers the matcher with `onFailure: "block"`. A CLI older than the field drops it.

## Considered options

- **`bypass_hook_trust` on the thread.** It needs no hash, but it also runs every unreviewed hook in the user's and the project's Codex config.
- **Lock Plan Mode, Read only and AFK on Codex, as ADR 0145 does for Codex Connectors.** It stays the fallback if a Codex release stops running session hooks for rule-allowed commands.
- **A relay program instead of the script.** Neither driver crate ships a binary, and both daemons would need a new subcommand.
- **Another `approvalPolicy`.** Only `untrusted` asks about every command, and no value makes Codex ignore the user's rules: `--ignore-rules` exists only on `codex exec`.

## Consequences

- The hash follows Codex's `hook_hash`. A release that changes it fails every gated Codex start with a clear error, never silently, and the live test shows it first.
- A rule-allowed command passes the hook and then runs without Codex's approval request, so the Workspace's Permission mode never asks about it. That matches Claude Code, where the hook's allow hands the call to Claude Code's own rules.
- Every hook call starts the user's login shell and `/bin/sh`, which adds a few milliseconds to each command.
- The hook's directory sits in the system's temporary directory. A gated session under an OS sandbox would need it in reach; Ensemblr runs Codex unsandboxed (ADR 0109). Concierge below Full access puts it in the Task's Codex state directory, which the Task can write, and reaches it through held directory handles (ADR 0299).
- Concierge's Codex Tasks also ask about every MCP call, the user's own servers included. Each one meets the Task's Approval mode.
- In Concierge the Task decides about each shell command at the hook. Codex's patches and MCP calls are judged when Codex asks (ADR 0299).
- Codex can let a call run when its hook fails some other way than exit code 2, or times out. The script exits 2 on every failure it can see, and the daemon holds a call an hour less than the hook's timeout. Both apps also run the hook before the first message and, on Codex 0.173 or later, have Codex block a call whose hook fails (ADR 0299).
- The commands Codex runs can reach the hook's directory: they run unsandboxed for Ensemblr, and in the hook's own sandbox for Concierge. Each answer has to carry a random token the script drew for its call, so an `allow` written blindly to every answer FIFO passes nothing. The script also blocks a call that has no answer half an hour before Codex's timeout, so a call whose line another process read off the queue is blocked instead of left to run. A process of the agent's that reads the queue and answers with the token, or kills the script, still gets past the hook; only an OS sandbox around Codex would close that.
