# Phase 12: Linux release gate

- Linear: [THE-247](https://linear.app/theswisscheese/issue/THE-247)
- Milestone: M3 Linux release
- Depends on: [phase 6](phase-06-linux-sandbox.md),
  [phase 8](phase-08-linux-quick-panel.md),
  [phase 9](phase-09-automations.md), [phase 10](phase-10-linux-grants.md),
  [phase 11](phase-11-linux-packaging.md)
- ADRs: all

## Goal

Prove the Linux version works on the desktops and distributions we support
before any Swift work starts. The whole macOS track waits on this phase.

## Work

- Test matrix: KDE Plasma 6, GNOME 48+, Hyprland, Sway and COSMIC, on NixOS,
  Fedora and Ubuntu 24.04. Record each row's result in the table below.
- The sandbox escape suite runs green in CI on every pull request.
- A scheduled CI job runs the live smoke test and the fixture checks against
  the newest `claude` release, so protocol drift shows up before users hit it.
- A one-week soak with Automations firing, watching memory, open file handles
  and database size.
- Crash recovery: `kill -9` the UI, the daemon and a `claude` child, and check
  what comes back.
- At least 80% test coverage on `concierge-core`, `concierge-claude`,
  `concierge-store` and `concierge-sandbox`.
- Two weeks of daily use by us, then a bug bash.
- User docs: install, the Claude Code prerequisite (the setup screen checks
  it and signs in, ADR 0050), and what each Access level and Grant allows.

## Done when

- Every matrix row passes, or has a known limitation the ADRs already accept:
  the Quick panel is a window on GNOME, and COSMIC and wlroots have no hotkey
  portal.
- The Concierge project in Linear has no open Urgent or High bugs.

## Test matrix

| Desktop | NixOS | Fedora | Ubuntu 24.04 |
| --- | --- | --- | --- |
| KDE Plasma 6 | | | |
| GNOME 48+ | | | |
| Hyprland | | | |
| Sway | | | |
| COSMIC | | | |
