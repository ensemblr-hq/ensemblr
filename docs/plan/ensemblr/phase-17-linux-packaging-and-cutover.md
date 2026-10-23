# Phase 17: Linux packaging and cutover

- Linear: [TSC-329](https://linear.app/theswisscheese/issue/TSC-329)
- Milestone: M7 Release
- Depends on: phases [4](phase-04-daemon-workspaces.md), [5](phase-05-benchmark.md), [6](phase-06-agent-sessions.md), [7](phase-07-app-shell-and-board.md), [8](phase-08-timeline-and-composer.md), [9](phase-09-terminals.md), [10](phase-10-review-and-prs.md), [11](phase-11-agent-modes.md), [12](phase-12-control-layer.md), [13](phase-13-concierge-bridge.md), [14](phase-14-integrations.md), [15](phase-15-settings-and-onboarding.md), [16](phase-16-workspace-sync.md)
- ADRs: 0102, 0106, 0107, 0108; Concierge ADRs 0010, 0024, 0068
- Ensemblr 0.2 ADRs, read for behaviour only: 0011, 0015, 0055, 0065, 0076, 0077
- Crates and files: `ensemblr-daemon`, `ensemblr-cli`, `nix/`, `packaging/`, `justfile`

## Goal

Ensemblr ships on Linux the way Concierge does: as a Nix package and as an AppImage. The user switches from the Electron app in one command, which they can dry-run first, and keeps their repos and workspaces.

## Work

- **Nix.** `nix build .#ensemblr` next to `.#concierge`, plus a home-manager module that matches Concierge's. `just flake-check` covers both.
- **AppImage.** Built on Ubuntu 24.04 outside Nix, like Concierge (Concierge ADR 0024), with `just ensemblr-appimage` and a docker variant. Any new native library goes into `packaging/appimage/build-deps.sh`.
- **Release pipeline.**
  - Write a new ADR, numbered from 0117, deciding one pipeline for both apps. Start from Concierge's: built on the developers' machines and published with `gh` (Concierge ADR 0068).
  - Tags are namespaced `ensemblr-v*` and `concierge-v*`.
  - The release, canary and dev channels each get their own app id, so they can be installed side by side.
- **Updates.**
  - A copy installed by Nix or Homebrew never updates itself (Ensemblr 0.2 ADRs 0076, 0077).
  - An AppImage in a writable directory checks its channel's feed, verifies the digest, stages the new file and swaps it atomically on restart (Ensemblr 0.2 ADR 0065). Anywhere else, it shows a link instead.
- **Desktop integration.**
  - A `.desktop` file, icons, and a single instance.
  - The daemon starts on demand, as Concierge's does.
- **Cutover command** (ADR 0106): `ensemblr cutover --dry-run`, and then `ensemblr cutover`.
  - It refuses to run while the Electron app is running. Detect it by its process or its single-instance lock.
  - It switches the root to `~/Ensemblr` and the config to `~/.config/ensemblr`, and reads 0.2's `config.json` as it is (ADR 0107).
  - It adopts the existing `repos/` and `workspaces/` from git and the filesystem alone (Ensemblr 0.2 ADRs 0011, 0015).
  - It doesn't read 0.2's SQLite database beyond what 0.2's docs describe. Adopted workspaces land in In progress.
  - Board columns, pins and chat tabs from 0.2 aren't migrated unless the docs describe where they're stored. The dry run lists what will be lost.
  - Agent sessions found in each Harness's own session directories for a worktree path are offered as chat tabs that can be resumed.
  - `ensemblr-next` names change to `ensemblr` (the runtime directory, the discovery file from phase 13, the app id). Nothing under `~/Ensemblr-next` is deleted.
- **Repo transfer.** Document it in `apps/ensemblr/docs/release.md` as a manual step for the user, never automated:
  1. transfer `psoldunov/concierge` to `ensemblr-hq/ensemblr-next`, keeping it private;
  2. update the remotes on each Machine;
  3. later, decide what to do with the public `ensemblr-hq/ensemblr`.
- **Release gate checklist** in `apps/ensemblr/docs/release.md`. Every item runs on a release build:
  - the bench numbers;
  - the full `just ui-snapshots` set;
  - the live tests for each Harness;
  - a cutover dry run against a copy of a real `~/Ensemblr`, made with `rsync` into a temp root.

## Done when

- **Builds.** `nix build .#ensemblr` succeeds and the result starts. `just ensemblr-appimage-docker` produces an AppImage that starts on a clean Ubuntu 24.04 container with a display.
- **Cutover tests.** They run against a copied fixture root that has repos, worktrees and a 0.2 `config.json`.
  - The dry run reports every workspace it would adopt and everything it can't migrate.
  - The real run adopts every workspace.
  - Running it again changes nothing.
  - Nothing outside the fixture is touched.
- **Updates.** The update check refuses on a Nix copy. On a writable AppImage it swaps only after the digest matches.
- **Release ADR.** The pipeline ADR is written and the README's phase table points to it.
- **Shared gates.**
  - `nix develop -c just check` is green for both apps, and `just mac-check` passes on the Mac.
  - `just bench` on a release build is within every ADR 0108 budget, with the summary in `docs/plan/ensemblr/bench/phase-17.md`.
- **UI checks.**
  - Any new UI (the update notice, the cutover summary) went through the `design-taste-frontend` skill.
  - `just ui-snapshots` covers it at the minimum size, 1280x800, 1440x900, 1920x1080 and 2560x1440, in light and dark, with Linux and macOS chrome.
- **Isolation.** No test or recipe touches the real `~/Ensemblr` or `~/.config/ensemblr`. Only the user runs the real cutover.
- **Linear issue.** TSC-329 is In Review, never Done, with a comment listing what's done, the bench numbers, the snapshot paths and the assumptions made.
