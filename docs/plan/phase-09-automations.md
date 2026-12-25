# Phase 9: Automations, Triggers and Runs

- Linear: [THE-244](https://linear.app/theswisscheese/issue/THE-244)
- Milestone: M2 Linux app
- Depends on: [phase 5](phase-05-projects-folders-scratch.md),
  [phase 7](phase-07-linux-main-window.md)
- ADRs: 0003, 0007, 0021, 0034
- Crates: `concierge-core`, `concierge-daemon`, `concierge-store`,
  `concierge-cli`, `concierge-linux`

## Goal

Users save Automations that start a Run whenever their Trigger fires, whether
or not a UI is open.

## Work

- An Automation is a saved Task definition: prompt, Project, Folders, Access
  level, Approval mode and Grants. Its Home machine is this Machine until
  [phase 18](phase-18-machines-sync.md) adds sync.
- Triggers, all fired by one trigger engine in the daemon (ADR 0021):
  - schedule: five-field cron expressions in local time. A checkpoint per
    schedule in the store's meta, written with the Run, means everything
    missed while the daemon was stopped or the machine slept starts one Run,
    and a clock that goes back starts none. Saving a schedule resets it.
  - watched Folder change: recursive inotify through the `notify` crate,
    debounced (2 s quiet, 30 s at most). The daemon's own files don't count.
  - local webhook: `POST /hooks/<automation>` on 127.0.0.1 with a bearer
    secret per Automation. Requests with `Origin` or a foreign `Host` are
    refused, and the body never reaches the prompt.
  - login or wake: login is the daemon starting in a new login (boot id and
    logind's user timestamp), and wake comes from logind's `PrepareForSleep`
    signal over D-Bus (`zbus`), once per 30 s
  - terminal command: `concierge run <slug>`, by the Automation's slug (ADR 0045)
- A Trigger that fires while the previous Run is still at work starts
  nothing. "Run now" and the terminal command always start.
- The list shows whether each Trigger is armed, its problem (a Folder that
  isn't there, a webhook port that is taken) and a schedule's next run, as
  the trigger engine knows them.
- "Run now" from the UI or the CLI starts a Run without being a Trigger.
- The user can disable an Automation from its page, the sidebar or
  `concierge automation disable`. Its Trigger then starts nothing until it's
  enabled again, a schedule doesn't catch up on what it missed meanwhile,
  and "Run now" still starts it (ADR 0034).
- A Run that hits a permission request in Ask mode waits and sends a desktop
  notification.
- Runs go through the same event log as every other Task.
- UI: an Automation list and editor, and Run history for each Automation.
  A Run stays in the history after its Task is deleted, as "Task deleted"
  with its trigger, time and outcome, and opens nothing (ADR 0047).
  The sidebar's Automations have a right-click menu (Rename, Disable or
  Enable, Move to Project, Delete), name their Project, and keep the order
  the user drags them into (ADR 0034).

## Done when

- An integration test fires each Trigger kind and checks that a Run starts
  (`crates/concierge-daemon/tests/it/triggers.rs`, with a test clock, login
  token and power events).
- A schedule survives a daemon restart and a suspend without firing twice.
  Tested with a test clock and power events; a real suspend and a real
  logind login still need checking on a machine.
- A webhook call with the wrong secret is refused.
