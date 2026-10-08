# Phase 9: Automations, Triggers and Runs

- Linear: [THE-244](https://linear.app/theswisscheese/issue/THE-244)
- Milestone: M2 Linux app
- Depends on: [phase 5](phase-05-projects-folders-scratch.md),
  [phase 7](phase-07-linux-main-window.md)
- ADRs: 0003, 0007
- Crates: `concierge-core`, `concierge-daemon`, `concierge-store`,
  `concierge-cli`, `concierge-linux`

## Goal

Users save Automations that start a Run whenever their Trigger fires, whether
or not a UI is open.

## Work

- An Automation is a saved Task definition: prompt, Project, Folders, Access
  level, Approval mode and Grants. Its Home machine is this Machine until
  [phase 18](phase-18-machines-sync.md) adds sync.
- Triggers:
  - schedule: cron expressions, plus a rule for Runs missed while the machine
    slept
  - watched Folder change: inotify through the `notify` crate, debounced
  - local webhook: an HTTP endpoint on localhost with a secret per Automation
  - login or wake: login is the daemon starting in a new user session, and
    wake comes from logind's `PrepareForSleep` signal over D-Bus (`zbus`)
  - terminal command: `concierge run <automation>`
- "Run now" from the UI or the CLI starts a Run without being a Trigger.
- A Run that hits a permission request in Ask mode waits and sends a desktop
  notification.
- Runs go through the same event log as every other Task.
- UI: an Automation list and editor, and Run history for each Automation.

## Done when

- An integration test fires each Trigger kind and checks that a Run starts.
- A schedule survives a daemon restart and a suspend without firing twice.
- A webhook call with the wrong secret is refused.
