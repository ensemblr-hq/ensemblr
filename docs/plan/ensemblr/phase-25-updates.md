# Phase 25: The apps update themselves, and Ensemblr 0.2 updates into Ensemblr

> The cutover review ended on 2026-12-28 (ADR 0292). What this file says of it is history.

- Linear: [TSC-407](https://linear.app/theswisscheese/issue/TSC-407)
- Milestone: M7 Release
- Depends on: [phase 17](phase-17-linux-packaging-and-cutover.md) and [phase 18](phase-18-macos.md)
- ADRs: 0218, 0219, 0220, 0221, 0222, 0223, 0224, with 0067, 0068, 0112, 0127, 0171, 0181, 0216
- Crates: `ensemblr-update` (new, shared), `ensemblr-core`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-daemon`, `ensemblr-app`, `ensemblr-bridge`, `concierge-protocol`, `concierge-client`, `concierge-daemon`, `concierge-app`, `concierge-computer-use`
- Folds in: [TSC-333](https://linear.app/theswisscheese/issue/TSC-333) (Ensemblr's AppImage and its updater)

## Goal

Neither app updates itself. DMG users download each release by hand, and the Bridge refuses to connect a Concierge and an Ensemblr of different versions until they do. Ensemblr 0.2, the Electron app, is still installed: its last release, 0.2.6, was downloaded 79 times, 29 for Apple silicon, 22 for Intel Macs and 28 as an AppImage. Its updater reads this repository's releases, and it will install the Rust Ensemblr only if the new bundle has 0.2's bundle id and team.

After this phase, both apps update themselves on macOS and Linux, and one click on Restart usually updates both. Ensemblr 0.2 on a Mac or in an AppImage updates into the Rust Ensemblr with one click on Restart. It no longer lands in the cutover review, which is gone (ADR 0292).

## Decisions

The user decided these on 2026-11-29, in a grilling session in Workspace `grill-prepping-releasing`:

1. Electron users reach the Rust app through 0.2's own updater. Ensemblr's id becomes `dev.ensemblr.app` everywhere (ADR 0218).
2. The Dev channel goes, and there are no nightlies. Local builds use checkout-specific scratch places outside `~/Ensemblr` and never update themselves (ADR 0218).
3. Both apps need macOS 14. Electron users on macOS 13 are warned in the feed notes (ADR 0219).
4. Every Mac release ships arm64 and x64. The x64 build is cross-built on an Apple silicon GitHub runner (ADR 0219, ADR 0221).
5. macOS and Linux both ship in this phase: Ensemblr's AppImage, the AppImage updater for both apps, and the hand-off from 0.2's AppImage.
6. The updater is our own shared crate, run by each daemon, not Sparkle or Velopack (ADR 0220).
7. When both apps are installed, the first to see an update tells the other over the Bridge, and both install it together. Each one installs, confirms and rolls back by itself: a busy app installs at its next daemon start, and one app's failure never holds back the other (the orchestrator decided this after the wiring's council, 2026-11-30; ADR 0220).
8. Updates download in the background and install at Restart. If the user quits instead, the update installs at the next daemon start (decided in the updater's council, 2026-11-30). The app asks first if a restart would stop work. A switch in Settings turns automatic updates off.
9. No admin prompt. A copy the user can't replace gets a link to the DMG.
10. Every update zip and AppImage is checked with minisign. On macOS, Apple's designated-requirement check runs as well. The key lives in Infisical.
11. The first launch after the hand-off opens the cutover review.
12. The tap's casks install the Rust DMGs and declare `auto_updates true`. Concierge gets a cask.

Later the same day, starting the build of 0.3.0, the user added:

13. GitHub builds the whole release from a `v<version>` tag (`.github/workflows/release.yml`), on macos-26 and ubuntu-24.04 runners, and leaves a draft. This supersedes ADR 0068's build location (ADR 0221).
14. The signing secrets live in the GitHub environment `release`, which only `v*` tags can use. They are copied from Infisical, which stays the source.
15. Before a draft goes live, the orchestrator checks its assets and asks the user, because publishing hands every Electron install the update.
16. The flake gets a release channel: a `release` branch that the publish step moves to the newest published tag. Master stays `github:ensemblr-hq/ensemblr`.
17. Linux work from a Mac runs on BigTasty over ssh, in a scratch folder that gets cleaned up afterwards. Whopper is often asleep.

The user also confirmed these defaults: Concierge's feed documents are named `concierge-update-<platform>-<arch>.json`; Linux ships x64 only; the apps check at start and every four hours; a translocated copy asks to be moved to Applications; the old bundle comes back if the new daemon doesn't answer within a minute (since the wiring's council, 2026-11-30: at the next start after that minute, and only if no database format changed); there are no delta updates; Ensemblr 0.2's Canary copies stay on their last nightly.

## Scope

In this order, since each step needs the one before it:

1. **One namespace** (ADR 0218). Rename every `dev.ensemblr.ensemblr` id to `dev.ensemblr.app`. Remove `Channel::Dev` and the `-next` names from `ensemblr-core`'s `product` and `paths`. Move every `ENSEMBLR_NEXT_*` reader to its `ENSEMBLR_*` override, and add an override for the keyring service. Give developer builds their own scratch places and keyring service. Use those defaults in the local recipes. Test that no override shares a name with a Workspace variable.
2. **macOS 14 and Intel** (ADR 0219). Move the minimum from 15.0 to 14.0 in `.cargo/config.toml`, both `Info.plist` files, `packaging/macos/ensemblr-bundle.sh` and its test, and the docs. Cross-build `x86_64-apple-darwin` for both apps in `packaging/macos/release.sh`, producing a DMG and an update zip per architecture, and check each with `lipo -archs`.
3. **Ensemblr's AppImage** (from TSC-333). Add `just ensemblr-appimage` and its Docker variant, built on Ubuntu 24.04 outside Nix as Concierge's is. Add its native libraries to `packaging/appimage/build-deps.sh`, and smoke-test it in a clean Ubuntu 24.04 container with a display.
4. **`crates/ensemblr-update`.** Keep the parts that need no I/O pure and tested on their own: choosing the release and the feed document, comparing versions, and checking a feed document's shape against 0.2's. On top of them sit the GitHub Releases read with an ETag, the download into a staging folder on the bundle's volume, the minisign check, and the designated-requirement check through Security.framework. Then come the swap and its rollback (the `.app` by rename, the AppImage by rename over `$APPIMAGE`), the writability and translocation checks, and the restart through `exec` after a self-check of both copies (ADR 0220). Fixture tests cover a wrongly signed bundle, a bad signature, a missing feed document, a downgrade and a swap that fails halfway.
5. **Daemons.** Both daemons run the crate and say what it is doing (`Idle`, `Checking`, `Downloading`, `Ready`, `Installing`, `Failed`, `RolledBack`, `Unsupported`, or `Blocked` with its reason) over their protocols. Restart is an operation of each protocol. Each daemon counts running turns as work that a restart would interrupt. Ensemblr also counts running setup and run scripts, Dock terminals with a foreground program or a line submitted in the last five seconds that has yet to take the foreground, and unfinished compute jobs. Concierge also counts a Task with a message waiting to be delivered, once per Task. A restart says how much of this work the user agreed to interrupt, and the daemon asks again if there is more. The Bridge gains one operation, which Concierge calls and which carries hints both ways: a version seen, and a version the user is installing. A hint never installs while a desktop app is connected, and only a Restart from the app reopens it. The daemon installs, confirms and rolls back by itself, without a watchdog: it self-checks both copies, replaces itself with `exec`, and can roll back only an update that keeps every database format (ADR 0220). It trusts only a private staging folder that belongs to the user. Recovery keeps its marker when the installed copy's identity cannot be read. A check can finish recording a rollback once the verified original is back. A live Restart that retires a format-changing install with a proven missing staged file requests a fresh check. A local staged-copy read failure leaves the offer retryable, with verification before any swap. If the requesting desktop's process identity is unavailable, the daemon waits 10 seconds to reopen the app. The Settings switch lives in each app's config.
6. **Apps.** The update's state and the Restart button go in Settings and in the place each app shows notices. The user can also ask for a check now, while automatic updates are on: from Check for Updates in each app's macOS menu bar, Ensemblr's Linux menu and palette and Concierge's tray menu, and from a refresh button beside the Automatic updates switch in both apps. A check that finds nothing newer, or fails, says so in the update toast. The words come from the catalogues, in all eleven languages (ADR 0212). A local desktop connection can claim the cutover review when legacy database or Electron profile metadata is present or unreadable. The user confirms the root before the review can be applied. A successful apply records that root, even for an empty plan. The user can decline future offers and still run cutover manually.
7. **Release.** Pushing `v<version>` runs `.github/workflows/release.yml`. For a release tag, it requires the commit to be on `master` with both signoffs and the tag to match `version`. It refuses a published release for the same tag. It builds both apps for each Mac architecture and both AppImages, then signs, notarizes and staples. It signs every zip and AppImage with minisign, writes the feed documents with the updater crate's own writer, writes `SHA256SUMS`, and leaves a draft that carries every document. Smoke jobs open both apps on macos-15 (arm64, and x64 under Rosetta), macos-15-intel and ubuntu-24.04. GitHub has retired its macOS 14 runners, so the workflow proves that minimum from each binary's `minos`. `just release` checks, then pushes the tag. `just release-publish` publishes a checked draft, moves the `release` branch and bumps both casks in `ensemblr-hq/homebrew-tap`. The feed notes and the release notes start with "Needs macOS 14 or later" and link 0.2.6's DMG.
8. **Hand-off rehearsal.** Before the first release: run `codesign --verify -R` with 0.2.6's designated requirement against both new Mac bundles; that is the check Squirrel makes. Compare the new feed documents with 0.2.6's own, field by field. Install 0.2.6 on a spare Mac or VM (arm64, and x64 under Rosetta) and in a Linux container, ready for the real release. If the first hand-off fails, delete the release's `update-*.json` assets. That stops new offers from the feed, and 0.2.6 then reports a broken feed. It doesn't reach a copy that has already downloaded the update, which can still install it at its next restart, or the Linux installer, which takes the AppImage from the newest release. Use the release notes and the website to tell those users to go back to 0.2.6 and turn off **Update Ensemblr automatically**. Take the AppImage off the release to stop the installer.

Docs that change with this phase: `AGENTS.md` (ids, Dev, macOS 14, the release), the isolation rule in this directory's `README.md`, `docs/macos-install.md`, `README.md`, and both guides in `docs/guide/`.

The macOS hand-off keeps `Ensemblr.app` by naming its desktop executable `Ensemblr`. The update also carries the relaunch command ShipIt expects inside the installed bundle (ADR 0231).

## Done when

- A 0.2.6 Mac install on arm64 and one on x64 click Restart and open the Rust Ensemblr, with their macOS grants kept, and its cutover review adopts their workspaces.
- A 0.2.6 AppImage replaces itself with Ensemblr's AppImage and opens the cutover review.
- An installed release of each app finds the next release, downloads it, refuses it with a bad signature or a foreign bundle, installs it at Restart, and rolls back when the new daemon doesn't start.
- With both apps installed, idle and on the same version, an update found by either one installs both at one restart, and the Bridge connects afterwards. If one is busy or its update fails, the other still updates. Two apps on different versions can each still update.
- A local build, a Nix copy and a Homebrew-built copy never update themselves. A copy in a folder the user can't write shows the link, and a translocated copy asks to be moved.
- Both apps open on macOS 14 in a VM, and computer use works there.
- `just check` and `just mac-check` are green, and `just bench` stays within its budgets.
