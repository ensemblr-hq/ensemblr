# Project automations

Applies to Ensemblr. Extends ADR 0021 (its catch-up and clock rules, decided again here for `every`), 0044, 0102, 0111, 0175, 0189 and 0237. ADR 0251 covers the Control layer identity a run calls Ensemblr with.

A repository can ask Ensemblr to run a command on an interval, with no app open, so an unattended dispatcher runs inside Ensemblr alone, on a desktop or on a headless server Environment. Until now the only caller that could create a Workspace and start an AFK root Orchestrator without a person was the Concierge (ADR 0112), which made every such dispatcher depend on the Concierge app.

## Decision

### The declaration

A Project's committed `.ensemblr/settings.toml` may hold automations:

```toml
[automations.factory-dispatch]
every = "15m"
command = "node .ensemblr-factory/engine/cli.mjs dispatch --json"
timeout = "10m"
```

- The table key is the automation's name: ASCII letters, digits and hyphens, 1 to 64 characters. The 64-character cap is ours; the spec set none.
- `every` is an integer followed by `s`, `m` or `h`, and at least `1m`.
- `command` is required and runs through the same shell a run script runs through.
- `timeout` is optional, defaults to `10m` and uses the same grammar as `every`.

`ensemblr-core` parses the block into a pure `Automation` declaration and an interval type with its due rule, as ADR 0044 split a schedule's parsing from its firing. `RepoSettings` gains `automations`, the parser stops sending the key to `unknown`, and `apps/ensemblr/schemas/settings.schema.json` gains it (ADR 0107).

### The run environment

A run gets the Project's Secret rows and Secrets link, as every compute-queue job of the Project does, plus:

| Variable | Value |
| --- | --- |
| `ENSEMBLR_CONTROL_URL` | the Control layer's URL |
| `ENSEMBLR_CONTROL_TOKEN` | a token whose Origin is `automation` (ADR 0251) |
| `ENSEMBLR_PROJECT_ID` | the Project's id |
| `ENSEMBLR_AUTOMATION` | the automation's name |
| `ENSEMBLR_AGENT` | the agent mark (ADR 0237) with a new `<who>`: `automation:<project id>/<name>` |

### Six security rules

A repository's settings file is edited by agents, so a declaration runs nothing by itself. Each rule gets a test named after it.

1. **Off until the user turns it on.** A declared automation runs only after the user enables it for that Project on that Environment, from Settings or with `ensemblr automation enable` over the daemon socket. ADR 0237 closes that socket to marked processes, so an agent can't enable one. The Control layer has no op that enables, disables or runs an automation.
2. **A changed command turns itself off.** Enabling records the SHA-256 fingerprint of `command`. When the checkout's `command` no longer matches, the automation is off, and shows why, until the user enables it again. A change to `every` or `timeout` keeps it on.
3. **Only merged settings run.** The declaration is read from the automation checkout at the Base branch's remote tip, never from the user's checkout or a Workspace's. An agent's unmerged edit to `.ensemblr/settings.toml` changes nothing. The checkout's `[infisical]` block is trusted as a worktree's is (ADR 0175).
4. **The Origin is scoped to its Project.** An op that reaches another Project's Workspace or Project answers `denied-scope`.
5. **The job carries the agent mark.** The run and everything it starts carry `ENSEMBLR_AGENT`, so the `ensemblr` CLI and both daemon sockets refuse it, and it reaches Ensemblr only through the Control layer.
6. **Run now runs only an enabled, unchanged automation.** "Run now" on an automation that is off, or whose command changed, is refused with the reason and the enable command.

### Six decisions

1. **The automation checkout is one detached git worktree per Project, of the Project's own clone.** It lives at `<data dir>/automations/<project id>/checkout`, never in the user's checkout or a Workspace's worktree, and is not a second clone. The Base branch comes from the resolution `SourceRequest::DefaultBranch` uses. The daemon fetches and moves the checkout to the Base branch's remote tip only between runs, never while one is queued or running, so a run always executes the revision its declaration was read from.

2. **An interval-only engine in `ensemblr-daemon`, with the pure rule in `ensemblr-core`.** Ensemblr has one trigger kind, and extracting a shared clock crate would move Concierge onto it. This re-decides ADR 0021 for `every`:
   - An automation is due when `every` has passed since it last fired.
   - However many ticks were missed while the daemon was down or the Machine slept, one run fires at start or wake, with the cause `catch-up`. Concretely, a run is a catch-up when at least two intervals have passed since the last fired time.
   - A clock that went back fires nothing and moves the last fired time back to now.
   - A due tick while one of the Project's runs is queued or running is skipped and logged. A skipped tick counts as consumed: the last fired time moves to now, so the skip is logged once and not on every pass.
   - One run per Project at a time, across all its automations. "Run now" in that state is refused with the reason.

   The cause of a run is `interval`, `catch-up` or `run-now`. "Last fired" is the word for the time, since Checkpoint is taken.

3. **On/off state lives in the machine-local store.** It sits beside `infisical_approved`, keyed by (Project id, automation name), and holds the command's fingerprint and the enable time. It follows ADR 0189: state belongs to one Environment. Run history and the last fired time live there too, and the last fired time is written in the same transaction as the run record, as ADR 0021 does.

4. **The compute queue's owner becomes `JobOwner::{Workspace(WorkspaceId), Automation { project, automation }}`.** Round-robin takes one lane per owner, and an automation's lane is its Project. Each run is a job labelled `automation <project>/<name>`, holds a slot like any heavy command, and runs with the checkout as its working directory. Its log is `<data dir>/automations/<project id>/runs/<run id>.log`, outside any worktree. The redactor is Project-level: the shared secrets plus the Project's Secret rows and Secrets link. At `timeout` the queue cancels the job as it cancels any job: SIGTERM, then the kill after the queue's grace.

5. **Retention is the last 50 runs per automation**, records and logs. The oldest go when a run is recorded.

6. **A failed fetch records a failed run and runs nothing.** The run names the fetch error, counts as fired, and the automation's state is `failing` until a run succeeds.

The states the app shows are off, on, changed and failing, with the next due time and the latest run. Settings lists the automations the checkout declares for the Environment it is editing, with the command shown in full beside the enable switch.

### No Concierge dependency

`apps/ensemblr/` never depends on a `concierge-*` crate, and `just boundaries` fails on one (ADR 0102). Concierge's engine (`concierge-daemon`'s `automation/` module and `concierge-core`'s `automation.rs`) is Apache-2.0, so it is a reference to read, and Ensemblr's engine is written again from its rules. Concierge's Automation is a saved Task definition; Ensemblr's is a command in a settings file. The glossary keeps the two words apart, and the two never meet in one crate.

## Considered options

- **Extract the clock and last-fired mechanism into a shared crate** and move Concierge onto it. It avoids two engines, but it touches a sibling app for a trigger kind Ensemblr has one of.
- **A second clone for the automation checkout.** It would cost a clone's disk and a second fetch. A detached worktree shares the Project's objects.
- **On/off state in `config.json`.** A file the user edits by hand is easier to change by accident, and it would not hold the fingerprint safely.
- **Run in the Project's checkout or the Base branch's worktree.** A run could then see an agent's unmerged edit, which rule 3 forbids.

## Consequences

- A Project's declared automation does nothing until a person enables it on that Environment, and stops when its command changes.
- The compute queue's job owner is no longer always a Workspace. The queue's wire view of a job, its panel and its log path change with it. A later change to the queue's wire is the engine builders' to list.
- The protocol additions are listed below. `PROTOCOL_VERSION` stays 77, the one raise for the whole phase. ADR 0251 lists the ones that belong to the Origin.
  - `Request::Automation(AutomationRequest)` with `list`, `refresh`, `enable`, `disable`, `run_now` and `logs`. The answers are `Response::Automation(AutomationResponse)` (`listed`, `enabled`, `disabled`, `started`, `log`) and the refusals `Failure::Automation(AutomationFailure)` (`unknown`, `no_checkout`, `command_changed`, `off`, `changed`, `busy`, `unknown_run`, `store_failed`). They ride the socket only: the Control layer has no op that enables, disables or runs an automation.
  - `enable` carries the command the user was shown. The daemon refuses with `command_changed` when the checkout declares another one now, so nobody enables a command they didn't see. `ensemblr automation enable` prints the command first.
  - `Update::Automation(AutomationUpdate::Changed(AutomationList))`, pushed to summaries subscriptions whenever a Project's automations change, and `WorkspacesEvent::AutomationsChanged` in the client.
  - `AutomationView` holds the name, command, `every`, `timeout`, state (`off`, `on`, `changed`, `failing`), enable time, last fired, next due and latest run. `AutomationRunView` holds the id, cause, outcome (`queued`, `running`, `succeeded`, `failed`, `timed_out`, `cancelled`, `fetch_failed`), times, exit code and reason.
  - `JobView.workspace` becomes `JobView.owner: JobOwner` (`workspace`, or `automation` with its Project and name). `JobView.log` is an absolute path for an automation's run.
- The daemon gains a scheduler that fires with no app open. ADR 0238 covers Linear's timers only and is unchanged.

## Limits

- A run's log is kept for the last 50 runs only.
- The 64-character name cap and the two-interval catch-up threshold are our choices, logged in `docs/plan/ensemblr/ASSUMPTIONS.md`.
