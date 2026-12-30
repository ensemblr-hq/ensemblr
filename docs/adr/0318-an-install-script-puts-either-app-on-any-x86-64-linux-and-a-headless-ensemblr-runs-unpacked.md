# An install script puts either app on any x86-64 Linux, and a headless Ensemblr runs unpacked

Applies to both apps. Builds on ADR 0024, ADR 0193 and ADR 0220.

On a Linux without Nix, Ensemblr was an AppImage to download, check, make executable and find a place for, with no menu entry and no `ensemblr` on `PATH`. A server had it worse: the only package without the app was Nix's `ensemblr-headless`, while the app reaches a server by running `ensemblr` from a login shell.

## Decision

**`install.sh`, at the root of the repository, installs from the last release for the current user, without root.** It takes the version from the release's `SHA256SUMS`, checks the AppImage against it and moves it into place only once its CLI has run. Each app lives in `~/.local/lib/<app>`, with its command in `~/.local/bin`.

**An app is its AppImage.** The updater replaces that file in place (ADR 0220), so the script is needed once. Ensemblr gets a menu entry from the script; Concierge's AppImage installs its own (`--install`). Without FUSE the script stops and says so.

**`--headless` unpacks Ensemblr's AppImage into a folder per version**, with a `current` link that the command and a systemd user unit go through. Minimal servers and containers often have no FUSE, and nothing on a server approves an update: an app shows the updates of its own Machine only. Running the script again updates it.

**An update never stops a daemon.** The old version's folder stays while a process runs from it, and the script says how to restart. The next run removes it.

**The script owns only what it wrote.** Its files carry a marker line. A command, menu entry or unit without it came from Nix or the user, so the script stops before it changes anything.

**It is served from `master`.** So the command works as soon as it merges, and a change to the script reaches users without a release. It must therefore always work with the last release.

## Considered options

- **An AppImage behind the systemd unit for `--headless`.** One layout for both, but it needs FUSE, or unpacks on every start of the CLI.
- **A tarball of the daemon and the CLI in each release.** A smaller download. It adds an asset that the release workflow, its checks and the publisher all have to know, for programs the AppImage already holds.
- **`.deb` and `.rpm` packages.** They need root, a repository per distribution and a second updater.
- **The script as a release asset, or from the `release` branch.** Both are better protected than `master`, but the command in the README would fail until the next release. Moving it to the `release` branch later only changes the URL.

## Consequences

- The unit's text is in the script as well as in `ensemblr-daemon.service`, because the AppImage doesn't hold it. `packaging/tests/install.sh`, part of `just ci`, compares them.
- The names of the AppImages and of `SHA256SUMS` are now an interface, like the update feed's.
- A headless install downloads the app too, about 80 MB, and keeps it unpacked.
- `ensemblr --version` calls a headless copy self-updating, as it does every release build.
