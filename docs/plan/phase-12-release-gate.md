# Phase 12: Release gate for Linux and macOS

- Linear: [THE-247](https://linear.app/theswisscheese/issue/THE-247)
- Milestone: M3 Linux release
- Depends on: [phase 6](phase-06-linux-sandbox.md),
  [phase 8](phase-08-linux-quick-panel.md),
  [phase 9](phase-09-automations.md), [phase 10](phase-10-linux-grants.md),
  [phase 11](phase-11-linux-packaging.md), and the macOS phases
  [13](phase-13-macos-daemon.md), [15](phase-15-macos-ui.md),
  [16](phase-16-macos-signing.md) and [17](phase-17-macos-grants.md)
- ADRs: all

## Goal

Prove Concierge works on the Linux desktops and distributions and the macOS
versions we support, before the first release.

This gate used to sit between Linux and macOS. macOS now runs the same GPUI
app as Linux (ADR 0063), so running the whole gate on Linux and then again
on macOS would test the same app twice. It runs once, at the end, for both
platforms.

Passing it publishes nothing. The first release waits for the Sync server
work (phases 18 to 21) and a QA pass. Before `just release`, run the
automated checks below again on the commit that gets released.

## Work

- Test matrix for Linux: KDE Plasma 6, GNOME 48+, Hyprland, Sway and COSMIC,
  on NixOS, Fedora and Ubuntu 24.04.
- Test matrix for macOS: macOS 14 and macOS 26 or later, on Apple silicon,
  from the signed and notarized DMG (phase 16).
- Record each row's result in the tables below.
- The sandbox escape suite runs green on every pull request, with bubblewrap
  on Linux and Seatbelt on macOS. CI compiles nothing (ADR 0019), so this is
  `just signoff` and `just mac-signoff`: both run the suite with
  `CONCIERGE_REQUIRE_SANDBOX=1` and post the result to the pull request.
- A scheduled job runs the live smoke test and the fixture checks against
  the newest `claude` release on both platforms, so protocol drift shows up
  before users hit it. GitHub's runners can't run it: it needs a signed-in
  `claude`, and Concierge never holds Claude credentials (ADR 0001). Where
  it runs instead needs an ADR.
- A one-week soak on each platform with Automations firing, watching memory,
  open file handles and database size.
- Crash recovery: `kill -9` the UI, the daemon and a `claude` child, and
  check what comes back. On macOS, check that launchd brings the daemon
  back.
- At least 80% line coverage on `concierge-core`, `concierge-harness`,
  `concierge-claude`, `concierge-store` and `concierge-sandbox`, each from
  its own tests. `just coverage` measures it.
- Two weeks of daily use by us on both platforms, then a bug bash.
- User docs: install on Linux and on macOS, the Claude Code prerequisite
  (the welcome screen from
  [THE-268](https://linear.app/theswisscheese/issue/THE-268) covers it in
  the app), and what each Access level and Grant allows.

## Done when

- Every Linux and macOS matrix row passes, or has a known limitation the
  ADRs already accept: the Quick panel is a window on GNOME, and COSMIC and
  wlroots have no hotkey portal.
- The Concierge project in Linear has no open Urgent or High bugs.

## Test matrix

A row passes when a person has used the app on it. No row has been tried
yet. The automated checks under Results ran on NixOS in a KDE Plasma 6
session and on macOS 27, and they don't count as a row.

| Desktop | NixOS | Fedora | Ubuntu 24.04 |
| --- | --- | --- | --- |
| KDE Plasma 6 | | | |
| GNOME 48+ | | | |
| Hyprland | | | |
| Sway | | | |
| COSMIC | | | |

From the signed and notarized DMG:

| macOS | Apple silicon |
| --- | --- |
| 15 | |
| 26 or later | |

## Results

### 2026-10-13: the automated checks

Run from `master` at `8f0ef54` plus this phase's `just coverage`, on the
developer's NixOS machine and on the Mac at `CONCIERGE_MAC_HOST` (macOS
27.0.1, Apple silicon). Nothing was published.

| Check | Linux | macOS |
| --- | --- | --- |
| `just check`, `CONCIERGE_REQUIRE_SANDBOX=1` | Pass: 2729 tests, the escape suite under bubblewrap | Pass: 2554 tests, the escape suite under Seatbelt |
| `just coverage`, lines | core 96.4%, claude 92.5%, store 90.7%, sandbox 90.5% | core 96.4%, claude 92.5%, store 90.7%, sandbox 92.0% |
| `just test-live-claude` | Pass, with Claude Code 2.1.296, the newest release | Not run: over SSH the login keychain is locked, so `claude` says it isn't signed in. It needs a Terminal on the Mac. |
| Packages | `just package` builds. `just appimage-docker` builds the AppImage, and its daemon and CLI start in `ubuntu:24.04` once `libpipewire-0.3-0t64` and `libxcb1` are installed, as on any Ubuntu desktop. | `just bundle` and `just dmg` build, signed ad hoc, and `codesign --verify --deep --strict` passes. |

`just release-check` got through the Mac's preflight: Apple's notary
service takes the API key from Infisical, and the Developer ID from the
`.p12` there signs. The notarized DMG itself wasn't built, since nothing is
being released.

Crash recovery:

- A Task's `claude` killed mid-turn (Linux): the Task fails with "Claude was
  stopped by a signal", and the next message resumes the same Claude Code
  session. Pass.
- The daemon killed mid-turn, under a transient systemd unit with the
  shipped unit's settings (Linux): back in 2.4 s. systemd kills the rest of
  the unit's cgroup, so no `claude` is left over. The database passes
  `PRAGMA integrity_check`, the Task reads idle, and its next message
  resumes the session. Pass. Here and in the case above, the history
  doesn't say the turn was cut off:
  [THE-290](https://linear.app/theswisscheese/issue/THE-290).
- The daemon killed while idle (Linux): back in 2.2 s with the same Task
  list. Pass.
- A client killed mid-turn (Linux): the turn finishes in the daemon, and
  `concierge attach` shows all of it. This stands in for the app, which
  the run didn't start beside the developer's running copy. From its code,
  the app keeps its
  window layout through a kill and loses composer drafts, which ADR 0043
  accepts.
- The daemon killed while idle (macOS): launchd started it again 0.02 s
  later, and the old warm spare's `claude` went with it. Pass.
- The daemon killed mid-turn (macOS): not run, because it needs a Task on
  the Mac. On Linux, a unit that kills only the daemon, as launchd does,
  left the Task's `claude` working with nothing supervising it:
  [THE-288](https://linear.app/theswisscheese/issue/THE-288).

Bugs filed from this run:
[THE-288](https://linear.app/theswisscheese/issue/THE-288) (Medium),
[THE-289](https://linear.app/theswisscheese/issue/THE-289) and
[THE-290](https://linear.app/theswisscheese/issue/THE-290) (Low). The
project had no open Urgent or High bugs.

Still to do: every matrix row by hand, the live smoke test on the Mac, an
ADR for the scheduled job, the soak, the two weeks of daily use and the bug
bash, crash recovery mid-turn on macOS after THE-288, and the user docs.
