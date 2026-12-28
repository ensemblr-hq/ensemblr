# The Concierge Bridge mints a token per Concierge Task and takes agents' messages by long poll

Amended by ADR 0306: Ensemblr posts into the mailbox too, about a turn that ended or waits for the user.

Amended by ADR 0305: the picked Bridge Task must have its effective Ensemblr Connector on to take fallback messages.

Amended by ADR 0302: messages from Ensemblr are saved before acknowledgement and survive a daemon stop; their recorded settlement and deduplication are atomic.

Amended by ADR 0218, which removes the Dev channel and its `ensemblr-next` control path.

> Amended by ADR 0180: Release-only discovery, control file v2, linked Projects, a read-only Ensemblr root and reports to the initiating Task.

> Amended by ADR 0186: the Ensemblr Connector leaves the Connectors lists for controls of its own; its Off default stays.

> Amended by ADR 0304: every answer to the long poll also says which Concierge Tasks Ensemblr is asking the user about.

> Amended in place by ADR 0126: the Bridge now has five operations, Concierge Task tokens have renewable leases, settings writes require an exact one-use permit, and unacknowledged messages are redelivered.

ADR 0112 hands the Concierge Origin to the Concierge daemon through a file in Ensemblr's runtime directory. It leaves open what the file's token may do, how a Concierge Task's Harness reaches Ensemblr, how `message_concierge` reaches Concierge, and which Access levels get the Ensemblr Connector. This ADR settles them.

## Decision

**The file's token is the Bridge token, and it opens five operations and nothing else.** At each start Ensemblr's daemon mints a token and writes `control.json` beside its socket (`$XDG_RUNTIME_DIR/ensemblr-next/control.json` on Linux) with mode 0600, through a temporary file and a rename. The file holds `{"version": 1, "url": "http://127.0.0.1:<port>", "token": "<32 hex>"}` and no other key. A clean exit removes it. The Bridge token lists no tools. It may call `mintConciergeToken`, `releaseConciergeToken`, `takeConciergeMessages`, `approveConciergeSettings` and `renewConciergeToken`, five operations served only over `/invoke` that no other token may call. Both daemons build the file and the five operations on one shared crate, `ensemblr-bridge`, so neither learns the other's code.

**Each Harness process gets a Concierge Task token of its own.** Before Concierge starts a Task's `claude`, `codex` or `pi` with the Ensemblr Connector on, its daemon mints a token for that Task. The token reaches the process through the environment, never its arguments, and Concierge renews it while the process runs and releases it when the process stops. It stands for the Concierge Origin for 120 seconds after its mint or last renewal. Minting for a Task again revokes the Task's last token, at most 64 are live, and none outlives Ensemblr's run. The guardrails count per Concierge Task per run, so each Task has 0.2's spawn budget. The Bridge token never enters a sandbox.

**Agents' messages wait in Ensemblr for a long poll.** `takeConciergeMessages` waits up to 60 seconds, 25 by default, and hands over at most 8 messages, oldest first. Ensemblr keeps that batch until the next poll acknowledges it and redelivers any unacknowledged messages before newer ones. A partial acknowledgement removes only its named messages, and a newer poll replaces one still open. A Concierge counts as connected while a poll is open and for 5 seconds after one ends. With none connected, `message_concierge` gets `not-found` and nothing is kept, as in 0.2. Otherwise the message waits, with pending and in-flight messages counting together toward the limit of 16. The call answers when Concierge acknowledges it, or fails after 30 seconds without an acknowledgement. Concierge acknowledges a message once the Bridge Task has it. An idle Task records it as the user's message, headed with the sending Workspace, Project and Session, and starts a turn. A working Task holds it, as it holds a message written on another Machine (ADR 0077), and sends one held message per turn once it is idle. Stopping the Task drops what it holds, with a notice.

**The Ensemblr Connector is Off unless a layer names it.** It is Concierge's own, named `ensemblr`, as Computer use's is. A layer's setting for every Connector it doesn't name never reaches it. Once a layer turns it on, it works at every Access level, as any allowed Connector does (ADR 0056), and below Full access its port is forwarded into the sandbox (ADR 0054). Settings warns that Ensemblr's agents run without a sandbox (ADR 0109).

**Concierge asks before a settings write, and Ensemblr binds the answer to one patch.** `ensemblr_update_app_settings` is always an `ask` rule in the Task, at every Approval mode. After the user approves, Concierge sends the exact input through `approveConciergeSettings`. Ensemblr checks every setting and grants that token one permit for at most 120 seconds. The matching call consumes it once at Ensemblr's `Confirm(AppSettings)` boundary without opening an Ensemblr UI confirmation.

**A spawn from the Concierge runs the model it names, or else the workspace's default**, which is never a frontier model. Ensemblr has no built-in Concierge, so `update_app_settings` refuses the `concierge` section and `get_app_settings` leaves it out.

## Considered options

- **One token in the file for every Concierge Task**, as the spec had it. All Tasks would share one spawn budget, nothing could revoke a Task's reach when its Connector goes Off, and every sandboxed Task would hold the key to Concierge's messages.
- **An inbox file that Concierge owns.** Ensemblr would learn a Concierge path, and telling a connected Concierge from an absent one would need a protocol of its own.
- **A Server-Sent Events route for messages.** It would be a fourth route beside `/health`, `/invoke` and `/mcp`, against ADR 0111.
- **Confirming settings writes in Ensemblr.** There may be no Ensemblr window to answer in, and the question could outlast the 120-second dispatch deadline.
- **The Connector at Full access only**, as Computer use is. Safer, but the spec gives it to every level, and the user turns it on by name.

## Consequences

- A sandboxed Concierge Task with the Connector on can have an Ensemblr agent change any repository. The Connector being Off by default, the warning and the per-Task tokens are what guard it.
- A Task's token sits in its Harness's environment, so the Task's shell and the MCP servers it starts can read it and skip Ask first. The token dies with the process, or after 120 seconds without renewal.
- When Ensemblr restarts, its port and tokens change, and a Task's Harness starts again before its next message.
- `takeConciergeMessages` isn't one of ADR 0111's blocking ops: its wait stays inside the dispatch deadline.
- Phase 17 renames the file's directory at the cutover, and phase 18 gives macOS its own place.
