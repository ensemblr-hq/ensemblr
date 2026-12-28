# Plan Mode requires a connected Ensemblr plan tool

Applies to Ensemblr. Amends [ADR 0223](0223-claude-code-submits-ensemblr-plans-through-the-control-tool.md). The daemon owns Plan Mode ([ADR 0121](0121-one-daemon-gate-judges-every-agent-tool-call.md)); the control layer owns plan submission ([ADR 0111](0111-the-control-layer-moves-into-the-daemon-and-keeps-its-tools-origins-and-guardrails.md)).

ADR 0223 hid Claude Code's native plan tools when Ensemblr listed its own, before the Harness reported whether it could reach the server. Refusing the first pending status also prevented a Session from waiting for a connection that was still starting or recovering.

## Decision

**A live Session must have its Ensemblr control server connected before Plan Mode can be enabled or a planning message delivered.** Claude Code and Codex are queried through the existing Harness MCP status interface. Both startup and planning checks use the same readiness helper, a ten-second total deadline and a 100 ms polling interval.

| Report for the Ensemblr server | Decision |
| --- | --- |
| Connected | Proceed. |
| Pending, or absent from a successful status report | Ask again until connected, a definitive refusal, or the total deadline. |
| Failed, disabled or needs authentication | Refuse immediately. |
| Unknown state or a failed/unavailable status request | Refuse immediately. |
| A request never answers, or the server stays pending or absent for ten seconds | Refuse at the deadline. |

Claude Code's `pending` maps to Pending. Codex's `starting`, `notStarted`, or an absent state field on a server it lists also maps to Pending. A Harness can answer before it has listed a server it is still loading, so an absent server is asked for again. Codex pages its list, and the check reads every page.

**The check doesn't read the server's tool list.** The control layer lists `ensemblr_exit_plan_mode` for every Session that may submit a plan, and serves that list from the same table that decides it. It withholds the tool only from a sub-agent, a Session without a chat tab and Concierge, which plan in their final message by design (ADR 0223), so refusing on a list without it would stop every planning sub-agent. This holds for all three Harnesses. A Harness that drops a listed tool through the user's own settings isn't detected.

**A Session without a process has unknown connection status.** Its mode can be selected before launch. Its first planning message is checked after the process starts and the existing startup wait finishes. A resumed process is checked anew; no prior process's status admits its message. A successful later report permits the same Session to continue. Sessions started by an agent, an automation or the CLI use the same actor boundary.

**The refusal says who holds the message.** A refused first planning message goes into the Session's queue, which is held, and the Session becomes idle. A queued planning message refused before delivery keeps its row, and the queue is held, so another drain doesn't retry it by itself. Both refusals carry `held: true`: the app drops its own copy at once and says why in a toast, whether or not the queue's update has arrived. A later message that was never queued is refused with `held: false` and stays in the app as a failed prompt with Retry and Edit. Nothing is recorded as a delivered prompt until the existing delivery path commits it.

**Resume asks for the plan tool before it lets the queue go.** A Session that plans and has no tool answers Resume with the refusal, and its queue stays held. A drain has nobody waiting for its answer, so its refusal is recorded in the timeline as a notice, once, since the held queue isn't drained again. A refused Continue at reset records the same notice.

**The daemon says who has a queued message that was taken back to edit.** The app gives each click on Edit an id, and the daemon takes the row out in one step. In memory, it remembers which take got each message for as long as it runs, and the messages of a Session's latest 32 takes. It answers from its own records, in this order:

1. This take has the message, now or from an earlier ask: it gets the message, whole.
2. The timeline has it, as the store says: it was sent.
3. Another take has it.
4. None of these: unknown. The daemon restarted since the take, the message was removed from the queue, or this take has it but more than 32 takes ago.

A closed Session answers in the same order. It refuses only to let go of a message still in its queue.

When the connection loses the answer, the app keeps its copy and asks again under the same id after the reconnect. The message goes to the composer on 1, and the app's copy on 4, so nothing the user typed is lost. The copy also goes there when a later ask is refused for a reason that doesn't say the row is still in the queue. The app never works out from the queue or the timeline who has it, because it sees only part of either.

**A message is in its Session's queue once, and is sent once.** The app sends a message again under the prompt id it had. The daemon looks for that id before it delivers or queues anything: a recorded or queued message is answered as such and stays as it is, and one that a remembered take got is refused with `queued_message_taken`. The app then drops its copy and says the message left the queue. Rows that 0.3.5 or older queued twice under one id show as one and leave the queue together.

For Pi, the launch says whether it gave the process the staged extension and the Session's tools file, and the process's Session keeps that answer. Pi can plan when it did and both files are still there. Files alone prove nothing: an earlier launch may have left them, or a failed write. The check doesn't read the tools file, which lists what the control layer serves that Session: a sub-agent's leaves the plan tool out, and the sub-agent still plans. Missing files refuse planning without recreating them during the check. Pi has no MCP connection report for this extension.

Claude Code's native plan tools stay hidden when Ensemblr provides its own. A refused planning turn never falls back to native Plan Mode. Ordinary turns keep their existing behavior after readiness is checked.

## Consequences

The app translates `plan_tool_disconnected` in every language it supports. Checking a planning boundary adds a status request, and only pending or absent reports are polled. A server can disconnect after a successful check; Plan Mode continues to restrict writes and checks the next planning request again.

The actor handles commands in order. Stop arriving during this check waits behind it. If the Harness never answers, the readiness deadline releases the actor within ten seconds, after which the normal Stop handling runs. This bounds readiness's contribution to Stop latency; it does not change the Harness's own interrupt or termination limits.

The existing Harness status interface carries the connection information, so no new Harness event is needed. The daemon protocol remains at version 97, which added the refusal and the queue-edit operation. No store version or `EVENT_FORMAT` changes: the notice is a new kind of timeline entry, and a daemon that doesn't know it leaves it out of the page.

While the daemon runs, one window at most gets a message taken back to edit, unless it was removed from the queue. A take is forgotten when the daemon restarts. If two windows asked for the same message and one answer was lost, both can then have the text. Neither copy is sent by itself.

A failed prompt whose answer was lost offers Edit as well as Retry, and Edit doesn't ask the daemon. If another window took that message from the queue before this one saw it there, Edit leaves the text in both drafts, and each is sent only when the user sends it.
