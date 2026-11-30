# Codex sends approval requests to the daemon

ADR 0096 makes Codex apps Connectors. ADR 0121 requires the daemon to judge
tool calls. ADR 0169 covers rule-allowed shell commands and MCP servers.
Codex also lets its config route an approval to its own reviewer or approve
an app tool call before asking anyone.

ADR 0224 covers ordinary model MCP calls whose approval requests skip the daemon.

## Decision

The driver requests the `user` reviewer on thread start, resume, fork and
each turn. That reviewer sends approval requests to the app-server client.
The driver reads the effective config for the working directory. App
defaults, configured apps and linked accounts get prompt mode and the
user reviewer. Each configured tool gets prompt mode, and a Connector
set to Off still disables its app.

Codex 0.172 added a reviewer setting for individual app tools. The driver
sets it when `config/read` returns the field, including when its value is
null. Earlier versions accept the app and account settings and the tool's
approval mode. ADR 0169's MCP server and tool prompt overrides still apply.

## Verification

Each thread opening must report `approvalsReviewer: "user"` before the
daemon sends a prompt. The 0.163 through 0.172 schemas have that field.
The driver refuses a missing or different value on any version. It
stops the session if a settings notification for its thread reports any
other reviewer.

Administrator requirements retain precedence. The thread response gives
the thread's reviewer. App, account and tool routing have no effective
reviewer in that response. The turn response omits the effective reviewer
too. The driver requests the user reviewer on every turn and sends no
turn settings updates. Configuration fixtures cover the app and tool
overrides.
