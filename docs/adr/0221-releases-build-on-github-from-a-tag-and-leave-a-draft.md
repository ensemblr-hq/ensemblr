# Releases build on GitHub from a tag and leave a draft

Amends ADR 0068, ADR 0171 and ADR 0019.

ADR 0068 moved release builds onto the developer's two machines: `just release` ran on Linux and built the DMG on a Mac over SSH. That worked for one Mac architecture and one AppImage. A release now has two Mac architectures for each of two apps (ADR 0219), two AppImages, a minisign signature on every update artifact and a set of feed documents (ADR 0220). Built by hand over SSH that is about twice the Mac work, it needs both machines awake, and it leaves no record of what ran. GitHub's hosted runners are clean on every run, which also suits the signing secrets better than a Mac that stays logged in.

Nothing a user can see changes until a person publishes. Publishing hands every Ensemblr 0.2 install the update (ADR 0220), so the build ends in a draft and a second command makes it public.

## Decision

**Pushing a `v<version>` tag runs `.github/workflows/release.yml`, which builds everything and leaves a draft GitHub Release.** Its jobs:

1. `gate` checks that the tag is `v` plus the workspace `version` in `Cargo.toml`, that the tagged commit has successful `just check (Linux)` and `just check (macOS)` statuses, and that no release exists for the tag.
2. `mac` runs twice, for arm64 and x64, on a macos-26 runner in the `release` environment. It builds both apps with `ENSEMBLR_BUILD_CHANNEL=release` and, for x64, cross-compiles `x86_64-apple-darwin`. It signs with the Developer ID, notarizes and staples each app, makes the update zip, then makes, signs, notarizes and staples the DMG. It checks each bundle with `lipo -archs`, `codesign --verify --deep --strict` and `spctl`.
3. `linux` builds both AppImages on ubuntu-24.04 with the scripts ADR 0024 describes, outside Nix.
4. `smoke` starts every artifact where it has to run: both arm64 apps on a macos-15 runner, both x64 apps natively on a macos-15-intel runner and again under Rosetta on the arm64 one, and both AppImages on ubuntu-24.04. Each has to stay up for 20 seconds, and its CLI has to print the version. GitHub retired its macOS 14 runners in November 2026, so the macOS 14 minimum (ADR 0219) is proved from the binaries instead: `mac` fails unless every program in each app has a `minos` of 14.0 or lower and the app's `LSMinimumSystemVersion` is no higher than 14.0.
5. `draft` signs every zip and AppImage with minisign under its final asset name, with the default trusted comment, whose `file:` the updater requires to equal the asset's name, so nothing is renamed afterwards. It writes the six feed documents and `SHA256SUMS`, and creates the draft "Concierge and Ensemblr <version>" with the notes from `docs/releases/v<version>.md`. The run fails when that file is missing. Ensemblr's AppImage is uploaded before Concierge's, because the oldest Electron clients on Linux take the first asset that ends in `.appimage`. A last step checks that every asset in the release contract is there.

Every third-party action is pinned to a commit SHA.

**`just release-publish` makes the draft public.** It refuses a draft that lacks any asset of the contract, then runs `gh release edit --draft=false --prerelease=false --latest`: the release is never a pre-release, because the updater skips pre-releases and tags like `v0.3.0-rc.1`. The gate, `just release` and `just release-publish` all refuse a version that isn't plain `X.Y.Z`. It moves the `release` branch to the tag, fast-forward only, and creates the branch the first time. It then runs `packaging/tap.sh <version>`, which bumps the casks in `ensemblr-hq/homebrew-tap`. Before it runs, the orchestrator looks over the draft and the user says yes.

**`just release` starts a release and `just release-check` rehearses it.** Both check that the tree is clean, HEAD is pushed, both signoffs are green, no `v<version>` tag or release exists, and the `release` environment has every secret name the workflow reads (`gh secret list --env release`). `just release` then creates and pushes the tag. Neither needs Docker, a Mac or Infisical any more.

**The signing secrets are in the GitHub environment `release`, copied from Infisical.** Infisical stays the source: a rotated secret is changed there and copied again. The environment admits only `v*` tags, so a branch or a pull request never receives a secret. Inside a run, the secrets are set only on the steps that sign, notarize or write signatures, never on a step that runs `cargo`, so a build script in a dependency can't read them. The Developer ID travels as a base64 `.p12` that a step imports into a keychain made for that run. The notary key is written to a file readable by its owner only while `notarytool` runs. `security import -P` takes the `.p12` password on its command line; that is the one way in that needs no GUI prompt, and the runner is a fresh VM that runs nothing else.

**The flake has a release channel.** `release` is a branch that `just release-publish` moves to each published tag. `github:ensemblr-hq/ensemblr/release` is the last release; `github:ensemblr-hq/ensemblr` stays on `master`.

**A run that fails leaves no release.** The workflow never publishes, so nobody has seen a failed run's output. Delete the draft and the tag with `gh release delete v<version> --cleanup-tag --yes`, fix the problem on a branch, merge it, sign the new commit off and tag again. The same version can be tagged again; no feed document or `release` branch pointed at it. Notarization submissions from the failed run are harmless.

**A branch named `ci/release-dry-run/**` runs the workflow without secrets.** It skips the gate's signoff check, signs ad hoc, skips notarization and the draft, and uploads the artifacts as workflow artifacts. The `release` environment doesn't admit branches, so the dry run can't reach a secret by mistake.

## What this changes

- ADR 0068: releases build on GitHub, not on the developer's machines. `just release` no longer runs the build, and `packaging/release.sh` and the Mac's `release.sh --preflight` over SSH are gone. The part of ADR 0068 that says `.github/workflows/release.yml` is gone is reversed.
- ADR 0171: the signing secrets are also in the GitHub environment `release`. The run scripts `release` and `release-check` take no Infisical command, and the new `release-publish` takes none. The rule that only a release script gets the secrets now holds for the workflow's signing steps.
- ADR 0019: CI still compiles nothing for a pull request or a push to `master`; `ci.yml` runs `just ci` and nothing else. Besides the Sync server's workflow (ADR 0070), the release workflow is the only one that compiles. It runs on a tag, never on a pull request.
- ADR 0024: the AppImage builds on a GitHub runner again, not in `just appimage-docker`'s container for a release. The scripts are the same.

## Considered options

- **Keep the SSH release and add the second architecture.** Twice the Mac build time, and it still needs two machines awake and logged in to the right accounts.
- **Publish from the workflow.** A broken release would reach every Electron install before anyone looked at it. The draft lets the orchestrator check the assets with `gh`, and the person who decides publishes.
- **A required reviewer on the `release` environment instead of a draft.** It gates the signing, not the publication, and the check would happen in a browser.
- **A self-hosted runner on a Mac.** It keeps a warm cache, but it needs a service that is always up and runs workflow code as the user, with the login keychain in reach.
- **Notarize on Linux with rcodesign.** It still needs the `.p12` and a Mac build for every architecture.

## Consequences

- A release costs GitHub Actions minutes: two macOS jobs that each compile both apps, one Linux job and the smoke jobs.
- The x64 builds run on Apple silicon runners, cross-built. They are started natively on an Intel runner and under Rosetta. No runner has macOS 14, so a real macOS 14 Mac or VM is still the only test that the apps open there (ADR 0219).
- A secret lives in two places, and the release stops at its first check when the `release` environment lacks one.
- The release depends on GitHub's runner images. A new Xcode or Nix release can break a build that passed last month, and `ci/release-dry-run/**` branches exist to find out before a tag does.
- `just mac-signoff` and `just signoff` stay, since the gate refuses a commit without both statuses.
