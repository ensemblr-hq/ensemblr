# Releases build the AppImage on Ubuntu 24.04, outside Nix, on a tag push

Amended by ADR 0221: the AppImage builds in `.github/workflows/release.yml` again, on a GitHub runner, with the scripts below.

Amended by ADR 0068 and ADR 0221. Both apps’ AppImages now build directly on an Ubuntu 24.04 GitHub runner. The workflow leaves a draft with both AppImages. The Ubuntu baseline and the developer’s container build still apply.

ADR 0010 ships Linux as a Nix flake and an AppImage. Phase 11 adds the release workflow that builds the AppImage and publishes it to GitHub Releases with checksums. Two earlier rules stand in its way. ADR 0019 says CI compiles nothing, and AGENTS.md says every tool comes from the Nix dev shell, never from rustup.

## Decision

`.github/workflows/release.yml` is the one workflow that compiles. It runs only when a tag matching `v*` is pushed, never for a pull request or a push to `master`, and builds x86_64 only. It has three jobs, and only the last can write to the repository:

1. `signoff` checks that the tag is `v` followed by `workspace.package.version` in `Cargo.toml`, and that the tagged commit carries a successful `just check (Linux)` status from `just signoff` (ADR 0019). Without one the release stops here, so the gates that CI doesn't run have passed on every released commit.
2. `build` installs the build dependencies with apt, runs `just appimage`, writes `SHA256SUMS` and uploads both as a workflow artifact. Its token can only read, and it is the only job that runs a third-party action or the build.
3. `publish` downloads the artifact, checks the checksums and creates the release with `gh release create --verify-tag`, using the workflow's `GITHUB_TOKEN` with `contents: write`.

The AppImage is built outside Nix, on Ubuntu 24.04, with the Rust toolchain rustup installs from `rust-toolchain.toml`. A Nix-built binary loads its interpreter and libraries from `/nix/store`, which other distributions don't have, so the flake's build can't be repackaged. The AppImages need glibc 2.39 or later, as provided by Ubuntu 24.04, Debian 13 and Fedora 40. Each AppRun checks the host version before starting an app binary. The build checks that no packaged ELF object requires a newer glibc version than its AppRun declares. `packaging/appimage/build-deps.sh` installs the dependencies and `packaging/appimage/build.sh` builds; `just appimage-docker` runs the same two scripts in an `ubuntu:24.04` container, so a developer on NixOS gets the same build. AGENTS.md's rule against rustup is about developer machines and stays as it is.

`build.sh` downloads pinned releases of linuxdeploy, appimagetool and the static type-2 AppImage runtime and refuses any download whose SHA-256 differs from the one in the script. `build-deps.sh` does the same for `rustup-init` on a machine without rustup, such as the Docker container; GitHub's runner comes with rustup. linuxdeploy copies the binaries and the libraries they link into the AppDir, minus its excludelist. The AppImage also leaves the GPU stack (the Vulkan loader, libGL, libEGL, libdrm, libgbm) and libpipewire to the host, and the script fails if any of them ends up bundled. A bundled libpipewire would load the host's SPA plugins, which are built against the host's own copy.

On first start the AppImage installs itself: the daemon's systemd user unit from the same template every other install uses, a login autostart entry, desktop entries and the icon. Every later start checks those files and rewrites them when the AppImage moved or changed version. Files the AppImage didn't write mean Concierge is installed another way, through home-manager or `just daemon-start`, and a start leaves them alone. Installing never restarts a daemon that is already running.

## Considered options

- **Build the AppImage from the Nix package** with `nix bundle` or by patching the store paths out. The result still carries Nix's glibc, which then has to load the host's GPU drivers, and those are built against the host's glibc. That is the same problem `docs/linux-install.md` describes for Nix on other distributions.
- **Build on every push to `master`, or on pull requests**, and publish only on tags. That brings back the cost and the full disks ADR 0019 removed, for artifacts nobody downloads.
- **A self-hosted or local release build**, uploaded by hand. It skips GitHub's runner, but a release would then depend on whichever machine built it. A public runner and a pinned base image make a release reproducible from its tag.

## Consequences

- AGENTS.md's CI paragraph names this exception. CI still runs only `just ci`, and ADR 0019 still holds for everything except releases.
- Nothing in CI checks that the AppImage builds before a tag is pushed. Run `just appimage-docker` when a change touches native dependencies. A tag on a commit without a Linux signoff fails the release; run `just signoff`, then push the tag again (delete the remote tag first).
- A new native dependency has to be added in two places: the dev shell (`nix/devshell.nix`, `nix/concierge.nix`) and `packaging/appimage/build-deps.sh`.
- Bumping linuxdeploy, appimagetool or the runtime means updating the URL and the checksum together in `build.sh`.
- The AppImage needs `fusermount3` on the host, or `APPIMAGE_EXTRACT_AND_RUN=1`. The unit and autostart entry it installs keep that variable when the AppImage ran with it.
