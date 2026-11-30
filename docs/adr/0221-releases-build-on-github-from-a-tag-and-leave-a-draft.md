# Releases build on GitHub from a tag and leave a draft

Amends ADR 0019, ADR 0024, ADR 0068, ADR 0171, ADR 0181, ADR 0217, ADR 0219 and ADR 0220.

ADR 0068 moved release builds onto the developer's two machines: `just release` ran on Linux and built the DMG on a Mac over SSH. That worked for one Mac architecture and one AppImage. A release now has two Mac architectures for each of two apps (ADR 0219), two AppImages, a minisign signature on every update artifact and a set of feed documents (ADR 0220). Built by hand over SSH that is about twice the Mac work, it needs both machines awake, and it leaves no record of what ran. GitHub's hosted runners are clean on every run, which also suits the signing secrets better than a Mac that stays logged in.

Nothing a user can see changes until a person publishes. Publishing hands every Ensemblr 0.2 install the update (ADR 0220), so the build ends in a draft and a second command makes it public.

## Decision

**Pushing a `v<version>` tag runs `.github/workflows/release.yml`, which builds everything and leaves a draft GitHub Release. Pushing a branch under `ci/release-dry-run/**` runs the same workflow without signing secrets or release creation.** Its jobs:

1. `gate` checks that the tag matches the workspace version, that the commit is on `master` and that it has successful `just check (Linux)` and `just check (macOS)` statuses. It refuses a tag that is already published.
2. `mac-build` bundles both apps unsigned for arm64 and x64 on macos-26. A tar archive carries the bundle permissions and symlinks to `mac-seal`. The seal job signs with Developer ID, notarizes and staples each app, makes the update zip, and makes, signs, notarizes and staples the DMG. It checks the architecture, signatures and tickets, and requires a Mach-O `minos` and plist `LSMinimumSystemVersion` of 14.0 or lower.
3. `linux` builds both AppImages on ubuntu-24.04 with the scripts ADR 0024 describes. The smoke jobs start the apps from the DMGs and the update zips on macos-15 arm64, macos-15-intel and under Rosetta. They also start both AppImages on ubuntu-24.04. Each app has to stay up for 20 seconds and its CLI has to print the version.
4. `tools` builds the feed writer and verifier, and `feeds` writes the six feed documents. `sign` uses minisign to sign the zips and AppImages under their final names. `assemble` writes `SHA256SUMS` and uploads the 23 assets as one immutable workflow artifact. `verify` downloads it and checks the manifest, exact feed URLs and signatures. It uses the updater's feed parser and the built-in public key. Each signature's trusted `file:` comment must name the expected asset.
5. `draft` creates the draft "Concierge and Ensemblr <version>" with the notes from `docs/releases/v<version>.md`, then checks GitHub's asset list. The job compares the remote tag's peeled commit to the workflow SHA and records that SHA in the `SHA256SUMS` asset label. GitHub ignores a release's `target_commitish` when its tag already exists. Only this job gets a write token, and it runs only for a tag.

Every third-party action is pinned to a commit SHA.

**The download names are part of the release contract.** Each app ships two DMGs, two update zips and one AppImage. Ensemblr uses the prefix `Ensemblr-`. Concierge uses `EnsemblrConcierge-`. In case-insensitive filename order, Ensemblr sorts first for every platform and architecture. This keeps older installers that take the first matching download on Ensemblr. Each minisign signature appends `.minisig` to its payload name and carries that name in its trusted comment. The two macOS bundles are `Ensemblr.app` and `Concierge.app`.

**`just release-publish` makes the draft public.** It downloads all 23 assets from GitHub and verifies their names, checksums, minisign signatures and exact feed URLs before setting the verified release ID to Latest. It requires the build commit from the checksum asset label to match the peeled tag and the commit it will push, and re-reads the release before publishing. It moves the flake's `release` branch to the tag by fast-forward, creating the branch on first publication, then runs `packaging/tap.sh <version>` to bump the casks in `ensemblr-hq/homebrew-tap`. If the release is already public and is a full release marked Latest, the command verifies the assets again and resumes the branch and tap updates. Both updates are safe to repeat. The gate, `just release` and `just release-publish` accept only a plain `X.Y.Z` version. Only admins can publish. The final branch and Latest rechecks narrow the race window to the few requests before publishing. The orchestrator checks the draft and the user approves before publication.

**`just release` starts a release and `just release-check` rehearses it.** Both check that the tree is clean, HEAD is on the remote `master`, both signoffs are green, no `v<version>` tag or release exists, and the `release` environment has every secret name the workflow reads (`gh secret list --env release`). `just release` then creates and pushes the tag. Neither needs Docker, a Mac or Infisical any more.

**The signing secrets are in the GitHub environment `release`, copied from Infisical.** Infisical stays the source: a rotated secret is changed there and copied again. The environment admits only `v*` tags, so a branch or a pull request never receives a secret. Only `mac-seal` and `sign` use the environment. Each starts on a fresh runner with a clean checkout and runs packaging scripts and platform signing tools. The build jobs run on separate VMs. The signing jobs treat build output as data and never run the apps or tools built by Cargo. The Developer ID travels as a base64 `.p12` that a step imports into a keychain made for that run. The notary key is written to a file readable by its owner for the seal step and deleted when the script exits. `security import -P` takes the `.p12` password on its command line; that is the one way in that needs no GUI prompt, and the runner is a fresh VM that runs nothing else.

**The flake has a release channel.** `release` is a branch that `just release-publish` moves to each published tag. `github:ensemblr-hq/ensemblr/release` is the last release; `github:ensemblr-hq/ensemblr` stays on `master`.

**Recover from a failed run before publishing.** For an incomplete draft, use **Re-run failed jobs** in Actions. The draft job replaces an incomplete draft and keeps the tag. A complete draft is kept as it is. If the run stopped before creating a draft, re-run the failed jobs for transient failures. If a code fix needs a new tagged commit, delete the draft and tag with `gh release delete v<version> --cleanup-tag --yes`. When only the tag exists, delete it with `git push origin --delete v<version>` and `git tag -d v<version>` if it exists locally. Merge the fix, sign off the new commit and run `just release`. Only an administrator can change the protected refs.

**A branch named `ci/release-dry-run/**` runs the workflow with read-only tokens and without secrets.** It skips the tag ancestry and signoff checks, signs Mac apps ad hoc, uses a temporary minisign key, skips notarization and skips creating the release. The verified assets stay on the workflow run.

**Repository admins control the release refs.** Ruleset 28355458 protects `refs/tags/v*`. Ruleset 28355459 protects `refs/heads/release`. Both restrict creation, updates and deletion, and grant the repository Admin role an always bypass. These are the calls used to create them.

```bash
for target in tag branch; do
    case "$target" in
        tag) name='Release tags'; ref='refs/tags/v*' ;;
        branch) name='Release branch'; ref='refs/heads/release' ;;
    esac
    jq -n --arg name "$name" --arg target "$target" --arg ref "$ref" '{
      name: $name, target: $target, enforcement: "active",
      bypass_actors: [{actor_type: "RepositoryRole", actor_id: 5, bypass_mode: "always"}],
      conditions: {ref_name: {include: [$ref], exclude: []}},
      rules: [{type: "creation"}, {type: "update"}, {type: "deletion"}]
    }' | gh api --method POST repos/ensemblr-hq/ensemblr/rulesets --input - --jq '{id,name,target,enforcement}'
done
```

## What this changes

- ADR 0068: releases build on GitHub, not on the developer's machines. `just release` no longer runs the build, and `packaging/release.sh` is gone. The part of ADR 0068 that says `.github/workflows/release.yml` is gone is reversed.
- ADR 0171: the signing secrets are also in the GitHub environment `release`. The run scripts `release` and `release-check` take no Infisical command, and the new `release-publish` takes none. The rule that only a release script gets the secrets now holds for the workflow's signing steps.
- ADR 0019: CI still compiles nothing for a pull request or a push to `master`; `ci.yml` runs `just ci` and nothing else. Besides the Sync server's workflow (ADR 0070), the release workflow is the only one that compiles. It runs on a tag, never on a pull request.
- ADR 0024: the AppImages build directly on a GitHub runner. For local builds, the Docker recipes use the same scripts.
- ADR 0219: hosted Mac jobs build and smoke-test both architectures.
- ADR 0220: the workflow assembles and verifies the feed and signed payloads before creating a draft. Publication and tap updates run separately.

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
