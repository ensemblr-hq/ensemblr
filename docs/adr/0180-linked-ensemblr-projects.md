# Concierge drives only the Ensemblr Projects linked to it and never writes to Ensemblr's root

> Amended by ADR 0186: the Bridge's setting and links are set in the composer's Bridge menu, a Project's Ensemblr tab and Settings' Ensemblr Bridge section, never among the Connectors.
>
> Amended by ADR 0187: a Task at Folder access and above reads each linked Project's clone and Workspaces, which are read-only even outside the root.

Amends ADR 0112, ADR 0124 and ADR 0126.

Concierge looked for Dev Ensemblr's control file and therefore could not connect to an installed Release. Its Task tokens reached every Ensemblr Project, and Full access Tasks could write directly into Workspaces. The Bridge needs an explicit Project scope and a filesystem boundary so Concierge delegates repository work to Ensemblr's agents.

## Decision

**The Ensemblr Bridge reaches Release Ensemblr only.** Concierge reads `~/Library/Application Support/Ensemblr/control.json` on macOS and `$XDG_RUNTIME_DIR/ensemblr/control.json` on Linux. `CONCIERGE_ENSEMBLR_CONTROL_FILE` overrides discovery for a Dev build. Both apps take these paths from `ensemblr-bridge`; a test pins them to Ensemblr's `Places`. The name people read is Ensemblr Bridge; existing code identifiers stay.

**Control file v2 names the app version and root.** It adds `appVersion` and `root` to `version`, `url` and `token`. Parsing stays strict and refuses v1. With no control file and no Release data directory, `EnsemblrState::NotInstalled` hides every Bridge control in Concierge. `VersionMismatch` attaches no server and shows the warning "Ensemblr X and Concierge Y must match. Update both." Both apps ship together (ADR 0181).

**Concierge never writes to Ensemblr's root.** Whenever Ensemblr is installed, its reported root, the last root a trusted file reported, and Release's default `~/Ensemblr` are read-only for every Concierge Task, whether the Connector is on or off. ADR 0093's machinery enforces this through the OS sandbox, Claude Code's `Edit` deny and the prompt. This restriction wins over a writable Folder beneath the root. Full access Tasks use the permissive sandbox; the unsandboxed warm spare stays off while Ensemblr is installed. On Linux without user namespaces, a Full access Task cannot start. A root change narrows running Tasks at once.

**A Task reaches the union of its Project's links and its own.** A Concierge Project links Ensemblr Projects for all its Tasks; a Task can add links. The union is capped at 64 and an addition beyond that is refused. An Automation's Runs take their Project's links. The lists sync. A Task gets Ensemblr's server only with the Ensemblr Connector on and at least one link, and its token is minted for those Projects. Removing a link anywhere narrows running Tasks at once.

**Ensemblr enforces the links at its Control layer.** Every Project-scoped list is filtered to the token's Projects, and an operation naming another Project is refused with "<Project> isn't linked to this Concierge Task. Ask the user to link it in Concierge." Linear reads stay app-wide. App settings also stay app-wide, with the exact one-use permit and confirmation on every write from ADR 0126. `listConciergeProjects` is the sixth Bridge-token operation; it lists all Projects for Concierge's link picker and is absent from agents' tools.

**Concierge can merge, review and run declared scripts inside its links.** The newly opened operations are `merge_pull_request`, `start_review`, `list_run_scripts`, `start_terminal` (only `run` and `setup`), `stop_terminal` and `set_branch_name`. Merging follows the Task's Approval mode. Eleven operations remain withheld: `write_terminal`, `run_queued`, `wait_for_job`, `cancel_job`, `spawn_chat_tab`, `open_tab`, `set_name`, `set_summary`, `exit_plan_mode`, `notify_orchestrator` and `message_concierge`. Concierge creates Workspaces, starts and steers orchestrators and reviews, and never writes to a Workspace itself.

**A Session tree reports back to the Task that started it.** A root Session or review started by a Concierge Task is told which Task started it and to report with `ensemblr_message_concierge`. Messages from that tree reach that Task, with the Bridge Task as fallback. Ensemblr keeps this association in memory only; after a restart, messages from those trees fall back to the Bridge Task.

## Considered options

- **Protect each Project's paths separately.** New Projects, clones and Workspaces would need protection as they appear. Protecting the whole root covers them before Concierge discovers them.
- **Keep access to every Project.** A Connector switch alone gives no way to confine a Task's repository work to what the user linked.
- **Look for every channel's control file.** With Dev and Release installed together, discovery could attach the wrong app. Dev has an explicit override.
- **Keep links only on Tasks.** Every Task and Automation Run would need the same links added again. Project links give them a shared scope while Tasks can add their own.
- **Keep merge and review withheld.** Concierge would need an orchestrator just to press the same controls. The Control layer already checks the linked Project, and the Task's Approval mode governs its calls.

## Consequences

- Users link Projects before a Task can drive Ensemblr; turning on the Connector alone attaches no server.
- Full access no longer means an unsandboxed process while Ensemblr is installed. Linux needs user namespaces for these Tasks too.
- A moved or temporarily unavailable Ensemblr root stays protected through the last trusted root and the default root.
- After an Ensemblr restart, the Bridge Task receives reports whose initiating Task association was lost.
- Old control files and mismatched app versions require updating both apps; Concierge can still run without Ensemblr.
