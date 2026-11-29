# Phase 18: macOS

- Linear: [TSC-330](https://linear.app/theswisscheese/issue/TSC-330)
- Milestone: M7 Release
- Depends on: [phase 17](phase-17-linux-packaging-and-cutover.md)
- ADRs: 0102, 0106, 0108, 0109, 0116, 0181; Concierge ADRs 0002, 0063, 0067, 0068
- Ensemblr 0.2 ADRs, read for behaviour only: 0028, 0074, 0076
- Crates and files: `ensemblr-daemon`, `ensemblr-secrets`, `ensemblr-app`, `ensemblr-bench`, `justfile`, `packaging/`

macOS isn't designed here. Since phase 7 the app has had a native menu bar driven by the one command table, a title bar lined up with the native traffic lights (Concierge ADR 0063), and snapshots with both Linux and macOS chrome, and every phase since has run `just mac-check`. This phase ports what's platform-specific, ships it, and verifies on the real Mac that the menu bar and the traffic lights behave natively.

The Mac is reachable over SSH at `10.24.24.6`. `just mac-check` rsyncs the checkout there (`CONCIERGE_MAC_HOST`, with Nix and Xcode) and runs `just check`. Ensemblr v1 runs without a sandbox (ADR 0109), so it doesn't need Seatbelt.

## Goal

Ensemblr runs on macOS on Apple silicon and Intel, signed and notarized. Its secrets, Open in…, sleep prevention and paths behave like a native Mac app, and it passes the same performance budgets as on Linux.

## Work

- **Paths.**
  - Follow Concierge's macOS daemon for the store, the socket, the logs and the discovery file from phase 13, whose macOS home needs to be decided here.
  - The root stays `~/Ensemblr-next` until cutover (ADR 0106).
  - The daemon starts on demand, as Concierge's does on macOS.
- **Secrets.** `ensemblr-secrets` gets its Keychain backend. Items are scoped to the app's service name, and there's no fallback file on macOS.
- **Open in…** (Ensemblr 0.2 ADR 0028). Use Launch Services detection for the curated editors, terminals and Finder, with their real icons.
- **Caffeinate.** While agents run, hold an `IOPMAssertion` that prevents idle sleep.
- **Notifications and the quit message.** Use the system's notifications. Quitting the app says that agents keep running, because the daemon owns them (ADR 0105).
- **Menu bar.** Check the native menu on the real Mac. Every command in the table should appear, have its handler, and show its shortcut where it has one. A chord with more than one meaning gets no menu accelerator, because AppKit claims key equivalents before the window sees them. Commands that don't apply right now are shown disabled.
- **Traffic lights and title bar.** On the real Mac, check how the title bar lines up with the traffic lights at every window size, in full screen and in Stage Manager.
- **Font and look.** Use the system font as Concierge does (Concierge ADR 0063). Check light, dark and the accessible colour options on the Mac.
- **Bundle, signing, notarization** (Concierge ADR 0067).
  - `just ensemblr-bundle` builds `target/macos/Ensemblr.app` from release binaries.
  - It signs ad hoc unless `APPLE_SIGNING_IDENTITY` names a Developer ID certificate. Notarizing uses the Infisical-held secrets, as Concierge's release does.
  - Release, the one channel that ships, is `dev.ensemblr.ensemblr`. Dev keeps `dev.ensemblr.ensemblr-next` and is never released (ADR 0181).
- **Per-arch builds.** `just ensemblr-macos-artifacts` builds a `.dmg` and a `.zip` for arm64 or x64. `just release` ships only the DMG, built for the release Mac's own architecture, in the one `v<version>` GitHub Release both apps share (ADR 0181). A feed per architecture waits for the in-app updater that updates both apps together.
  - If the new app ships as an update to existing 0.2 Mac installs, the feed name `update-darwin-arm64.json` is frozen (Ensemblr 0.2 ADR 0074). Otherwise, record that it doesn't apply.
  - A copy installed by Homebrew never updates itself (Ensemblr 0.2 ADR 0076).
- **Snapshots on macOS.** Provide a main-thread `just ui-snapshots` runner and prove it with a focused deterministic render. The full matrix, Linux comparison and manual visual checks belong to user QA in [TSC-336](https://linear.app/theswisscheese/issue/TSC-336).
- **Benchmark on macOS.** Run `just bench` and one development `just bench-soak` on the Mac, and record the Mac's hardware in the summary. The same scenario, units and budgets from ADR 0108 apply on both platforms. Per-terminal CPU is unavailable on macOS and remains an informational measure. Future soak runs belong to user QA in [TSC-335](https://linear.app/theswisscheese/issue/TSC-335).

## Done when

- **Builds.** `just mac-check` passes. On the Mac, `just ensemblr-bundle` builds `Ensemblr.app`, which starts, opens a Project, runs a fake-harness session, and runs a live session on at least one real Harness.
- **Menu bar.** On the real Mac, every command in the table appears in the menu bar with a working handler, verified by a test that drives the menu model plus a manual pass recorded in the Linear comment.
- **Traffic lights.** They line up at every snapshot size and in full screen, with screenshots attached.
- **Secrets.** Keychain secrets survive a restart and never show up in logs.
- **Open in….** It lists only installed apps.
- **Sleep prevention.** `pmset -g assertions` shows the assertion while agents run and doesn't show it otherwise.
- **Bench on the Mac.** `just bench` is within every ADR 0108 budget. The development soak and any diagnosed platform outlier are recorded in `docs/plan/ensemblr/bench/phase-18.md`; future soak runs are user-QA work in TSC-335.
- **Shared gates.** `nix develop -c just check` is green for both apps on Linux.
- **UI checks.**
  - Any macOS-only UI went through the `design-taste-frontend` skill.
  - A focused Mac `just ui-snapshots` render passes twice, with zero changes on the second run. TSC-336 owns the full five-size, light/dark matrix and manual visual checks during user QA.
- **Isolation.** Tests run in temp dirs on both machines, and nothing touches `~/Ensemblr`, `~/.config/ensemblr`, Concierge's state or the Mac's real Ensemblr 0.2 install.
- **Linear issue.** TSC-330 is In Review, never Done, with a comment listing what's done, the bench numbers on both machines, the snapshot paths and the assumptions made.
