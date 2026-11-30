# Releases are built on the developer's machines and published with gh

> Amended by ADR 0181: `just release` also builds Ensemblr's signed, notarized DMG and publishes both apps as one `v<version>` GitHub Release, and `just release-check` checks both.
> Amended by ADR 0221: releases build on GitHub from a `v<version>` tag and leave a draft. `just release` only checks and tags, and the SSH build, `packaging/release.sh` and the removal of `.github/workflows/release.yml` are gone.

ADR 0024 built the AppImage in a GitHub workflow when a version tag was pushed, and ADR 0067 first added a macOS job to that workflow to sign and notarize the DMG with a Developer ID kept in repository secrets. Since then the Apple secrets have moved to an Infisical project linked in `.ensemblr/settings.toml`. The developer's own machines are also faster than GitHub's runners: the Linux machine has a warm Cargo cache, and so does the Mac at `CONCIERGE_MAC_HOST` from `just mac-check`. ADR 0019 already moved every gate that compiles off CI for the same reason.

## Decision

**`just release` builds a release on the Linux machine and publishes it.** `packaging/release.sh` runs these steps:

1. Checks that the secrets are in its environment. It copies the checkout to the Mac, as `just mac-check` does, and runs `packaging/macos/release.sh --preflight` there. That asks Apple's notary service for its history with the API key and signs a copy of `true` with the Developer ID, so a bad key or certificate fails in seconds.
2. Checks the commit. The tree must be clean and pushed, with passing `just check (Linux)` and `just check (macOS)` statuses, and GitHub must have no `v<version>` tag yet.
3. Builds the AppImage with `just appimage-docker`, which uses the same scripts and the same `ubuntu:24.04` image as ADR 0024's job. Meanwhile the Mac builds the DMG: its `release.sh` bundles and signs the app, notarizes and staples it, then packs, signs, notarizes and staples the DMG.
4. Copies the DMG back and writes `SHA256SUMS`. It then runs `gh release create v<version> --target <commit>`, which makes the tag and attaches the three files.

`just release-check` runs steps 1 and 2 and builds nothing. Ensemblr's `release` and `release-check` run scripts get the secrets from Infisical. Outside Ensemblr, run the recipes under `infisical run --`.

**The certificate travels as a `.p12`.** Over SSH the Mac's login keychain stays locked, so `codesign` fails with `errSecInternalComponent` even though the Developer ID is in it. The Infisical project therefore holds these values:

| Name | Value |
| --- | --- |
| `APPLE_CERT_P12` | base64 of the Developer ID Application `.p12` |
| `APPLE_CERT_PASSWORD` | the password it was exported with |
| `APPLE_API_KEY` | the App Store Connect API key: the `.p8` file's text |
| `APPLE_API_KEY_ID` | that key's id |
| `APPLE_API_ISSUER` | that key's issuer id |

An optional `APPLE_TEAM_ID` makes every signature carry that team. `packaging/release.sh` writes the values to the SSH connection's standard input, never to a command line. The Mac imports the certificate into a keychain made for that run, and writes the key to a file only while it signs and notarizes. It deletes both afterwards, and nothing is unlocked while cargo builds. Run in a Terminal on the Mac itself, `release.sh` can sign from the login keychain instead.

**`just mac-signoff` posts the Mac's status from Linux.** It runs `just mac-check` on a clean, pushed HEAD with `CONCIERGE_REQUIRE_SANDBOX=1`, then posts `just check (macOS)`. Before this, the Mac's status needed a clone on the Mac.

**CI compiles nothing at all.** `.github/workflows/release.yml` is gone, so ADR 0019 holds without ADR 0024's exception: CI runs `just ci` and nothing else.

## Considered options

- **Keep the release workflow and add `just release` beside it.** Two ways of making a release drift apart. Worse, the tag that `gh release create` makes would start the workflow, which would then try to make the same release.
- **Sign with the Mac's login keychain over SSH.** Tried, and it fails with `errSecInternalComponent`. Unlocking the keychain would need the user's login password in Infisical, which grants far more than a `.p12` that can only sign.
- **Run the whole release on the Mac.** The AppImage is x86_64, so it would build in an emulated container on Apple silicon. The secrets are also linked on the Linux machine.
- **Sign and notarize on Linux with rcodesign.** It still needs the `.p12`, the build still has to happen on the Mac, and it would be one more tool to pin.

## Consequences

- A release depends on the two machines that build it, which ADR 0024 avoided with a public runner. The AppImage still builds in the pinned `ubuntu:24.04` image; the DMG builds with whatever Xcode the Mac has.
- The Infisical project needs `APPLE_CERT_P12` and `APPLE_CERT_PASSWORD`. Until they are there, `just release` stops at its first check and names them.
- The notary key from Infisical has been tried through the preflight. The `.p12` import hasn't run yet, because there was no `.p12` to run it with.
- `just release` needs Docker on the Linux machine, as `just appimage-docker` always did.
- ADR 0065 planned to build the Sync server's Docker image in the release workflow. Phase 18 now has to decide where that image is built.

Update (ADR 0070): the Sync server's image is built by a GitHub workflow from a `server-v<version>` tag after all. It needs no secret beyond the workflow's token and builds in a clean container wherever it runs.

Update (ADR 0171): `.ensemblr/settings.toml` no longer links the Infisical project, which handed the Apple secrets to every run script and terminal; only the `release` and `release-check` run scripts get them, through `infisical run`. Releases and signoffs build a detached worktree of the commit, in a Mac folder of that commit's own.
