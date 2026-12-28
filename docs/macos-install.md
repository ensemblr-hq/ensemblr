# Installing Concierge on macOS

For Ensemblr, see [its guide](guide/ensemblr/README.md#macos).

Concierge on a Mac is one app, `Concierge.app`. It holds the menu-bar app, the daemon that runs in the background as a launchd agent, and the terminal client `concierge`. The daemon starts the Task's Harness, Claude Code, Codex or Pi, so at least one of them has to be installed and signed in, on your login shell's `PATH`. It needs macOS 14 or later, on Apple silicon or Intel.

## Installing

1. For Apple silicon, download `EnsemblrConcierge-<version>-arm64.dmg`. For Intel, download `EnsemblrConcierge-<version>-x64.dmg`. Both are on GitHub Releases with `SHA256SUMS`.
2. Open the DMG and drag Concierge onto Applications.
3. Open Concierge from Applications.

The release is signed with a Developer ID and notarized, so it opens without a Gatekeeper warning.

To install with Homebrew instead:

```sh
brew install --cask ensemblr-hq/tap/concierge
```

Concierge updates itself, so the cask is marked `auto_updates true`: a plain `brew upgrade` skips a copy that is already current but still replaces one older than the tap's version. `brew upgrade --cask concierge` upgrades an older copy. `--greedy` also checks auto-updating casks, but it won't upgrade a copy whose recorded version equals the tap's. `brew uninstall --cask concierge` quits the app, stops the daemon's launchd agent and removes the app, and `--zap` also deletes `~/Library/Application Support/Concierge` and the logs. A leftover entry under System Settings › General › Login Items & Extensions after `--zap` can be removed there.

On its first start the app sets up two things, and macOS shows a notification that Concierge added items that can run in the background:

- The daemon's launchd agent, `dev.ensemblr.concierge.daemon`. It starts the daemon right away and again at every login.
- Concierge itself as a login item. At login it starts in the menu bar without opening a window.

Both show in System Settings › General › Login Items & Extensions: the app under Open at Login, the daemon under Allow in the Background. Turn either off there and Concierge leaves it off. With the daemon turned off, the app says so and tells you where to turn it back on.

The Open at login switch in Concierge's Settings › General turns the app's login item on and off as well. The daemon keeps starting at login either way, so Automations still run while the app is closed.

The terminal client is `/Applications/Concierge.app/Contents/MacOS/concierge`; neither the DMG nor the cask puts it on your `PATH`. To share from other apps, turn on Concierge's Share extension as [the Quick panel page](guide/concierge/quick-panel.md#on-macos) describes.

The app updates itself: when a version is ready, choose **Restart to update** in the notice or in Settings › General. To update by hand, download the new DMG and drag the app onto the old one. The permissions you granted it, such as Screen Recording, stay granted.

## Logs

The daemon writes to `~/Library/Logs/Concierge/daemon.log`, which Settings › Diagnostics names too. The app's own log isn't kept. To read it, quit Concierge from the menu-bar icon and start it from a terminal:

```sh
CONCIERGE_LOG=debug /Applications/Concierge.app/Contents/MacOS/concierge-app
```

## Removing it

Quit Concierge from the menu-bar icon, stop the daemon, and drag the app from Applications to the Bin:

```sh
launchctl bootout gui/$(id -u)/dev.ensemblr.concierge.daemon
```

Concierge's data stays in `~/Library/Application Support/Concierge`. Delete that folder to remove your Tasks and Projects too. The app's own settings are in `~/.config/concierge` and `~/.local/state/concierge`.

## Building it yourself

In the dev shell on a Mac, `just bundle` builds `target/macos/Concierge.app` and signs it ad hoc, and `just dmg` packs it into a DMG. An ad hoc build runs on the Mac that built it, but macOS forgets the permissions it was granted every time you rebuild it. ADR 0067 describes the bundle, signing and notarization.

A development daemon from `just daemon-start` uses the same launchd label as the app's agent. Run `just daemon-stop` before you try a bundled build.
