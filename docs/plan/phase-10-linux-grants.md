# Phase 10: Grants on Linux: Browser control and Computer use

- Linear: [THE-246](https://linear.app/theswisscheese/issue/THE-246)
- Milestone: M2 Linux app
- Depends on: [phase 6](phase-06-linux-sandbox.md),
  [phase 7](phase-07-linux-main-window.md)
- ADRs: 0004, 0008
- Crates: `concierge-daemon` (or a new crate for the Computer use MCP
  server), `concierge-linux`

## Goal

A Task can hold Browser control or Computer use when its Access level allows
it, with the consent prompt, overlay and kill switch that ADR 0008 requires.

## Work

- Enforce the floors from `concierge-core`: Browser control needs Folder
  access, Computer use needs Full access.
- Browser control starts `claude` with `--chrome` while the Grant is on.
  Chrome's per-site permissions stay in force.
- Computer use is the daemon's own MCP server, with tools for screenshots,
  pointer movement, clicks and typing. It is attached with `--mcp-config` only
  to Tasks that hold the Grant. Decide whether it lives inside the daemon
  crate or in a new crate; ADR 0008 only says the daemon provides it.
- Linux backend: the xdg-desktop-portal ScreenCast and RemoteDesktop portals
  through `ashpd`, with input over libei (for example the `reis` crate). The
  compositor shows its own consent dialog.
- Concierge asks for consent each time a Task starts using Computer use and
  shows an overlay (a layer-shell surface) the whole time. If no UI is running
  to show the overlay, Computer use refuses to start.
- A kill-switch hotkey that the daemon enforces. It closes the portal session
  and stops the MCP server, whatever Claude is doing.
- On a desktop without these portals, the Grant shows as unavailable and says
  why.

## Done when

- On KDE Plasma and GNOME, Claude opens an app, clicks and types in it, and
  the kill switch stops it mid-action.
- A Task below the floor can't switch either Grant on, through the UI or the
  protocol.
