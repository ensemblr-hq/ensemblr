# Phase 11: Linux packaging: Nix flake, home-manager module, AppImage

- Linear: [THE-245](https://linear.app/theswisscheese/issue/THE-245)
- Milestone: M3 Linux release
- Depends on: [phase 4](phase-04-daemon-protocol-client.md),
  [phase 7](phase-07-linux-main-window.md)
- ADRs: 0003, 0010, 0024, 0025
- Code: all Linux binaries, `flake.nix`, `nix/`

## Goal

Linux users install Concierge from the Nix flake or an AppImage and get the
daemon at login and the UI in the tray.

## Work

- Flake packages for `concierge-daemon`, `concierge-linux` and
  `concierge-cli`.
  They build from source at the flake's own revision; there is no release
  channel in Nix. Users who want a release download the AppImage.
  `docs/linux-install.md` covers the flake and the module.
- A home-manager module that runs the daemon as a systemd user unit and starts
  the UI with the graphical session.
- An AppImage for everyone not on Nix. On first run it installs its own
  systemd user unit and an autostart entry. It bundles what GPUI needs and
  leaves the Vulkan loader and GPU drivers to the host.
- The unit's environment has to find `claude`: import the login shell's
  `PATH`, or let the user set it.
- Daemon and UI versions: the UI tells the user when it is newer or older than
  the running daemon. A daemon upgrade waits for running Tasks or resumes them
  afterwards.
- A release workflow that builds the AppImage and publishes it to GitHub
  Releases with checksums.

## Done when

- On fresh NixOS, Fedora and Ubuntu 24.04 VMs, an install ends with the daemon
  running after login, the tray icon visible, and a Chat working once the user
  has run `claude /login`.

## What was built

- `nix/concierge.nix`, the flake's packages and the home-manager module in
  `nix/home-manager.nix`, documented in `docs/linux-install.md`. The daemon's
  unit has one template, `crates/concierge-daemon/systemd/concierge-daemon.service`,
  which the Nix package, the home-manager module, `just daemon-start` and the
  AppImage all fill in.
- The AppImage, built by `packaging/appimage/build.sh` on Ubuntu 24.04 with
  rustup (ADR 0024): `just appimage` on the release runner, `just
  appimage-docker` anywhere with Docker. linuxdeploy, appimagetool and the
  type-2 runtime are pinned by URL and SHA-256. `AppRun` starts the app, or
  the daemon with `daemon`, or the CLI with `cli`. It bundles libxkbcommon and
  what it needs, and leaves the GPU stack, libxcb, libwayland-client and
  libpipewire to the host. The first build was 23 MB.
- `concierge-linux`'s `install` module: started from an AppImage, the UI
  installs the daemon's unit, the autostart entry, the desktop entries (the
  daemon's hidden one and "Send to Concierge" included) and the icon, then
  runs `systemctl --user enable --now` and `update-desktop-database` on the
  applications directory (best effort). Later starts rewrite the files when
  the AppImage moved or changed version, and leave an installation made
  another way alone. `--install` replaces whatever is there; `--uninstall`
  stops the daemon and removes only what the AppImage wrote. A failure shows
  in the Main window.
- `.github/workflows/release.yml`: on a `v*` tag, checks the tag against the
  workspace version, builds the AppImage and publishes it with `SHA256SUMS`.
- Daemon and UI versions (ADR 0025). `concierge-client` keeps the version in
  the daemon's welcome (`Client::daemon_version`). The Main window compares it
  with its own: an older daemon gets the notice "Concierge was updated.
  Restart its background service to finish." with "Restart when idle" and
  "Restart now"; a newer daemon says the app is older. A daemon on another
  protocol version says which side is older, and for an older daemon the
  button runs `systemctl --user restart concierge-daemon.service`.
- `Request::RestartWhenIdle { now }` and `CancelRestart`. The daemon exits
  with status 75 once no Task is working or waiting for an answer (at once
  with `now`), and `Restart=on-failure` in the unit template starts the new
  binary. Running turns end as interrupted and each Task resumes with its
  next message. `concierge daemon restart [--now] [--cancel]` does the same
  from a terminal. Nothing else restarts a running daemon: the home-manager
  unit uses `X-SwitchMethod=keep-old` and the AppImage installer never
  restarts it.

Still open:

- The VM checks under "Done when", including whether bubblewrap can bind
  `concierge-sandbox-init` from the AppImage's FUSE mount on Ubuntu 24.04.
- A first real release run.
