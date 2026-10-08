# Phase 11: Linux packaging: Nix flake, home-manager module, AppImage

- Linear: [THE-245](https://linear.app/theswisscheese/issue/THE-245)
- Milestone: M3 Linux release
- Depends on: [phase 4](phase-04-daemon-protocol-client.md),
  [phase 7](phase-07-linux-main-window.md)
- ADRs: 0003, 0010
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
