# The control table and server live in a crate, and the daemon answers every call

ADR 0111 put the control layer in the daemon and kept Ensemblr 0.2's tools, origins and guardrails. Phase 12's plan was written before phases 6 to 11 existed in code, and it assumed things the code doesn't have: no Session has a lineage, nothing spawns a sub-agent, and the daemon has no HTTP server. It also put every handler behind a dozen port traits in a separate crate. This ADR settles where each piece lives now that the code is there.

## Decision

**A new crate holds the contract; the daemon holds the behaviour.** `ensemblr-control` (Apache-2.0, in `apps/ensemblr/crates/`) owns the one table of 59 ops, every op's arguments as a strict struct whose schema is MCP's `inputSchema`, the envelope, the caller's audience and origin, the one decision function, the guardrails' pure core and the loopback server. It never reaches the daemon's state. The daemon implements one trait, `Dispatch`, with two methods: the audience of an origin, and the call itself. Its dispatcher builds the moment from phase 11's modes snapshot, asks the decision function, checks the scope, spends the guardrails on a local ledger, raises a confirmation if one is due, and runs the handler. The handlers live in the daemon in three files, one per group of ops, because they call the daemon's own services directly.

**MCP is hand-written on axum.** Stateless streamable HTTP is four JSON-RPC methods on one POST, the tool list changes with every caller, and Concierge already hand-writes the same methods. `rmcp` would add a dependency and make the per-caller list harder.

**A chat tab is a Session.** `chatTabId` is a `SessionId`. A sub-agent is a Session of its parent's Workspace, opened through the same path as any other. Its lineage (parent, root, depth, delegation, how it was spawned) goes on `SessionOpened` with a serde default, so lineage survives a restart and events written before this ADR read as roots. A parent that can't be proven makes a depth-2 leaf with no root.

**The app hears about the control layer on one subscription.** Confirmations and the focus requests from `open_tab` and the focus ops ride a single `Request::Control` subscription that every connected app opens. A questionnaire is different: it uses phase 6's question slot on the Session's own feed, and the app's existing question card renders it.

**Pi's extension registers tools and nothing else.** It reads its tool list from a per-session file that the daemon writes from the same decision, and posts every call to `/invoke`. It doesn't hook `tool_call` or `before_agent_start`. Every Pi call already reaches the gate through the shared permission dialog (ADR 0121), and the per-turn blocks reach every Harness through the daemon's preamble (ADR 0110). A second gate in the extension could disagree with the first. This amends phase 12's spec, which listed both hooks.

**Codex roots delegate through Ensemblr.** Codex's own multi-agent feature is off for every Ensemblr Session. Only Claude Code roots read `app.providers.claudeSubagentMode`.

## Considered options

- **Handlers in the crate behind port traits.** Each phase's service would need a trait with matching signatures, a double and an adapter in the daemon. Every one of those services is already `pub(crate)` in the daemon, so the adapters would be the handlers anyway.
- **`rmcp`.** Its router builds one tool list per server, and here every request has its own.
- **Pi's hooks as the spec had them.** They add a round trip per call and a second place that decides Plan Mode, which ADR 0121 avoided on purpose.
- **Focus requests through the Session feeds.** A terminal or the Concierge has no Session feed, and the app would have to follow every Session to hear them.

## Consequences

- The conformance test reads the argument names from the same structs that parse `/invoke` and build `inputSchema`, so the three can't drift.
- A handler's future is dropped when its caller hangs up. Every handler that holds something (a questionnaire, a confirmation, a wait) has to withdraw it on drop.
- Lineage on `SessionOpened` syncs with the rest of the Workspace's log. The ledger doesn't: it's a local table (ADR 0113).
- With no app connected, a focus request still succeeds and says no window is open.
- `checkPlanModeTool` stays in the table for the Concierge and for parity, though no Harness calls it.

Update (ADR 0175): a non-blocking op's confirmation ends just before its deadline with `denied-permission`, withdrawing its card.

Update (ADR 0270): `ensemblr-control` decides a call's scope too, from one look the daemon takes at the records.
