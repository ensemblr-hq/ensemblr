# A Session's Connectors are set for the Session, and the gate enforces them

Concierge's Connectors panel lets a Task turn each MCP server Allowed, Ask first or Off (Concierge ADR 0056), and Concierge carries Off and Ask first out by narrowing Claude Code's own settings: a `deniedMcpServers` entry and an `ask` rule. Ensemblr leaves the Harness's setting sources alone (ADR 0104), and every agent tool call on every Harness already meets one judge, `ensemblr_policy::gate` (ADR 0121). The user wants the same panel in the composer: which servers the Session's Harness loads, whether each connected, how many tools it offers, and a per-Session control.

## Decision

**Each Session has one setting per Connector: Allowed, Ask first or Off.** A Connector is an MCP server the Session's Harness loads, named as its Harness names it. A Connector the Session hasn't set is Allowed. The settings belong to the Session alone; there is no default layer or Project override yet. They live in the Machine's local table `session_connectors`, as linked directories do, because server names come from this Machine's settings. They are never logged or synced.

**The gate enforces them, never the Harness's settings.** The daemon hands the gate each Session's Ask first and Off Connectors as rules: the prefix their tools carry (`mcp__<server>__`, from `ensemblr_harness::mcp_tool_prefix`) and the setting. After Ensemblr's own control tools pass, the gate refuses a tool of an Off Connector with `connector_off` and a sentence naming the server, in every mode. It refuses that Connector's resource reads too (`ReadMcpResourceTool` and `ListMcpResourcesTool` name the server in their input). Ask first answers a new verdict, `Gate::AskFirst`, once Plan Mode, Read only, AFK and the queue have passed the call. The daemon raises the normal approval card with the reason `connector_ask_first`, in every Permission mode. While AFK is on, Ask first is refused instead, since no one would answer. An Off Connector still starts; only its tools are refused. A change reaches the gate at once, so the next call meets it, mid-turn too.

**On Claude Code the hook waits for the user.** Claude Code runs a tool the user allowed in its own settings without asking, so for Ask first the daemon holds the `PreToolUse` hook (`hook_callback`, ADR 0121) open until the user answers the card. It remembers the approved call, so a `can_use_tool` for the same call that may follow doesn't ask twice. An Ask first approval is never kept as an allowance, and the card offers no "Allow for this session".

**Codex's Connectors show read-only.** Codex runs a tool its server marks read-only without asking Ensemblr, so the gate can't hold Ask first or Off there. Its Connectors are listed with their status and the lock `harness_skips_gate`, and `SetSessionConnector` refuses them with `connector_locked`. Pi reports no MCP servers of its own; the panel says it loads none.

**The daemon lists them; the app only presents them.** `SessionDetail::mcp_servers` carries each Connector's name, status (connected, failed with its Harness's reason, needs sign-in, starting, turned off in the Harness, unknown), tool count, source (the repository's `.mcp.json`, the user's settings for this directory, the user's own settings, a plugin, claude.ai, a managed policy, Codex's settings), kind, setting and lock. It comes from the Harness when the Harness says: after each `Init` the daemon asks for the full status report (`mcp_status`, Codex's `mcpServerStatus/list`), and asks again every two seconds, five times at most, while a server is still starting. Until the Harness answers, the list is what the Harness's settings name, with status unknown: `.mcp.json` in the worktree and `~/.claude.json` for Claude Code, `~/.codex/config.toml` for Codex. Only names and how each server is reached are read from those files; environments, headers and tokens are skipped by the parser, and a URL is kept only long enough to read its host.

## Considered options

- **Narrow the Harness's settings, as Concierge does.** That breaks ADR 0104, needs a restart for every change, and does nothing for Codex or Pi.
- **Ask rules for `mcp__*` at launch.** Every MCP call would then reach `can_use_tool` and be decided by the Permission mode, which changes Allowed's meaning. Holding the hook keeps Allowed exactly as it was.
- **Read Claude Code's settings files for the status.** They only say what will load, not whether it connected. The Harness's own report is the truth; the files only fill the gap before it answers.

## Consequences

- `RefuseReason::ConnectorOff`, `AskReason::ConnectorAskFirst`, `AgentRequest::SetSessionConnector`, `AgentResponse::Connectors` and `AgentFailure::ConnectorLocked` are new, and `McpServerInfo` grew fields with serde defaults. The protocol is version 13.
- The store gains `LOCAL_V12`, the table `session_connectors`.
- A Connector set to Ask first in a Session at Workspace trusted still asks: the setting is stricter than the mode on purpose.
- An Ask first call whose card is never answered holds Claude Code's turn, as any approval does.
- Codex's controls stay locked until the gate sees every Codex MCP call. Codex's own per-tool approval settings could be the way, once they are verified.
- Concierge's panel view moved to `ensemblr_ui::connectors` (the row, the scrolling list, the panel and its popover), and both apps map their own data into it.
