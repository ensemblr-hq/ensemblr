# Phase 18: Machines: Pairing and peer-to-peer sync

- Linear: [THE-250](https://linear.app/theswisscheese/issue/THE-250)
- Milestone: M5 Machines sync
- Depends on: [phase 12](phase-12-linux-release-gate.md). The Mac and Linux
  check also needs [phase 16](phase-16-macos-signing.md).
- ADRs: 0006, 0007, 0009
- Crates: `concierge-daemon`, `concierge-store`, `concierge-core`, possibly a
  new sync crate

## Goal

A user's Machines pair once, then keep Projects, Instructions, Memory,
Automations and Task history in sync directly over the LAN or Tailscale. No
server sits in between.

## Work

- Pairing: a one-time key exchange that the user confirms on both Machines.
  Record the transport and encryption choice in a new ADR.
- Find paired Machines on the LAN (mDNS) and by Tailscale address.
- Replicate the event log from [phase 3](phase-03-task-history-store.md).
  Events from different Machines never conflict.
- Instructions and Memory files: try a 3-way merge first. When the same lines
  changed on both sides, the newer version wins, the other is saved as
  `CLAUDE.conflict-<machine>.md`, and the Project shows a badge.
- Each Project maps its Folders to a local path per Machine.
- Tasks from another Machine open read-only. "Continue here" copies the Claude
  Code session over and resumes it locally. Claude Code files sessions and
  auto-memory under a path derived from the working directory, and the
  Project directory path differs between Machines, so the copy has to account
  for that.
- Automations run only on their Home machine. Another Machine can ask the Home
  machine to run one now over the peer link.

## Done when

- Two Linux Machines pair, sync a Project with its Memory, resolve a
  conflicting Instructions edit as described above, and continue a Task on the
  other Machine.
- The same checks pass between a Mac and a Linux Machine.
