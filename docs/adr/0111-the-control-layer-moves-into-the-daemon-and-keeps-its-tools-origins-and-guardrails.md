# The control layer moves into the daemon and keeps its tools, origins and guardrails

Amended by ADR 0275: `getLinkedIssue` is a tool, for four trackers.

Ensemblr 0.2 lets agents drive the app through a control server in the Electron main process (Ensemblr 0.2 ADR 0040, 0069, 0080). Agent skills, playbooks and the user's own prompts name its tools, so the names and what they do are a contract. The code behind them isn't: it is rewritten in the daemon from the behaviour that `apps/desktop/docs/agent-control.md` in Ensemblr 0.2 describes (ADR 0103).

## Decision

**One server on loopback, owned by the daemon.** It listens on an ephemeral port of `127.0.0.1` and serves three routes:

- `POST /invoke`: plain JSON `{op, args}`, for the Pi extension.
- `POST /mcp`: stateless streamable HTTP, a fresh server per request, so the tool list fits each caller. `GET` and `DELETE` there answer 405.
- `GET /health`.

Every route authenticates, `/health` too. A token the daemon doesn't know gets 401 at the transport. The `Host` header must be `127.0.0.1` or `localhost`, and a body over 1 MB is refused.

**The tools keep their names and meaning.** There are 54 MCP tools, each named `ensemblr_<op>` in snake case, and 5 ops served only over `/invoke`: `getSessionBrief`, `checkPlanModeTool`, `reportToolInventory`, `redactText` and `getLinkedIssue`. A failure is an envelope `{ok: false, code, error}`, never an exception that crosses the boundary. Where 0.2's docs disagree with its code (the drift listed in `ensemblr-inventory.md`), the code's numbers win.

**The token decides who is calling, never the agent.** A token is random, held in memory only, and injected into the process as `ENSEMBLR_CONTROL_URL`, `ENSEMBLR_CONTROL_TOKEN`, `ENSEMBLR_CONTROL_ROLE` and `ENSEMBLR_CONTROL_DEPTH`. It never goes on a command line, because `ps` would show it. There are three kinds of origin:

- an agent conversation, one per session, carrying `parentSessionId`, `rootSessionId` and `depth` from 0 to 2, persisted so lineage survives a restart;
- a workspace terminal, `ws:<workspaceId>:<runId>`, shared by every terminal in the workspace, Terminal agents included;
- the Concierge, which the Concierge Bridge hands to the Concierge app (ADR 0112).

**Three policy axes fold into one answer.** Role and depth: a root, a manager at depth 1 that may control only the fresh leaves it owns, and a leaf. Chat tab: `setName`, `setSummary`, `askUserQuestion` and `exitPlanMode` need one. Delegation mechanism: `ensemblr` or the Harness's native sub-agents, pinned when the session opens. The same answer builds the tool list and refuses the call.

**Scope follows the workspace.** A write acts only on the caller's own workspace, and a read may cross workspaces. The Concierge is exempt but must name a workspace on every op that acts on one.

**The guardrails keep their numbers:**

| Limit | Value |
| --- | --- |
| Depth | 2 |
| Spawns per root tree | 20 lifetime, 10 a minute |
| Terminals per root tree | 8 open, 10 starts a minute |
| Compute queue per root tree | 6 unfinished jobs, 20 enqueues a minute |
| Waits | 5 minutes |
| Dispatch | 120 s, except the six blocking ops (`askUserQuestion`, `runQueued`, `sendFollowUp`, `startConversation`, `waitForAgents`, `waitForJob`) |

**Policy stays in the ports.** Linear writes are refused unless the caller has searched first, opening only in backlog, triage or unstarted states, never moving an issue to completed or canceled, and refusing an ambiguous account. A named frontier model confirms with the user. A heavy command goes through the compute queue, whichever path it came from.

**The Pi extension is written fresh.** It calls `/invoke` and asks the daemon for every policy decision rather than carrying a copy.

## Considered options

- **A new API with new names.** Every skill and playbook would break, and agents trained on 0.2's prompts would call tools that no longer exist.
- **A Unix socket instead of loopback.** Claude Code and Codex reach an MCP server by URL, so a socket would need a relay in every session.

## Consequences

- A slow op can't stall the UI: each runs off the daemon's main loop, bounded by the dispatch timeout.
- `ensemblr_message_concierge` and the Concierge-only ops change meaning as ADR 0112 says.
- A sandboxed workspace (ADR 0109, later) has to forward the control port in, as ADR 0054 does for MCP servers.

## Amendment: triage closes unused work

[ADR 0308](0308-triage-closes-an-issue-that-needs-no-work.md) allows only a `/factory:maintain explore` root run to cancel an untouched issue or mark it a duplicate with its original linked. The skill comments first; completed states remain refused. The user still merges and completes delivered work.
