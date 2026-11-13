# Phase 13: Concierge Bridge

- Linear: [TSC-325](https://linear.app/theswisscheese/issue/TSC-325)
- Milestone: M4 Agents and control
- Depends on: [phase 12](phase-12-control-layer.md)
- ADRs: 0102, 0104, 0111, 0112, 0122, 0124, 0126; Concierge ADRs 0036, 0054, 0056, 0077
- Ensemblr 0.2 ADRs, read for behaviour only: 0059, 0066
- Crates:
  - Shared: `ensemblr-bridge` (new: the control file and the Bridge token's five ops, ADRs 0124 and 0126)
  - Ensemblr side: `ensemblr-control`, `ensemblr-daemon`
  - Concierge side: `concierge-daemon`, `concierge-core`, `concierge-protocol`, `concierge-client`, `concierge-app`

Read `agent-control.md`, section "The Concierge's own surface", and `guide/06-agents.md` on the built-in Concierge, both in `~/Ensemblr/repos/ensemblr/apps/desktop/docs/`. They tell you what the old built-in Concierge could do. Ensemblr no longer has one (ADR 0112).

## Goal

A Concierge Task can see every Ensemblr Project and Workspace, start and steer agents in any workspace, read what they did, and change Ensemblr's app settings. An Ensemblr agent can message Concierge. The two apps talk only over Ensemblr's control protocol.

## Work

- **Discovery (Ensemblr side, ADR 0112).**
  - At start, the Ensemblr daemon writes `$XDG_RUNTIME_DIR/ensemblr-next/control.json` with mode 0600, holding the control URL and the Bridge token. Before cutover the directory is `ensemblr-next`; phase 17 renames it.
  - The token is minted fresh on each start, and the file is removed on a clean exit. macOS gets its own place in phase 18.
  - A Concierge Task token has a 120-second lease. Concierge renews it while the Harness process lives; expiry, release and replacement also remove the lease's settings permit.
- **The Concierge origin.**
  - It carries `concierge: true` and has no workspace of its own. It's exempt from the own-workspace rule, but every op that acts on a workspace must name one.
  - `start_conversation` from it opens a root. It may state `planMode` or `afkMode`, never both, and a `peer` is refused.
  - It gets five ops nobody else does: `focus_workspace`, `create_workspace` (a real name is required, placeholders refused), `list_projects`, `get_app_settings` and `update_app_settings`, with the strict patch schema.
  - It's withheld the same 20 ops as in 0.2, so no terminals, harnesses, merges, Review or compute queue.
  - `recall_memory` is gone. Concierge's own Project Memory replaces it.
  - Containing the Concierge itself (where it may write, whether its bash is read-only) isn't Ensemblr's job any more. Its Access level governs it.
  - A settings write still reaches Ensemblr's `Confirm(AppSettings)` decision. Concierge first asks its user, then the Bridge grants one 120-second permit for that token and exact strictly parsed patch. The daemon consumes it without opening an Ensemblr prompt.
- **Model on spawns.** Ensemblr can't see the Concierge Task's model. A spawn from the Bridge either names a model or gets the workspace's default model, which is never a frontier model. If ADR 0112 says otherwise, follow it.
- **The Concierge side, in `apps/concierge/` only.**
  - Add an "Ensemblr" Connector (Concierge ADR 0056), off by default.
  - When a Task has it on, its Harness gets an MCP server pointing at Ensemblr's `/mcp`, with the token taken from the discovery file and passed through the environment.
  - Below Full access, forward the control port into the sandbox through the Connector's exception `ports` (Concierge ADR 0054).
  - When Ensemblr isn't running, the Connector says so and the Task carries on without it.
  - Concierge never depends on an `ensemblr-*` app crate. The guardrail from phase 1 allows shared crates only, so everything goes over HTTP.
- **Messages to Concierge.**
  - When an Ensemblr agent calls `message_concierge`, the Ensemblr daemon holds the message for the Concierge origin. The guardrails (10 a session, 3 a minute) apply on Ensemblr's side.
  - The Concierge daemon picks messages up with a long-polling `/invoke` op that only the Bridge token may call.
  - Concierge delivers each message to the Bridge Task the user picked in the Connector's settings, with a header naming the sending workspace and session.
  - While that Task's turn runs, the message waits (Concierge ADR 0077).
  - Ensemblr keeps a handed-over batch until it is acknowledged. A later poll redelivers unacknowledged messages before newer ones, and partial acknowledgements remove only their message ids.
  - When no Concierge is connected, the call returns `not-found` and nothing is queued, as in 0.2.
- **UI, in Concierge.**
  - The Connector toggle, the Bridge Task picker, and the notice for when Ensemblr isn't running.
  - Ensemblr's tool calls show as ordinary tool rows.
  - Follow Concierge's UI rule: the taste skill, and `just ui-snapshots` at every window size.
- **Glossary.** Add **Concierge Bridge** to `apps/ensemblr/GLOSSARY.md` and to Concierge's `GLOSSARY.md`, with the same definition in both.

## Done when

- An integration test starts both daemons in temp dirs: Ensemblr with the fake harness from phase 5, and Concierge with its test driver. A Concierge Task lists Projects, creates a workspace, starts a conversation, waits for it, and reads its last message.
- A `message_concierge` call reaches the Bridge Task and waits while that Task is busy. With Concierge stopped, it returns `not-found`.
- With the Connector off, a Concierge Task has no Ensemblr MCP server. The token never shows up in a process's arguments or in Concierge's log.
- The policy matrix from phase 12 covers the Concierge origin: its five ops are allowed, and the 20 withheld ops are refused.
- The Bridge's five `/invoke` ops are refused to every other origin. Tests cover token lease expiry and renewal, exact one-use settings permits, replacement and replay, and mailbox redelivery after a lost response.
- `nix develop -c just check` is green for both apps, and `just mac-check` passes on the Mac.
- `just bench` is within every ADR 0108 budget, with the summary in `docs/plan/ensemblr/bench/phase-13.md`.
- Concierge's new views went through the `design-taste-frontend` skill, and its findings are fixed.
- `just ui-snapshots` covers those views at the minimum size, 1280x800, 1440x900, 1920x1080 and 2560x1440, in light and dark, with Linux and macOS chrome.
- Tests run in temp dirs. Nothing touches `~/Ensemblr`, `~/.config/ensemblr` or the user's real Concierge state.
- TSC-325 is In Review, never Done, with a comment listing what's done, the bench numbers, the snapshot paths and the assumptions made.


## Follow-up: linked Projects and the Ensemblr Bridge (ADR 0180)

ADR 0180 amends this phase's original app-wide scope and discovery contract. The user-facing name is Ensemblr Bridge.

A Concierge Project links Ensemblr Projects for all its Tasks, and a Task can add its own. The effective scope is their union, capped at 64 with additions beyond it refused; Automation Runs take their Project's links. These lists sync. Only a Task with the Ensemblr Connector on and a link gets the server and a token scoped to its links. Ensemblr filters Project-scoped lists and refuses operations outside that scope. Removing a link narrows running Tasks at once. Linear reads and app settings remain app-wide; settings writes still ask every time.

Within the links, Concierge now gets `merge_pull_request`, `start_review`, `list_run_scripts`, `start_terminal` (only `run` and `setup`), `stop_terminal` and `set_branch_name`. The eleven withheld operations are `write_terminal`, `run_queued`, `wait_for_job`, `cancel_job`, `spawn_chat_tab`, `open_tab`, `set_name`, `set_summary`, `exit_plan_mode`, `notify_orchestrator` and `message_concierge`. The Bridge token gains `listConciergeProjects`, its sixth operation, to fill the link picker. Root Sessions and reviews Concierge starts are told to report to their initiating Task with `ensemblr_message_concierge`; after Ensemblr restarts, the in-memory association is lost and reports go to the Bridge Task.

Concierge discovers only Release's control file, using `ensemblr-bridge`'s shared paths: `~/Library/Application Support/Ensemblr/control.json` on macOS and `$XDG_RUNTIME_DIR/ensemblr/control.json` on Linux. `CONCIERGE_ENSEMBLR_CONTROL_FILE` is the Dev override. Control file v2 adds `appVersion` and `root` and refuses v1. `NotInstalled`, with no control file and no Release data directory, hides every Bridge control. `VersionMismatch` attaches no server and warns "Ensemblr X and Concierge Y must match. Update both."

Whenever Ensemblr is installed, every Concierge Task treats Ensemblr's root as read-only, with the Connector on or off: the reported root, the last trusted root and default `~/Ensemblr`. The OS sandbox, Claude Code's `Edit` deny and the prompt use ADR 0093's machinery; a writable Folder beneath it cannot override it. Full access uses the permissive sandbox, the unsandboxed warm spare stays off, and Linux without user namespaces cannot start a Full access Task. Root changes narrow running Tasks at once.

### Done when

- [ ] Release discovery uses shared paths pinned to Ensemblr's `Places`; the explicit Dev override works, v1 is refused, and a version mismatch attaches nothing.
- [ ] `NotInstalled` hides Bridge controls; the root remains read-only for all Tasks, including Full access and writable child Folders, and changes narrow running Tasks.
- [ ] Project and Task links sync, Automation Runs inherit Project links, the union refuses additions beyond 64, and removing links narrows running Tasks.
- [ ] Only linked Tasks with the Connector on get scoped tokens; lists filter, out-of-scope calls give the link refusal, and the six opened operations and eleven withheld ones match ADR 0180.
- [ ] Started roots and reviews report to their initiating Task, with Bridge Task fallback after restart; app-wide settings still require exact approval and Linear reads remain app-wide.
