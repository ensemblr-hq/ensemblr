# Plan Mode requires a connected Ensemblr plan tool

Applies to Ensemblr. Amends [ADR 0223](0223-claude-code-submits-ensemblr-plans-through-the-control-tool.md). The daemon owns Plan Mode ([ADR 0121](0121-one-daemon-gate-judges-every-agent-tool-call.md)); the control layer owns plan submission ([ADR 0111](0111-the-control-layer-moves-into-the-daemon-and-keeps-its-tools-origins-and-guardrails.md)).

ADR 0223 hid Claude Code's native plan tools when Ensemblr listed its own, before the Harness reported whether it could reach the server. Refusing the first pending status also prevented a Session from waiting for a connection that was still starting or recovering.

## Decision

**A live Session must have its Ensemblr control server connected before Plan Mode can be enabled or a planning message delivered.** Claude Code and Codex are queried through the existing Harness MCP status interface. Both startup and planning checks use the same readiness helper, a ten-second total deadline and a 100 ms polling interval.

| Report for the Ensemblr server | Decision |
| --- | --- |
| Connected | Proceed. |
| Pending | Poll until connected, a definitive refusal, or the total deadline. |
| Failed, disabled or needs authentication | Refuse immediately. |
| Server absent from a successful status report | Refuse immediately. |
| Unknown state or a failed/unavailable status request | Refuse immediately. |
| A request never answers, or pending lasts for ten seconds | Refuse at the deadline. |

Claude Code's `pending` maps to Pending. Codex's `starting`, `notStarted`, or an absent state field on a server it lists also maps to Pending. A server with no state field is distinct from a server missing from the list.

**A Session without a process has unknown connection status.** Its mode can be selected before launch. Its first planning message is checked after the process starts and the existing startup wait finishes. A resumed process is checked anew; no prior process's status admits its message. A successful later report permits the same Session to continue. Sessions started by an agent, an automation or the CLI use the same actor boundary.

**A refused first planning message stays in the Session's held queue, and the Session becomes idle.** The app also retains its failed prompt echo, with Retry and Edit. Retry by the same prompt id claims that queued row; it cannot send a copy alongside it. A queued planning message refused before delivery stays in place and the queue is held, so another drain does not retry it automatically. Nothing is recorded as a delivered prompt until the existing delivery path commits it.

For Pi, the exact staged extension and the Session's tools file must both exist, and the tools file must list Ensemblr's plan submission tool. Missing files refuse planning without recreating them during the check. Pi has no MCP connection report for this extension.

Claude Code's native plan tools stay hidden when Ensemblr provides its own. A refused planning turn never falls back to native Plan Mode. Ordinary turns keep their existing behavior after readiness is checked.

## Consequences

The app translates `plan_tool_disconnected` in every language it supports. Checking a planning boundary adds a status request, and only pending reports are polled. A server can disconnect after a successful check; Plan Mode continues to restrict writes and checks the next planning request again.

The actor handles commands in order. Stop arriving during this check waits behind it. If the Harness never answers, the readiness deadline releases the actor within ten seconds, after which the normal Stop handling runs. This bounds readiness's contribution to Stop latency; it does not change the Harness's own interrupt or termination limits.

The existing Harness status interface carries the connection information. No new Harness event or stored format is needed. The daemon protocol remains at version 97, which added the refusal and the atomic queue-edit operation; no store version or `EVENT_FORMAT` changes.
