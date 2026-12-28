# Plan Mode requires a connected Ensemblr plan tool

Amends ADR 0223. The daemon still owns Plan Mode (ADR 0121), and the control layer still owns plan submission (ADR 0111).

## Decision

A live Session must have its Ensemblr control server connected before Plan Mode can be enabled or a planning message delivered. Claude Code and Codex are queried through the Harness's MCP status request at that boundary. A failed, missing or unanswered report refuses the operation with `plan_tool_disconnected`. The app translates the reason in every language it supports. A later successful report permits the same Session to continue.

A Session without a process has no connection report. Its mode can be chosen before launch; its first planning message is checked after the process starts and the existing startup wait finishes. This covers a fresh Session, a resumed process, a Session started by another agent, an automation and the CLI. A prior process's status is never used to admit a new process's message.

For Pi, the staged extension and the Session's tools file must both exist, and the tools file must list Ensemblr's plan submission tool. Missing files refuse planning without recreating them during the check.

Claude Code's native plan tools stay hidden when Ensemblr provides its own. A refused planning turn never falls back to native Plan Mode. Ordinary turns keep their existing startup behavior.

## Consequences

Checking each planning boundary adds a control request to Claude Code and Codex. The check waits at most ten seconds. An unavailable status request refuses planning conservatively. A server may still disconnect after a successful check; Ensemblr's Plan Mode continues to restrict writes, and the next planning request checks again.

The existing Harness MCP status interface already carries the needed connection information. No new Harness event or stored format is needed. The daemon protocol gains the refusal and the atomic queue-edit operation in version 97, without changing a store version or `EVENT_FORMAT`.
