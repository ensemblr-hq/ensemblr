# Phase 31: Project automations and the `automation` Origin

- Linear: [PS-424](https://linear.app/soldunov-dev/issue/PS-424), a sub-issue of [TSC-312](https://linear.app/theswisscheese/issue/TSC-312)
- Depends on: [phase 28](phase-28-gitlab.md), [phase 26](phase-26-linear-work-on-issue.md)
- ADRs: 0250, 0251 and 0252, with 0021, 0044, 0102, 0111, 0112, 0121, 0124, 0175, 0180, 0189, 0229, 0237
- Crates: `ensemblr-core`, `ensemblr-protocol`, `ensemblr-control`, `ensemblr-daemon`, `ensemblr-client`, `ensemblr-cli`, `ensemblr-app`
- Protocol: `PROTOCOL_VERSION` 77 to 78 for the Origin (part 2)

## Goal

An unattended dispatcher runs inside Ensemblr alone, on a desktop or a headless server Environment, with no Concierge app.

Today only the Concierge Origin may create a Workspace and start an AFK root Orchestrator, so any such dispatcher needs the Concierge app. After this phase:

- a repository's committed `.ensemblr/settings.toml` declares a command, and the daemon runs it on an interval once the user turns it on;
- each run calls Ensemblr through an `automation` Origin scoped to its Project;
- a message no Concierge Task can take becomes a notification, not a refusal;
- the CLI covers the new parts.

**The consumer** is ensemblr-factory's `dispatch` command (`node .ensemblr-factory/engine/cli.mjs dispatch --json`), from a separate repository. Each tick it reads `ENSEMBLR_CONTROL_URL` and `ENSEMBLR_CONTROL_TOKEN`, lists the Project's Workspaces and their tabs, claims ready tracker items, creates a Workspace per item and starts an AFK root Orchestrator in it. Those Orchestrators reach the user through `messageConcierge`, which is why part 3 matters with no Concierge app. The consumer validates every answer field it reads, so the names in ADR 0251 are fixed. That engine was later dropped for Issue pickup (phase 33), and the factory is now built in (ADR 0284).

## What each part does

### Part 1: Project automations

ADR 0250. Declaration, run environment, six security rules and seven decisions are there; this phase builds them.

- **Declaration.** `[automations.<name>]` with `every`, `command` and `timeout`. The name is ASCII letters, digits and hyphens, 1 to 64 characters. `every` is an integer and `s`, `m` or `h`, at least `1m`. `timeout` defaults to `10m`.
- **Firing.** An interval-only engine in `ensemblr-daemon`, with the interval type and the due rule pure in `ensemblr-core`. Missed ticks fire once at start or wake with the cause `catch-up` (at least two intervals since the last fired time). A clock that went back fires nothing and moves the last fired time back. A due tick while one of the Project's runs is queued or running is skipped and logged, and counts as consumed. One run per Project at a time.
- **Running.** A compute-queue job owned by the Project (`JobOwner::Automation`), labelled `automation <project>/<name>`, with the automation checkout as its working directory. The checkout is a detached worktree of the Project's clone under `<data dir>/automations/<project id>/checkout`, fetched and moved to the Base branch's remote tip only between runs.
- **State.** On/off, fingerprint, enable time, run history and the last fired time live in the machine-local store beside `infisical_approved`, keyed by (Project id, automation name). The last fired time is written in the same transaction as the run record. The last 50 runs of each automation are kept, with their logs at `<data dir>/automations/<project id>/runs/<run id>.log`.
- **A failed fetch** (an interval firing or Run now) records a failed run naming only the git operation, the branch and the exit status, never git's output or the remote, runs nothing, counts as fired, and leaves the state `failing`, kept in the store, until a run succeeds; turning the automation off and on again doesn't clear it. A Project with automations on and no verified settings retries its fetch at most every five minutes by the daemon's monotonic clock, writes nothing to the store when that fails and shows the fetch error; it checks under the gate that the Project still exists and still has an approval.
- **Concurrency.** The Project's gate serializes a fetch, a run's admission, a skipped tick's write, disable, enable and a Project's removal. A tick only chooses what to try: whatever writes decides again under the gate, from the last-fired time and the interval as they are then. A run builds its environment outside the gate, racing its cancellation; under the gate it re-checks the approval and starts its process, together, so a disable lands before (nothing starts) or after (the run had started), and cancels a job that has no process yet. Removal checks, tears the automation down and checks again: the first check refuses a removal that is already known to fail, before anything is cancelled; then it takes the gate, cancels the Project's job and waits for its end, refusing the removal if the end isn't confirmed; then it takes the Project's lock and checks again, a Workspace created meanwhile included. Only the second check can refuse after a run was cancelled, and a creation that finishes after the removal won is refused and rolled back. Rows, files and the gate go only once the Project is out of the records, and a refresh or enable that waited finds it gone. The engine ticks once as it starts and sleeps while no automation is on.
- **Settings.** Declarations, the run's environment and the next Base branch come from the settings blob at the verified revision (kept in the store), never from a working tree; a symbolic link there, or bytes that aren't UTF-8, is a failed fetch. The settings and the approvals they invalidate are committed in one transaction before they are cached.
- **App.** Settings lists the automations the checkout declares for the Environment being edited, with the command in full beside the enable switch. Each Project's automation list shows the state (off, on, changed, failing), the next due time and the latest run, with a Run now button that is disabled, with the reason, while the automation is off or changed or its Project has a run going. Every word comes from the catalogues in all eleven languages (ADR 0212).

| Crate | Change |
| --- | --- |
| `ensemblr-core` | `RepoSettings.automations`, its parser and diagnostics, the pure interval type and due rule |
| `apps/ensemblr/schemas/settings.schema.json` | `automations` (ADR 0107) |
| `ensemblr-daemon` | the engine, the automation checkout and its fetch, the on/off store (a new `LOCAL_V*` migration), `compute_queue.rs` owner, `agent_mark.rs` (the `automation:` mark), `terminals/env.rs` and `integrations/secrets/` (a Project-level environment and redactor) |
| `ensemblr-protocol`, `ensemblr-client` | requests and updates for listing, enabling, disabling, Run now and logs; the queue's job owner |
| `ensemblr-app` | the Settings rows, the Project's list, Run now |
| `ensemblr-control` | `assets/plugin/skills/ensemblr/references/settings-toml.md` documents `[automations.*]` |

### Part 2: The `automation` Origin

ADR 0251. The Origin, its token, the five ops, Project scope, `createWorkspace.source`, `listTabs`' `status`, `firstPrompt` and `omittedOpenTabs`, `startConversation`'s extra flags and `Lineage.automation`. `PROTOCOL_VERSION` goes from 76 to 77.

| Place | Change |
| --- | --- |
| `ensemblr-control/src/origin.rs` | `OriginKind::Automation { project, automation, run }`, `workspace: None`, a `Tree` of its own |
| `ensemblr-control/src/registry.rs` | `mint_automation`, `release_automation` |
| `ensemblr-control/src/policy.rs`, `audience.rs` | the five ops and nothing else; the AFK treatment |
| `ensemblr-control/src/args/` | `CreateWorkspace.source`, the optional `projectId` |
| `ensemblr-daemon/src/control/dispatch/scope.rs`, `linked.rs` | Project scope |
| `ensemblr-daemon/src/control/ops/` | the answer fields; one Linear resolution function |
| `ensemblr-protocol` | `ResolveLinearIssue`, `LinearIssueResolved`, `Lineage.automation` |

### Part 3: `messageConcierge` with no Concierge

ADR 0252, written by the builder of this part. A message the Bridge can't hand to a selected Concierge Task becomes a persisted notification, with a needs-you mark on the sender's Workspace card. The answer adds `delivered: "concierge" | "notification"`. Limits stay at 10 per Session and 3 a minute, and a full mailbox still answers `denied-rate`. The `automation` Origin gets no access to the op.

### Part 4: CLI additions

All in `apps/ensemblr/crates/ensemblr-cli/src/`:

- `ensemblr automation list|enable|disable|run-now|log`. `enable` shows the command it is about to enable and records its fingerprint. `log` prints the latest run's log or a named run's.
- `ensemblr session open --afk` and `--plan`, which set the mode before the first turn starts. The two flags conflict.
- `ensemblr workspace create --linear <IDENTIFIER>`, resolving the identifier across connected Linear accounts as ADR 0229 does (none or two is a refusal). It conflicts with `--branch`, `--pr` and the forge issue flag.

## Work

What was built, in the order it was built:

1. ADRs 0250 and 0251 and this file, the glossary and the skill reference.
2. `ensemblr-core`: the declaration, the interval rule, the fingerprint and the schema, pure and test-first.
3. The `automation` Origin and its op changes, the token registry's mint and revoke, the shared Linear identifier resolver, and protocol 78.
4. Part 3 and ADR 0252: the `messageConcierge` sink end to end, and `session open --afk|--plan`.
5. The daemon's `automation` module: the engine, the automation checkout, the on/off store, the compute-queue owner, the agent mark, the run environment and the Project's redactor, and the socket's requests.
6. The CLI's `automation` commands and `workspace create --linear`.
7. The app: Settings rows, the Project's list with Run now and its run log.
8. Review rounds: the Project gate now serializes admission, a run's final check and spawn, disable and removal; the schema is one migration; a failed fetch's error holds no git output.

## Test strategy

Each security rule has a test named after it.

**Part 1**
- Parsing: valid blocks; `every` under `1m`; bad units; a missing `command`; a name over 64 characters or with other characters; the default `timeout`.
- The interval rule with a driven clock: due, not due, one catch-up after a long gap, clock back, skip while the last run is still going, a skipped tick counted as consumed.
- Two automations of one Project due at once: one runs, the other skips. A merged change landing mid-run leaves the running revision untouched and is read at the next run.
- Security rules 1 to 3 and 6, end to end against the daemon with a fake remote: an agent's edit in a Workspace never runs, and a merged change of `command` turns the automation off.
- A run gets the four variables and the mark, its log has secrets redacted, and `timeout` kills it.
- A failed fetch records a failed run and runs nothing, for an interval firing and for Run now alike. Retention keeps 50 by recording order and never deletes a queued or running run.
- The review's races, driven through the gate and the clock: a tick that waited behind a Run now doesn't repeat it, a refused start doesn't consume the next automation's tick, disable and a Project's removal wait for the gate, a reverted command stays changed, a run turned off while it waited never starts, the token goes when the leader exits, and a long-running job's result survives the queue pruning it.

**Part 2**
- `ensemblr-control/tests/policy_matrix.rs`: every op for the new Origin. The five are allowed, every other answers `denied-permission`, `setWorkspaceStatus` and `messageConcierge` included.
- `conformance.rs`: the new args and answer fields.
- The daemon's control tests: cross-Project `denied-scope`; a token refused after its run ends; `listTabs`' `status` for every Origin; `firstPrompt` present, redacted and cut to 500 characters for the `automation` Origin and absent for every other; a secret that spans character 500 of the first message shown only as its redaction, with no prefix of it left; `omittedOpenTabs` counting the open tabs left out when a Workspace's open tabs exceed the 32,000-character budget, and an explicit `0` when they fit.

**Part 3**
- Delivery to a selected Task answers `"concierge"` with no notification.
- A polling Concierge with no selected Task answers `"notification"`, kept.
- No Concierge connected answers `"notification"`, kept, shown to an app that connects afterwards and cleared when opened.
- No acknowledgement within the wait answers `"notification"`.
- The limits hold, and `Refused::Full` still answers `denied-rate`.
- A terminal Origin's message with no Concierge connected answers `"notification"`, as a Session's does.

**Part 4**
- In `ensemblr-cli/tests/` (`cli.rs`, `headless.rs`): each subcommand against a headless daemon; `--afk` in effect on the first turn; `--linear` with zero, one and two matching accounts.

## Done when

- `just check` passes and the signoff is posted.
- With the consumer's block on a scratch repository's Base branch and the automation enabled, a headless daemon with no app runs it every interval. From the run, `listWorkspaces`, `createWorkspace` with each `source` kind, `listTabs` and `startConversation` with `afkMode: true` answer with the fields in ADR 0251, and the Orchestrator it started reaches the user through `messageConcierge` with no Concierge app running.
- Each security rule has a passing test.
- The PROGRESS log and the ASSUMPTIONS entries are current, and the Linear issue holds the same content as this file.

## Risks

- **A wire change the consumer already depends on.** The consumer is coded against ADR 0251's names. A clash found while building is reported, not renamed.
- **The compute queue's owner touches several surfaces.** The job view, the panel, round-robin, logs and redaction all key on a Workspace today. W3 owns the change and lists the protocol additions.
- **Two engines.** Ensemblr's interval engine and Concierge's trigger engine now exist side by side. The cost is accepted in ADR 0250 to keep Concierge untouched.
