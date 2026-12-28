# Keep the macOS bundle name and relaunch after Ensemblr 0.2

Amended by [ADR 0292](0292-ensemblr-0-2-support-ends.md): the relaunch script, cutover's recognition and the old `ensemblr` name's hand-over are gone.

Amends ADR 0193 and ADR 0220.

Ensemblr 0.2.6's ShipIt ignores the top-level name in the update ZIP when
choosing whether to rename a standard install. It uses the new bundle's
`CFBundleExecutable`. This turned `Ensemblr.app` into `ensemblr-app.app`.
On macOS 11 and later, ShipIt starts a fresh copy of itself from inside the
installed bundle to open the new app. The Rust bundle did not carry that
executable. These are the [installer's name rule] and the [relaunch path]
from the Squirrel version shipped by Electron 44.4.5.

[installer's name rule]: https://github.com/Squirrel/Squirrel.Mac/blob/8d808803bc89ec0e2aa1450474856dfee3b00c6b/Squirrel/SQRLInstaller.m#L550-L568
[relaunch path]: https://github.com/Squirrel/Squirrel.Mac/blob/8d808803bc89ec0e2aa1450474856dfee3b00c6b/Squirrel/ShipIt-main.m#L154-L210

## Decision

The macOS bundle starts the desktop executable `Ensemblr`. Its CLI is
`ensemblr-cli` inside the bundle because the default macOS volume treats
`Ensemblr` and `ensemblr` as the same name.
The default SSH command tries the new bundle path before searching the
login shell's `PATH` or the old bundle path. When invoked as `ensemblr`,
the desktop executable passes control and its arguments to the bundled CLI.

Cutover recognizes the new Rust bundle by its daemon and CLI and checks
that it has no Electron Framework. Older Rust executable names still
identify those builds. A live app the probe cannot identify blocks cutover.

The bundle carries a relaunch script at the paths used by 0.2.6's ShipIt.
The script hands its own bundle to Launch Services on a valid relaunch
request and rejects requests for other bundles. A launchd invocation without
a relaunch request exits successfully so launchd does not retry the retired
updater. The script is sealed as a bundle resource. The ZIP layout, feed and
designated requirement stay the same.

`just bundle` builds a Release copy of Concierge, as `just ensemblr-bundle`
does for Ensemblr. Concierge keeps its existing app id, data, socket and
keyring service. Cargo developer builds and packages owned by Nix retain
their own update policies.

## Consequences

- An update from a standard `Ensemblr.app` keeps that name. A copy already
  installed as `ensemblr-app.app` needs a manual move or replacement.
- On a case-insensitive volume, saved commands that invoke the old bundled
  `ensemblr` name still reach the CLI.
- For a local bundle to install release updates, it needs the release
  signing identity. An ad hoc signature pins the build's code hash.
- Release checks verify the executable name and relaunch helper in the
  unpacked ZIP.
