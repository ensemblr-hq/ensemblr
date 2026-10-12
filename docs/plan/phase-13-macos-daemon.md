# Phase 13: Daemon on macOS: launchd and Seatbelt

- Linear: [THE-248](https://linear.app/theswisscheese/issue/THE-248)
- Milestone: M4 macOS app
- Depends on: [phase 11](phase-11-linux-packaging.md). The release gate,
  [phase 12](phase-12-linux-release-gate.md), now runs after the macOS
  phases, so this phase can start before it.
- ADRs: 0003, 0004, 0010, 0055
- Crates: `concierge-daemon`, `concierge-sandbox` (macOS module),
  `concierge-claude`, `concierge-store`

## Goal

The same daemon runs on macOS as a launchd agent, with a Seatbelt sandbox for
each Access level, before the macOS UI work in
[phase 15](phase-15-swiftui-app.md) begins.

## Work

- A launchd agent plist for development. The signed one ships with the app in
  [phase 16](phase-16-macos-signing.md).
- Socket and data paths under `~/Library/Application Support/Concierge/`.
  Check the peer with `getpeereid`.
- Seatbelt (`sandbox-exec`) profiles for each level that match the Linux ones,
  starting from `sandbox-runtime`'s macOS profiles. Network goes through the
  same allowlist proxy as on Linux (ADR 0055).
- The trouble spots ADR 0004 names: the CLI reaching the keychain for its own
  login, MCP servers outside the allowed paths, and tools that expect a normal
  home directory.
- Find `claude` from a launchd environment (Homebrew, Nix and npm prefixes).
- The wake Trigger through IOKit power notifications. Folder watching through
  FSEvents, via `notify`.
- A macOS CI job that runs `just check`, including a macOS build of the GPUI
  app crate, so phase 15 starts from a green build. Until a hosted runner has
  Xcode 26 or later, run `just mac-check` against the Mac at `10.24.24.6`.

## Done when

- The sandbox escape suite passes on macOS.
- `concierge-cli` drives the macOS daemon through the same scenarios as
  [phase 4](phase-04-daemon-protocol-client.md).
