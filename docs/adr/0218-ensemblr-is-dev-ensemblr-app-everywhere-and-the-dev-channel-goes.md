# Ensemblr is dev.ensemblr.app everywhere, and the Dev channel goes

Amends ADR 0106, ADR 0124, ADR 0127, ADR 0181, ADR 0196 and ADR 0216.

ADR 0216 gave Ensemblr's Release channel the id `dev.ensemblr.ensemblr` and its Dev channel `dev.ensemblr.ensemblr-next`. Ensemblr 0.2, the Electron app, shipped as `dev.ensemblr.app`, signed by the Developer ID team MSU5X4VMMP. Its updater installs a new bundle only when that bundle meets the running app's designated requirement, which names both the bundle id and the team (ADR 0220). An Ensemblr under any other id can't arrive through it.

The Dev channel (ADR 0106, ADR 0127) kept a build of the new app away from `~/Ensemblr` while Ensemblr 0.2 ran the agents that were building it. The Rust Ensemblr runs those agents itself now, and nothing ships from Dev.

## Decision

**Ensemblr's one id is `dev.ensemblr.app`.** It replaces `dev.ensemblr.ensemblr` everywhere ADR 0216 put it: the Mac bundle id, the Linux app id (the Wayland app id, the X11 WM class, the desktop entry and its icons), the D-Bus names, and the launchd and systemd labels built from it. Concierge keeps `dev.ensemblr.concierge`.

**The Dev channel goes.** No build uses `dev.ensemblr.ensemblr-next`, `~/Ensemblr-next`, the XDG name `ensemblr-next` or the `ENSEMBLR_NEXT_` prefix again. Installed builds keep these defaults: `~/Ensemblr`, the XDG config and runtime name `ensemblr`, the XDG data name `dev.ensemblr.app`, `~/Library/Application Support/Ensemblr`, the `ENSEMBLR_` prefix and the keyring service `ensemblr`. `ENSEMBLR_BUILD_CHANNEL` accepts only `release`.

**A local build never updates itself and uses a scratch root outside `~/Ensemblr`.** Without the compile-time release marker, `UpdatePolicy::Developer` applies (ADR 0127). Root, config and data are under `~/Library/Caches/dev.ensemblr.app.local/<checkout-hash>/` on macOS and `${XDG_STATE_HOME:-~/.local/state}/ensemblr-local/<checkout-hash>/` on Linux. The socket is at `/tmp/ensemblr-local-<uid>-<checkout-hash>/daemon.sock` on both platforms, in a private directory owned by the user. Shell environment changes leave this socket path stable. The daemon locks its data directory before opening the store, even when its socket is overridden. The local recipes use these defaults. Developer overrides may choose other scratch places or keyring services. The installed app's places and keyring service are protected. Tests and `just bench` use temporary places and keep secrets in memory.

On Linux, developer builds protect both the installed data folder, `${XDG_DATA_HOME:-~/.local/share}/dev.ensemblr.app`, and the 0.2 installer folder, `${XDG_DATA_HOME:-~/.local/share}/ensemblr`.

**Developer builds listen on Fleet TCP port 7363 by default.** Installed builds default to 7362.

**Inherited `ENSEMBLR_*` variables still mean nothing to the daemon.** It keeps removing them from every child process before it adds the Workspace variables the child needs (ADR 0106, ADR 0127). With one prefix left, no override shares a name with a Workspace variable (`ENSEMBLR_ROOT_PATH`, `ENSEMBLR_WORKSPACE_PATH`, `ENSEMBLR_PORT`, `ENSEMBLR_CONTROL_URL`, `ENSEMBLR_CONTROL_TOKEN` and the rest), and the daemon never exports an override.

## Considered options

- **Keep `dev.ensemblr.ensemblr` and ship a last Electron release that downloads the Rust DMG.** It needs a release from the archived `ensemblr-hq/ensemblr-electron`, and leaves two apps installed side by side.
- **Change only the Mac bundle id.** Ensemblr would have two ids for good, and the rule that an app's bundle id is its Linux app id (ADR 0216) would break for one of the two apps.
- **Keep Dev for local builds.** A second namespace to build and test for builds nobody installs. The scratch root gives a local build the same isolation.

## Consequences

- Electron users keep their macOS grants (Screen Recording, Accessibility, Microphone, Automation) and their login item. macOS keys those to the bundle id and the team, and both stay the same.
- Nothing migrates: no release shipped under `dev.ensemblr.ensemblr`. A development Mac or Linux desktop keeps the old ids' login items, launch agents, desktop entries and `ensemblr-next` keyring entries until someone removes them.
- Every reader of an `ENSEMBLR_NEXT_*` variable moves to its `ENSEMBLR_*` name: the tests, `just bench`, the fake Harness's settings and the justfile.
- `AGENTS.md`, the isolation rule in `docs/plan/ensemblr/README.md` and the user guide change with this.
