# Installing and releasing Ensemblr

The Nix package includes the daemon, CLI and app. Nix manages its updates.
Use the flake's `release` branch to follow the latest published release.
Releases also include an x86_64 AppImage for each app.

Local developer builds use checkout-specific scratch directories and the
`ensemblr-local` keyring service. Run `just ensemblr-app` to try one.

## Install from the master flake

Build the current `master` package without changing the profile:

```sh
nix build github:ensemblr-hq/ensemblr/master#ensemblr
./result/bin/ensemblr --version
./result/bin/ensemblr-daemon --version
```

For Home Manager, add the repository as an input and import its named module:

```nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    home-manager.url = "github:nix-community/home-manager";
    home-manager.inputs.nixpkgs.follows = "nixpkgs";
    ensemblr.url = "github:ensemblr-hq/ensemblr/master";
    ensemblr.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = { nixpkgs, home-manager, ensemblr, ... }: {
    homeConfigurations.me = home-manager.lib.homeManagerConfiguration {
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
      modules = [
        ensemblr.homeManagerModules.ensemblr
        {
          programs.ensemblr = {
            enable = true;
            daemon.extraPath = [ ];
            ui.autostart = true;
          };
        }
      ];
    };
  };
}
```

`programs.ensemblr.daemon.extraPath` adds command-line tools to the daemon's
`PATH`. `logLevel`, `portRange`, `daemon.environment`, `daemon.shell` and
`ui.autostart` cover the remaining service settings. A Home Manager switch leaves a running
daemon and app on their current binaries. The new store path takes effect when
each process next starts.

On NixOS, the other Machines in a Fleet reach this one only once its firewall
lets the Fleet's port through, and a Home Manager module can't open it. Add
`ensemblr.nixosModules.ensemblr` to the system configuration and set
`programs.ensemblr.fleet.openFirewall = true;`. That opens TCP 7362, the
Release channel's port. Set `programs.ensemblr.fleet.port` as well when the
Environment's Fleet settings move it.

Each Workspace gets one port, `ENSEMBLR_PORT`, for its dev servers. It comes
from 41000-41999 unless the Home Manager module sets
`programs.ensemblr.portRange = { from = 50000; to = 50999; };`, which hands
the daemon `ENSEMBLR_PORT_RANGE`. New Workspaces get ports from that range,
and a Workspace keeps the port it already has. To reach those dev servers from
other devices on NixOS, set `programs.ensemblr.portRange.openFirewall = true;`
in the system module, with the same `from` and `to`. Without them it opens
41000-41999.

Ensemblr 0.2 has package priority 5 and this package has priority 6. If both
are present during cutover, the old profile command still wins. Run the new
CLI by flake reference until cutover is complete:

```sh
nix run github:ensemblr-hq/ensemblr/master#ensemblr-cli -- --version
```

## Cut over from Ensemblr 0.2

Quit Ensemblr 0.2 before scanning or applying a plan. The daemon checks for
a running copy on macOS and Linux. The legacy config is
`~/.config/ensemblr/config.json` on both systems. If the config paths
differ, apply imports supported missing keys and keeps existing settings.

In the app, choose **Move from Ensemblr 0.2…**, then select the old root in
the folder picker. Review the plan before starting the move.

1. Preview the plan for the suggested root, usually `~/Ensemblr`. If the
   suggestion is missing or you used a different root in 0.2, append
   `--root /absolute/path/to/old/root`.

   ```sh
   nix run github:ensemblr-hq/ensemblr/master#ensemblr-cli -- cutover --dry-run
   ```

2. Check the config changes, adoptable Workspaces, skipped items and
   resumable Sessions in the report. The report also lists Board layout,
   pins and tabs that cannot be migrated from documented files.

3. Run cutover with the same `--root` option if you supplied one. Check
   the source root and the fresh plan, then type `yes` once to confirm both.
   If the source changes between review and apply, the daemon refuses the
   plan before writing.

   ```sh
   nix run github:ensemblr-hq/ensemblr/master#ensemblr-cli -- cutover
   ```

4. Start the release app from the Nix package. Remove Ensemblr 0.2 from the
   profile only after its Projects and Workspaces appear in the new app.

The cutover reads `config.json`, git metadata, files and Harness session
stores. It does not open Ensemblr 0.2's SQLite database, run repository
scripts, or delete anything under `~/Ensemblr`. Repeating the command adopts nothing a
second time.

## Roll back

Stop the release app and `ensemblr-daemon.service`, then start Ensemblr 0.2
again. Cutover leaves the old database, repositories, worktrees and config in
place, so the old app can use them. Keep the new daemon's data until QA is
finished; deleting it is unnecessary for rollback.

If Home Manager installed the release build, disable
`programs.ensemblr.enable` and switch the profile. A switch does not terminate
the running release processes, so stop them before reopening Ensemblr 0.2.

## Build the macOS artifacts

The Mac build produces one architecture per run. Use `arm64` on Apple silicon
and `x64` on an Intel Mac or from a dev shell whose pinned Rust toolchain has
the `x86_64-apple-darwin` standard library:

```sh
just ensemblr-bundle arm64
just ensemblr-dmg arm64
just ensemblr-zip arm64
```

The release outputs are `target/macos/Ensemblr.app`,
`Ensemblr-<version>-arm64.dmg` and `Ensemblr-<version>-darwin-arm64.zip`.
Use `x64` for the Intel artifacts. Both apps require macOS 14 or later.
Ensemblr uses `dev.ensemblr.app` and Concierge uses `dev.ensemblr.concierge`.
The only accepted build channel is `release`.
The bundled CLI is `Contents/MacOS/ensemblr-cli`. If you added your own
symlink for the `ensemblr` command, point it to that file after updating.

Without `APPLE_SIGNING_IDENTITY`, `just ensemblr-bundle` signs ad hoc for a
local test. The ad hoc bundle still has the Release identity and uses the
installed app's places by default. It can reach the installed app and its
data.

To test in isolation, launch the bundle executable directly with a fresh
directory and a separate keyring service:

```sh
scratch="$(mktemp -d /tmp/ensemblr-release.XXXXXXXX)" &&
  env -u ENSEMBLR_ROOT -u ENSEMBLR_CONFIG_DIR -u ENSEMBLR_DATA_DIR \
    -u ENSEMBLR_LOG_FILE \
    ENSEMBLR_DIRS="$scratch" \
    ENSEMBLR_SOCKET="$scratch/daemon.sock" \
    ENSEMBLR_KEYRING_SERVICE="ensemblr-release-test-${scratch##*.}" \
    target/macos/Ensemblr.app/Contents/MacOS/Ensemblr
```

Never register this bundle's launchd agent on a machine with an installed
copy.

A release uses the existing Apple credential variables and runs the steps
in this order:

```sh
just ensemblr-bundle arm64
just ensemblr-notarize target/macos/Ensemblr.app
just ensemblr-dmg arm64
just ensemblr-notarize target/macos/Ensemblr-<version>-arm64.dmg
just ensemblr-zip arm64
```

The ZIP contains the already notarized and stapled app, so it is created
after the app notarization. `APPLE_API_KEY_PATH`, `APPLE_API_KEY_ID` and
`APPLE_API_ISSUER` authenticate with the notary service. A local Mac can use
`CONCIERGE_NOTARY_PROFILE` instead. `APPLE_TEAM_ID` makes the signing check
reject a certificate from another team.

Published DMGs and AppImages use the release update feeds. The Ensemblr
feeds retain the names used by Ensemblr 0.2. The Homebrew casks install the
same self-updating DMGs. Nix manages its own builds.

## The repository

The repository moved from `psoldunov/concierge` to `ensemblr-hq/ensemblr`,
and Ensemblr 0.2 moved to `ensemblr-hq/ensemblr-electron`. A clone made
before the move still pushes and pulls through GitHub's redirect. Point it at
the new name on each Machine:

```sh
git remote set-url origin git@github.com:ensemblr-hq/ensemblr.git
```

## Release gate

Run the gate from the exact pushed commit that will receive the
`v<version>` tag shared by Ensemblr and Concierge:

1. `just signoff` and `just mac-signoff` pass on that commit. `just check`
   covers both applications; CI still compiles nothing.
2. `nix build .#ensemblr -L` passes its install check. Inspect the closure for
   rustc, Cargo and the C compiler, evaluate the Home Manager module, and
   smoke-test the daemon, CLI and app with HOME, XDG directories, runtime
   directory and Ensemblr places redirected under one temporary directory.
3. `just bench` passes every ADR 0108 budget on a release build. Record the
   report in `docs/plan/ensemblr/bench/phase-17.md`.
4. `just ui-snapshots` passes twice, byte for byte, at every required size,
   theme and window chrome. Run each live Harness test and the live GitHub
   test with the intended release binaries.
5. Copy a real 0.2 root into a temporary directory with `rsync`, then run the
   dry run and apply in an isolated Release installation. Pass the copy
   with `--root`. Confirm a second apply is empty and that the
   original root has not changed.

After both signoffs pass, run `just release` to push the tag. GitHub Actions
builds both apps and creates a draft release. Check the draft's notes and
assets, then run `just release-publish` to verify the uploaded assets and
publish the release.
