# Implementation plan

How Concierge gets built, phase by phase. Each phase is one issue in the
[Concierge project](https://linear.app/theswisscheese/project/concierge-44d5ee64de74)
in Linear and one file in this directory, with the same content. When a
phase's scope changes, update its file and its issue together.

Linux comes first. macOS runs the same GPUI app as Linux (ADR 0063), so
there is no separate Swift UI and phase 14, the UniFFI bridge, is canceled.
The macOS half of the daemon (phase 13) starts once the
Linux packaging (phase 11) is done. The release gate, phase 12, runs once for
both platforms, after the macOS phases. Passing it publishes nothing: the
first release waits for phases 18 to 21 and a QA pass, and the gate's
automated checks run again on the commit that gets released.
Machines sync (phases 18 and 19) comes after the gate. Since 2026-10-13 it
goes through a Sync server the user runs instead of peer to peer (ADR 0065).
Phases 20 and 21, Published copies and Collaborators, build on it.

The phases build on the ADRs in `docs/adr/` and use the terms in
`GLOSSARY.md`. A phase that needs a new decision says so; write it up as a new
numbered ADR before the code that depends on it.

## Phases

| # | Phase | Linear | Milestone | Depends on |
| --- | --- | --- | --- | --- |
| 1 | [Domain model and Linux CI](phase-01-domain-model-and-ci.md) | [THE-236](https://linear.app/theswisscheese/issue/THE-236) | M1 Daemon core | |
| 2 | [Claude driver over stream-json](phase-02-claude-driver.md) | [THE-237](https://linear.app/theswisscheese/issue/THE-237) | M1 Daemon core | 1 |
| 3 | [Task history store](phase-03-task-history-store.md) | [THE-238](https://linear.app/theswisscheese/issue/THE-238) | M1 Daemon core | 1 |
| 4 | [Daemon, wire protocol, client and CLI](phase-04-daemon-protocol-client.md) | [THE-239](https://linear.app/theswisscheese/issue/THE-239) | M1 Daemon core | 2, 3 |
| 5 | [Projects, Folders, Scratch and Outputs](phase-05-projects-folders-scratch.md) | [THE-240](https://linear.app/theswisscheese/issue/THE-240) | M1 Daemon core | 4 |
| 6 | [Access levels and the Linux sandbox](phase-06-linux-sandbox.md) | [THE-242](https://linear.app/theswisscheese/issue/THE-242) | M1 Daemon core | 5 |
| 7 | [Linux UI: tray and Main window](phase-07-linux-main-window.md) | [THE-241](https://linear.app/theswisscheese/issue/THE-241) | M2 Linux app | 4 |
| 8 | [Linux Quick panel and global hotkey](phase-08-linux-quick-panel.md) | [THE-243](https://linear.app/theswisscheese/issue/THE-243) | M2 Linux app | 7 |
| 9 | [Automations, Triggers and Runs](phase-09-automations.md) | [THE-244](https://linear.app/theswisscheese/issue/THE-244) | M2 Linux app | 5, 7 |
| 10 | [Grants on Linux](phase-10-linux-grants.md) | [THE-246](https://linear.app/theswisscheese/issue/THE-246) | M2 Linux app | 6, 7 |
| 11 | [Linux packaging](phase-11-linux-packaging.md) | [THE-245](https://linear.app/theswisscheese/issue/THE-245) | M3 Linux release | 4, 7 |
| 12 | [Release gate for Linux and macOS](phase-12-release-gate.md) | [THE-247](https://linear.app/theswisscheese/issue/THE-247) | M3 Linux release | 6, 8, 9, 10, 11, 13, 15, 16, 17 |
| 13 | [Daemon on macOS](phase-13-macos-daemon.md) | [THE-248](https://linear.app/theswisscheese/issue/THE-248) | M4 macOS app | 11 |
| 14 | [UniFFI bridge for Swift](phase-14-uniffi-bridge.md) (canceled, ADR 0063) | [THE-249](https://linear.app/theswisscheese/issue/THE-249) | M4 macOS app | |
| 15 | [macOS UI: the GPUI app](phase-15-macos-ui.md) | [THE-251](https://linear.app/theswisscheese/issue/THE-251) | M4 macOS app | 13 |
| 16 | [macOS signing, notarization and packaging](phase-16-macos-signing.md) | [THE-252](https://linear.app/theswisscheese/issue/THE-252) | M4 macOS app | 15 |
| 17 | [Grants on macOS](phase-17-macos-grants.md) | [THE-253](https://linear.app/theswisscheese/issue/THE-253) | M4 macOS app | 16 |
| 18 | [Sync server and Accounts](phase-18-machines-sync.md) | [THE-250](https://linear.app/theswisscheese/issue/THE-250) | M6 Machines sync | 12 |
| 19 | [Machines sync through the Sync server](phase-19-sync-through-the-server.md) | [THE-284](https://linear.app/theswisscheese/issue/THE-284) | M6 Machines sync | 18 |
| 20 | [Published copies](phase-20-published-copies.md) | [THE-285](https://linear.app/theswisscheese/issue/THE-285) | M7 Sharing | 19 |
| 21 | [Collaborators](phase-21-collaborators.md) | [THE-286](https://linear.app/theswisscheese/issue/THE-286) | M7 Sharing | 19 |
| 22 | [Install, Sign-in and one Harness is enough](phase-22-install-sign-in-and-one-harness.md) (ADR 0196, 0197) | [TSC-410](https://linear.app/theswisscheese/issue/TSC-410) | M4 macOS app | 15, and Ensemblr's [phase 20](ensemblr/phase-20-install-and-sign-in.md) |

Linear issue numbers follow creation order, not phase order. Phase 7 needs
only phase 4, so the Linux UI can start while phases 5 and 6 are in progress.

```mermaid
flowchart LR
  P1[1 Domain model] --> P2[2 Claude driver]
  P1 --> P3[3 Store]
  P2 --> P4[4 Daemon]
  P3 --> P4
  P4 --> P5[5 Projects]
  P4 --> P7[7 Main window]
  P5 --> P6[6 Linux sandbox]
  P7 --> P8[8 Quick panel]
  P5 --> P9[9 Automations]
  P7 --> P9
  P6 --> P10[10 Linux Grants]
  P7 --> P10
  P4 --> P11[11 Packaging]
  P7 --> P11
  P6 --> P12[12 Release gate]
  P8 --> P12
  P9 --> P12
  P10 --> P12
  P11 --> P12
  P11 --> P13[13 macOS daemon]
  P13 --> P15[15 macOS UI]
  P15 --> P16[16 Signing]
  P16 --> P17[17 macOS Grants]
  P17 --> P12
  P12 --> P18[18 Sync server]
  P18 --> P19[19 Sync]
  P19 --> P20[20 Published copies]
  P19 --> P21[21 Collaborators]
  P15 --> P22[22 Install and Sign-in]
```

## Decisions still to record

These phases need a new ADR before their code lands:

- Phase 10: decided in [ADR 0022](../adr/0022-computer-use-has-its-own-crate-and-the-daemon-holds-its-sessions.md). Computer use gets its own crate, `concierge-computer-use`.
- Phase 16: how updates reach Mac users.
- Phase 18: decided in [ADR 0065](../adr/0065-machines-sync-through-a-sync-server-the-user-runs-and-an-account-replaces-pairing.md). A Sync server the user runs, HTTPS and a WebSocket. ADR 0098 later replaced its plaintext server with end-to-end encryption.
- Phase 19: how the user removes a Task from the server for good, since the log never deletes.
- Phase 21: whether a Task in a Project can have Collaborators, which means sharing the Project's Instructions and Memory.
