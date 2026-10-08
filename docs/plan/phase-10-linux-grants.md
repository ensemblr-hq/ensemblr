# Phase 10: Grants on Linux: Browser control and Computer use

- Linear: [THE-246](https://linear.app/theswisscheese/issue/THE-246)
- Milestone: M2 Linux app
- Depends on: [phase 6](phase-06-linux-sandbox.md),
  [phase 7](phase-07-linux-main-window.md)
- ADRs: 0004, 0008, [0022](../adr/0022-computer-use-has-its-own-crate-and-the-daemon-holds-its-sessions.md)
- Crates: `concierge-daemon`, `concierge-computer-use` (new), `concierge-linux`

## Goal

A Task can hold Browser control or Computer use when its Access level allows
it, with the consent prompt, overlay and kill switch that ADR 0008 requires.

## Work

- Enforce the floors from `concierge-core`: Browser control needs Folder
  access, Computer use needs Full access.
- Browser control starts `claude` with `--chrome` while the Grant is on, and
  with `--no-chrome` otherwise so a user's default can't grant it.
  Chrome's per-site permissions stay in force. The Folder access network
  allowlist gains `bridge.claudeusercontent.com` while the Grant is on.
- Computer use is an MCP server with tools for screenshots, pointer movement,
  clicks and typing. It is attached with `--mcp-config` only to Tasks that
  hold the Grant. ADR 0022 puts it in its own crate, `concierge-computer-use`:
  a library the daemon links, and a small binary, `concierge-computer-use-mcp`,
  that `claude` starts over stdio and that forwards every call to the daemon
  over a private Unix socket.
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

## Hand-offs

1. Grant plumbing below the UI, Browser control and ADR 0022. Done:
   `Task::with_grant` / `without_grant`; `grants` on `TaskInfo`, `CreateTask`
   and `AccessChanged`; `SetGrant`, `CheckGrants` and
   `FailureKind::GrantNeedsHigherAccess`; the daemon's one place that builds an
   `Access` from wire data (`crates/concierge-daemon/src/grants.rs`);
   `SpawnSettings::chrome`; `Reach::with_grants`; the client and CLI
   (`--grant`, `concierge grant`, `concierge grants`).
2. The `concierge-computer-use` crate: tools, MCP server, `Backend` trait, the
   daemon's broker and the Unix socket. Done: the tools `screenshot`,
   `pointer_move`, `click`, `type_text` and `key`; the MCP server and the
   `concierge-computer-use-mcp` binary, which forwards every call to the
   daemon over `computer-use.sock` with a per-launch token; the `Backend`,
   `BackendSession` and `KillSwitch` traits and their fakes;
   `SpawnSettings::mcp_configs`; the daemon's broker
   (`crates/concierge-daemon/src/computer_use/`). The broker asks for consent
   once per turn, refuses when no UI hosts the overlay, and arms the kill
   switch and waits for `OverlayShown` before it starts a session. The turn
   ending, `StopComputerUse`, the kill switch or the last host leaving ends
   it. On the wire: `SubscribeComputerUse`, `AnswerComputerUseConsent`,
   `OverlayShown` and `StopComputerUse`; in the CLI, `concierge computer-use
   stop`. The Linux backend and kill switch are placeholders that refuse, so
   Computer use fails closed until step 3.
3. The portal backend, consent, the overlay protocol and the kill switch.
   Replaces the placeholder in `computer_use()` in
   `crates/concierge-daemon/src/grants.rs`, which reports Computer use as
   unavailable.
4. The Linux UI: Access level and Grant pickers, the consent prompt and the
   overlay.

## Done when

- On KDE Plasma and GNOME, Claude opens an app, clicks and types in it, and
  the kill switch stops it mid-action.
- A Task below the floor can't switch either Grant on, through the UI or the
  protocol.
