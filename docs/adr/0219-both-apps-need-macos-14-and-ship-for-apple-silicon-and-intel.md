# Both apps need macOS 14 and ship for Apple silicon and Intel

Amends ADR 0002, ADR 0137 and ADR 0181.

ADR 0002 made macOS 15 the minimum. That was a choice of test matrix, not an API limit. Ensemblr 0.2 runs on macOS 13 and later and ships both `darwin-arm64` and `darwin-x64` (its ADR 0074); 22 of the 51 Mac downloads of 0.2.6 were the Intel build. Its users move to the Rust Ensemblr through 0.2's own updater (ADR 0220), and that updater can't check the macOS version before it installs. `just release` builds each app for the release Mac's own architecture only, arm64 (ADR 0181).

## Decision

**Both apps need macOS 14.** The deployment target, `LSMinimumSystemVersion` and the asset catalogue's minimum move from 15.0 to 14.0. One API either app calls needs more than macOS 13: Concierge's computer use captures with `SCScreenshotManager`, which needs 14. Every other macOS API the crates call is available on 13, as read from the code on 2026-11-29. So 14 is the floor, and computer use needs no fallback.

**Electron users on macOS 13 are warned.** The notes of the hand-off feed, which Ensemblr 0.2 shows before it restarts into an update, and the release notes start with "Needs macOS 14 or later" and link 0.2.6's DMG. A user on 13 who restarts anyway gets an app that won't open, and has to reinstall 0.2.6 by hand. Apple stopped shipping security updates for macOS 13 in 2025.

**Every Mac release ships arm64 and x64.** The release Mac cross-builds `x86_64-apple-darwin` for both apps. Each architecture gets its own DMG, update zip and feed document, as Ensemblr 0.2 had.

## Considered options

- **macOS 13.** Every Electron user would get a working app, but on 13 computer use would need a capture fallback (one frame from an `SCStream`), and whisper.cpp's BLAS symbols need 13.3.
- **Stay at 15.** Every Electron user on 13 or 14 would update into an app that won't open.
- **arm64 only.** Close to half of Ensemblr 0.2's Mac users would stay on Electron, and Concierge would have no Intel build.
- **One universal binary.** About twice the download for every Apple silicon user, for code they never run.

## Consequences

- The release test matrix (`docs/plan/phase-12-release-gate.md`, `docs/plan/phase-17-macos-grants.md`) adds macOS 14, in a VM on the Mac. The release Mac runs the Intel builds only under Rosetta, so a real Intel Mac checks them before a release when one is at hand.
- `packaging/macos/tests/ensemblr.sh` asserts 14.0. `README.md`, `docs/macos-install.md`, both guides and `AGENTS.md` say macOS 14.
- A release takes about twice as long on the Mac, and its Release page carries twice the Mac artifacts.
