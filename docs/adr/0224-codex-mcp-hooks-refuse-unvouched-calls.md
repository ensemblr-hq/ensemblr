# Codex MCP hooks refuse unvouched calls

Amends ADRs 0169 and 0222. Codex can run a plugin tool or a managed app
tool without sending an approval request. That used to leave those calls
outside the daemon's Plan Mode and Read only checks.

Codex 0.163.0, 0.167.0 and 0.172.0 run `PreToolUse` before ordinary model
MCP calls reach Codex's approval logic. An explicit hook denial stops
dispatch. The matcher covers `Bash` and names starting with `mcp__`. Its text is part of the
trust hash, and a gated thread must report that matcher enabled and
trusted before it can take a prompt. [0.163 dispatch][163] ·
[0.167 dispatch][167] · [0.172 dispatch][172]

Codex 0.163 to 0.165 load the hook, but their `hooks/list` leaves out a
thread's own hooks. Ensemblr can't confirm the hook there, so it refuses to
start. The old `Bash` hook failed the same check on 0.163.0. Both apps now
name 0.166.0 as their oldest supported Codex, and Ensemblr's error says so.
We checked this with real binaries, without an account or a turn. On
0.166.0, 0.167.0 and 0.172.0, `hooks/list` reports the hook as enabled and
trusted, with the same hash we compute. Concierge used the hook for no
Task then; since [ADR 0299](0299-the-task-decides-about-a-tool-call-before-the-harness-runs-it.md)
it does, and a Task refuses an older Codex too.

The hook sends an ordinary MCP call to the gate as an unvouched tool.
Codex reports a normalized model name, which has no authority to select a
Connector, a trusted tool or a control tool. Every control tool's name
starts with `ensemblr_` and has no `__`. A hook name of that shape goes
straight back to Codex: `mcp__ensemblr__ensemblr_<tool>`, or the same with
Codex's twelve-digit hash after `mcp__ensemblr`. Anything else is an
ordinary call, such as `mcp__ensemblr__other__write`, which comes from a
server called `ensemblr__other`. The hook emits no
gate event for a name it sends back. The driver configures the control server and every
saved per-tool mode for it as `prompt`. An approval request that reaches
the daemon uses Codex's raw server and tool names. The control server
applies its own rules when the tool runs. [Names and hook input][names]

Gated threads set `features.tool_call_mcp_elicitation = true` on start,
resume and fork. The flag is on by default in all three versions.
Turning it off makes Codex put a prompt-mode approval in a
`requestUserInput` Question. In Plan Mode and Read only, ordinary MCP
calls that used to take that route are now refused. Codex applies a
managed feature pin during thread loading and can keep the flag off
without refusing the thread. A surviving fallback from a call the hook
defers still appears as a Question. [Approval fallback][question] ·
[Managed feature resolution][pins]

The thread also sets `prompt` on the plugin servers and tools named in
`config/read`, including saved approvals. In all three versions the
session config merges individual fields, and the plugin loader applies
the stricter mode. The manifest supplies the transport and the existing
configuration retains enablement and tool filters. Manifest-only servers
have no thread override. [0.163 plugin loader][p163] ·
[0.167 plugin loader][p167] · [0.172 plugin loader][p172]

| Ordinary model MCP call | Plan Mode | Read only | AFK | Approval required |
| --- | --- | --- | --- | --- |
| Ordinary name, with an approval request | Hook refuses as Unvouched and records once. Codex sends no request. | Same as Plan Mode. | Hook passes. The daemon applies its AFK rules to the request. | Hook passes. The daemon applies the Workspace's Permission mode to the request. |
| Ordinary name, with no request to the daemon | Hook refuses as Unvouched and records once. | Same as Plan Mode. | Hook passes. Rules that need the raw name depend on a request. | Hook passes. The daemon has no request to show. |
| Control server | Hook defers. The approval path and control layer use the raw names. | Same as Plan Mode. | Same as Plan Mode. | Same as Plan Mode. The control layer handles its own confirmations. |
| Other server whose hook name has a control tool's shape | Hook defers. The daemon refuses as Unvouched if Codex asks it. | Same as Plan Mode. | Hook defers. The daemon applies AFK rules if Codex asks it. | Hook defers. The daemon applies the Permission mode if Codex asks it. |

A server called `ensemblr_`, or one whose name looks like ours with the
hash, with a tool that starts with `ensemblr_` can still bypass the gate
when Codex does not send an approval request. Both names have to imitate
ours. The hook has no way to prove the origin of
that name. A local MCP program already runs code with the user's
permissions, and a remote server runs code at the connected service.
The gate governs model calls. The server's code runs under its own access.

Codex continues if it cannot start the hook or ends it on its own
timeout. The relay still refuses a missing answer before Codex's timeout.
This is the same limit as for Bash. Managed app approvals and managed
reviewer requirements can still prevent a request from reaching the
daemon. Approval required can ask only when Codex sends a request.
[ADR 0169](0169-codex-commands-reach-the-gate-through-its-pretooluse-hook.md) ·
[ADR 0222](0222-codex-sends-approval-requests-to-the-daemon.md)

Codex's configured MCP hooks and the client-only `mcpServer/tool/call`
RPC have their own dispatch. Neither app calls that RPC. Concierge
shares the prompt overrides and, since ADR 0299, turns
`gate_tool_calls` on. Its hook lets an MCP call go on unjudged and the
Task decides when Codex asks, so calls without a daemon approval request
can still miss the Approval mode. Its OS sandbox still applies below Full
access. [Hook executor][hooks] ·
[Client RPC][rpc]

[163]: https://github.com/openai/codex/blob/rust-v0.163.0/codex-rs/core/src/tools/registry.rs#L701
[167]: https://github.com/openai/codex/blob/rust-v0.167.0/codex-rs/core/src/tools/registry.rs#L855
[172]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/core/src/tools/registry.rs#L901
[names]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/core/src/tools/handlers/mcp.rs#L149
[p163]: https://github.com/openai/codex/blob/rust-v0.163.0/codex-rs/core-plugins/src/loader.rs#L1438
[p167]: https://github.com/openai/codex/blob/rust-v0.167.0/codex-rs/core-plugins/src/loader.rs#L1463
[p172]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/core-plugins/src/loader.rs#L1420
[question]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/core/src/mcp_tool_call.rs#L2028
[pins]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/core/src/config/managed_features.rs#L211
[hooks]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/core/src/hook_mcp_executor.rs#L33
[rpc]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/core/src/codex_thread.rs#L1718
