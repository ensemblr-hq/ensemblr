# Phase 33: Issue pickup and the automations Machine

- Linear: [PS-430](https://linear.app/soldunov-dev/issue/PS-430), a sub-issue of [TSC-312](https://linear.app/theswisscheese/issue/TSC-312)
- Depends on: [phase 30](phase-30-kaneo.md), [phase 31](phase-31-project-automations.md), [phase 32](phase-32-fleet-accounts-and-secret-rows.md)
- ADRs: 0275 and 0276, with 0111, 0189, 0195, 0237, 0250, 0251, 0253, 0259, 0260, 0268, 0269, 0271
- Crates: `ensemblr-core`, `ensemblr-protocol`, `ensemblr-fleet`, `ensemblr-linear`, `ensemblr-control`, `ensemblr-daemon`, `ensemblr-client`, `ensemblr-cli`, `ensemblr-app`
- Protocol: `PROTOCOL_VERSION` 90 to 91, raised once, in part 1. The store gets no migration.

## Goal

A repository declares a status or a label and a prompt. On an interval, the daemon opens a Workspace for each issue that carries it and starts an AFK Session there, with no app open and no program of the repository's own. In a Fleet, this and every other automation runs on the one Machine the user selected.

The first consumer is ensemblr-factory, which drops its engine and its own tracker keys. Any repository can use it with any prompt.

ADRs 0275 and 0276 have every decision and the reasons. This file says what is built, in which order, and what proves it.

## What each part does

Paths are under `apps/ensemblr/crates/` unless they say otherwise.

### Part 1: Foundation

- **Core.** An automation's two actions, what the user approves and its fingerprint, the limit, the scope, `linear.projects`, the parser and `apps/ensemblr/schemas/settings.schema.json`.
- **The Fleet's rule**, pure: the two numbers for each Machine, their merge in `ensemblr-fleet/src/list.rs`, the stopping list, the rule for firing, and the model test.
- **The wire** for all parts, as the two ADRs list it.
- **`permit`** in `ensemblr-daemon/src/automation/`, the one place that says whether an automation may start.

### Part 2: Pickup

- One finder for each tracker, behind the `TrackerAccounts` seam for Linear and Kaneo and beside the Backlog's reader for the forge. None reads the Backlog's cache or the user's checkout.
- The rule for issues that are taken, which the Backlog and pickup share, with pickup's exception for another block's idle Session.
- Creating a Workspace from an issue already found, and starting its Session with the code `startConversation` runs.
- The run itself, its report, and settling a creation that a stop cut in half.
- The answer to "does a pickup of this Environment still hold a ready issue?", which part 3 needs.

### Part 3: The automations Machine

- The selection, the confirmation and giving a Machine up, in `ensemblr-daemon/src/fleet/`.
- The question to the Fleet after a start and a wake.
- Both guards handed to the Compute queue, and the pipe a process waits on until its group is recorded.
- Turning automations off on leaving, and finishing a leave that was cut off.

### Part 4: Settings file and CLI

- One checked write for everything the Issue pickup pane edits, and the labels of a Project's repository.
- `ensemblr automation list`, `enable`, `disable`, `run-now` and `log` for both kinds, `limit`, and `machine show`, `set` and `give-up`.

### Part 5: The app

- Repository → Scripts: Issue pickup with Add, Edit and Remove, the scope, the ready-marker picker and a run's record; and where automations run, with each Machine's limit and what it lacks.
- Settings → Environments, Fleet: "Automations run on", the dialog that lists what to turn on at the new Machine, "It won't come back", and the limits of the choice.
- The notice after the upgrade, and the limit in "Copy settings to…".
- Every word in all eleven languages (ADR 0212), and a snapshot of every state.

### The agent side

Built first, and merged:

- A pickup's Session is marked in its lineage.
- A first message that is a slash command goes ahead of what Ensemblr adds, and `prompts.general` goes with the first message of every new chat tab.
- The shorter linked-issue directive for a pickup's Session.
- `ensemblr_get_linked_issue` for Linear, Kaneo, GitHub and GitLab; a Kaneo organization named by its slug; the team key in Linear's metadata.
- The skill's reference says what `glab` may do while AFK is on.

### Records

ADRs 0275 and 0276 with the notes in the ADRs they amend, the glossary, the skill's `settings-toml.md`, `AGENTS.md`, this file and the assumptions.

## Order

The agent side and the records don't wait for anything. Parts 2, 3 and 4 start side by side once part 1 is in. Part 5 follows part 4. The review rounds start when all parts are merged.

## Test strategy

Test-first, against the existing fakes. Each row is proved by at least one test. A row names its tests as they land.

| # | What it proves | Where | Tests |
| --- | --- | --- | --- |
| 1 | Parsing: each kind, the mixed block, the empty block, `max_active` at 0, 1, 10 and 11 | `ensemblr-core` | to land |
| 2 | For each of the four trackers, a ready issue gives one Workspace from it and one AFK root Orchestrator, whose first message is the prompt and the link | `ensemblr-daemon/tests/it/` | to land |
| 3 | A second tick starts nothing for an issue whose Session is running, finished or failed, or whose Workspace was made by hand; after archiving it starts again. A `/-/work_items/` link for GitLab. A triage and a build block hand an issue on once the triage Session is idle, and not before | `ensemblr-daemon/tests/it/` | to land |
| 4 | The limit counts across two pickup blocks of a Project, and a finished Session frees a place | `ensemblr-daemon/tests/it/` | to land |
| 5 | Two Projects, one Linear account and no scope start nothing; `linear.projects` narrows a shared team | `ensemblr-daemon` | to land |
| 6 | An assigned issue and a dismissed one are both picked up | `ensemblr-daemon/tests/it/` | to land |
| 7 | One tracker fails: the others' issues start, and the run is recorded as failed | `ensemblr-daemon/tests/it/` | to land |
| 8 | A changed `prompt` or `issues` turns the automation off, a changed `every` or `max_active` doesn't, and an existing `command` approval survives the upgrade | `ensemblr-daemon/src/automation/tests/` | to land |
| 9 | An unmerged edit to the declaration or the scope changes nothing | `ensemblr-daemon/src/automation/tests/` | to land |
| 10 | Every key can be set, changed and cleared from Settings, and the file parses to the same values | `ensemblr-core`, `ensemblr-daemon`, `ensemblr-app` | to land |
| 11 | An Environment's limit wins over `max_active` there and changes no file | `ensemblr-daemon/src/automation/tests/` | to land |
| 12 | Two members with clones of one `origin`, both approved: only the selected one fires, for an interval, a catch-up, a wake and Run now, and for both kinds | `ensemblr-daemon/tests/it/` | to land |
| 13 | The handover: nothing fires on B before A's confirmation or on A after it learns of the move, and an issue still ready on A isn't started on B. The connection is cut at each step of a move, a chained move with A unreachable, and two conflicting moves | `ensemblr-fleet/tests/fleet/`, `ensemblr-daemon` | to land |
| 14 | B waits for an unreachable A until A is given up; an A that returns asks first and fires nothing; a Machine that left or was removed fires nothing until an automation is turned on there again | `ensemblr-daemon` | to land |
| 15 | No selection fires nothing in a Fleet, and an agent's process can't change the selection | `ensemblr-daemon/tests/it/` | to land |
| 16 | A `prompt` that starts with `/` runs as a slash command in a repository with `prompts.general`, with the issue attached | `ensemblr-daemon/src/sessions/opening/tests.rs`, `ensemblr-daemon/tests/it/` | `a_pickup_session_runs_its_slash_command_with_the_general_prompt_and_the_issue`; through a real pickup, to land |
| 17 | After an upgrade an automation that was on fires nothing in a Fleet until a Machine is selected, and fires as before outside one | `ensemblr-daemon` | to land |

Beyond the list:

- **The model test** plays random histories of selecting, sending, losing and repeating messages, starting, ending, confirming and crashing over four Machines. At most one may run or be allowed to. With joins, removals and giving up added, an overlap may involve only the exact Machines and selections ADR 0276's limits name. A second test shows that every history can settle, so the rule isn't safe by never firing.
- **The daemon killed between starting a process and recording its group** leaves no process behind.
- **A stop at each step of a creation** gives the state ADR 0275's table names, and no issue gets two Sessions.
- **An `enable` that waits for its fetch while the Machine leaves** writes nothing.
- **A released store** opens with its `user_version` unchanged.
- **No log line and no stored report** holds an issue's title.

## Out of scope

- Picking up pull or merge requests.
- Tracker operations for the `automation` Origin. Command automations and their five operations stay as they are.
- Webhooks, retries, a time limit for each issue, a `model` key.
- A selection for each repository, two Machines that share the work, and moving to another Machine when the selected one is off.

## Done when

- The tests above pass, then `just check` and the Linux and macOS signoffs.
- On a scratch repository, with a headless daemon and no app open, a Linear issue moved to the ready status becomes a Workspace with a working AFK Session within one interval. So does a labelled issue on the repository's forge.
- The same setup works from Settings alone, from adding the pickup to selecting another Machine, with a screenshot of each pane.
- With two real Machines in a Fleet, the selected one picks an issue up and the other one doesn't, before and after a move.
- The PROGRESS log, the ASSUMPTIONS entries, this file and the Linear issue agree.

## Risks

- **Two Machines run at once.** It is the one promise users can't check for themselves. The model test, the argument in ADR 0276 and the handover tests cover the rule; the limits say where it ends.
- **A deadlock between the gates.** A start now holds the Project's gate and the Fleet's lock into the Compute queue. The order in ADR 0276 has to hold everywhere, and nothing slow may run under the Fleet's lock.
- **Agents that fail at once.** Every tick opens Workspaces up to the limit, and nothing pauses the block. The check before the first creation catches a Harness the daemon knows to be missing or signed out, and no other cause.
- **A move that never ends.** A tracker that can't be read holds the old Machine's stop back. The user's way out is "It won't come back".
