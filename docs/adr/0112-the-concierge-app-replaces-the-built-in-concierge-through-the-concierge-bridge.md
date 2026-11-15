# The Concierge app replaces the built-in Concierge through the Concierge Bridge

> Amended by ADR 0180: Release-only discovery, control file v2, linked Projects, a read-only Ensemblr root and reports to the initiating Task.

Ensemblr 0.2 has a Concierge of its own: a panel with a top-level assistant that sits above every repo, reads every workspace, starts and steers root orchestrators, moves the board and changes app settings. It has its own control origin, its own folder under `~/Ensemblr/concierge/` with memory and artifacts, and rules that keep it from doing the work itself. The Concierge app does the same kind of supervising for work outside repos, with Projects, Memory, Automations and sync. Running two Concierges would split one assistant in two.

## Decision

**Ensemblr has no built-in Concierge.** The panel, its Harness and model settings, its folder, memory recall, clear and auto-clear, and the artifact reader are not rebuilt. The Concierge app takes over the role through the Concierge Bridge.

**The Bridge hands the Concierge origin to the Concierge daemon.** The Ensemblr daemon mints the origin's token at start and writes the control URL and the token to a file in its runtime directory, readable by the user alone. The Concierge daemon reads that file on the same Machine and reaches the control server over loopback. A Concierge Task reaches Ensemblr's tools through a Connector named Ensemblr, which Settings → Connectors switches like any other (ADR 0056). If Ensemblr isn't running, the Connector shows as unavailable and its calls fail with that reason.

**The origin keeps 0.2's rules.**

- It is exempt from the own-workspace rule, but every op that acts on a workspace must name one.
- It is denied review, merge, terminals, Terminal agents, run scripts and the compute queue, so it delegates rather than doing the work.
- `start_conversation` from it opens a root orchestrator. It may state `planMode` or `afkMode` on a spawn, but not both, and never `peer`.

**Five ops are its alone:** `focus_workspace`, `create_workspace`, `list_projects`, `get_app_settings` and `update_app_settings`. A settings write uses the strict patch schema and asks the user first, as in 0.2. `recall_memory` is dropped, because a Concierge Task has its Project's Memory (ADR 0090).

**`ensemblr_message_concierge` reaches a Concierge Task and waits its turn.** In 0.2 a message to a busy Concierge was refused, never queued. Now it goes to the Concierge Task the user chose for Ensemblr, and it waits while that Task's turn runs, as any message written elsewhere waits (ADR 0077). Its sender comes from the caller's token. The limits stay at 10 per session and 3 a minute.

**The old memory stays where it is.** v1 doesn't import `~/Ensemblr/concierge/` into a Concierge Project. The user can attach it as a Folder.

**The Bridge works on one Machine only.** Reaching another Machine's Ensemblr goes through Environments and the Fleet (ADR 0189, 0190), not the Sync server.

## Considered options

- **Rebuild the built-in Concierge in Ensemblr.** Two assistants with two memories and two ways to supervise would compete for the same job.
- **A separate API for the Bridge.** It would have to repeat every scope and guardrail rule of the control layer, and drift from it.
- **Hand the token over the daemon socket of Concierge.** That would make Ensemblr depend on Concierge's protocol crate, which ADR 0102's guardrail forbids for a public crate. A file under the user's runtime directory is all both sides need.

## Consequences

- Ensemblr without the Concierge app has no top-level assistant. Workspace agents still work, since they never needed one.
- The Concierge app needs a Connector for Ensemblr and an origin client. Both are Concierge's own crates and stay private.
- A Concierge Task below Full access can't reach the loopback control server from its sandbox unless the Connector forwards the port (ADR 0054). Phase 13 settles which Access levels get the Connector.
- Anyone who can read the user's runtime directory can drive Ensemblr as the Concierge. That is the user alone, as for the daemon socket (ADR 0012).
