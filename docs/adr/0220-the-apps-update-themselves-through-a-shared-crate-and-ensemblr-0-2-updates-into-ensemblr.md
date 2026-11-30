# The apps update themselves through a shared crate, and Ensemblr 0.2 updates into Ensemblr

Amends ADR 0127 and ADR 0181. Amended by ADR 0221, which defines the hosted release and publication process.

ADR 0181 left the updater for later. The Bridge refuses to connect two apps of different versions, so until then the user keeps Concierge and Ensemblr in step by hand. ADR 0127 left copies built by Nix or Homebrew to those package managers.

Ensemblr 0.2 updates itself. On macOS it reads the GitHub Releases of `ensemblr-hq/ensemblr`, the name this repository took when 0.2 moved to `ensemblr-hq/ensemblr-electron`. It picks the highest `v*` tag and reads that release's `update-darwin-<arch>.json` (`{url, name, notes, pub_date}`). When `name` is newer than its own version, it hands the zip at `url` to Squirrel. Squirrel installs the new bundle only if it meets the running app's designated requirement: bundle id `dev.ensemblr.app`, team MSU5X4VMMP. On Linux, 0.2's AppImage replaces itself with the file `update-linux-x64.json` names. Ensemblr 0.2 ADR 0074 froze those names and that shape, because an installed copy can't learn new ones.

## Decision

**One shared crate, `crates/ensemblr-update`, updates each app, and each app's daemon runs it.** The daemon checks its own app's feed when it starts and every four hours. It downloads a newer version in the background, verifies it and stages it, and the app shows a Restart button. The daemon installs the update when the user clicks it. If the user quits the app instead, the daemon records the update and installs it the next time the daemon starts, before it serves anyone. The daemon does all of it itself, so no other process watches, signals or restarts it. If a turn is running when the user clicks, the app asks first. Installing swaps the bundle or the AppImage, and the old daemon shuts down and replaces itself with the new one through `exec`, so it keeps its process, its service and its environment. After a Restart, the new daemon opens the app again. A switch in Settings turns automatic updates off: no check, no download, no install.

The crate has no UI. Each app shows the update's state with words from its own catalogue (ADR 0212). The crate depends on neither app's crates (ADR 0102).

**The feed is the one Ensemblr 0.2 already reads.** Every `v<version>` release carries these assets for each platform and architecture it ships:

| Asset | Read by |
| --- | --- |
| `update-darwin-arm64.json`, `update-darwin-x64.json` | Ensemblr, and Ensemblr 0.2 on macOS |
| `update-linux-x64.json` | Ensemblr's AppImage, and Ensemblr 0.2's AppImage |
| `concierge-update-<platform>-<arch>.json` | Concierge |
| `<artifact>.minisig` | the updaters, beside every update zip and AppImage |

Every document has exactly Ensemblr 0.2's shape, and its `url` names an asset of the same release. The release workflow and `just release-publish` both verify the feed documents and their exact URLs (ADR 0221). Linux ships x64 only.

**A download is trusted only after two checks.** First, its minisign signature has to verify against the public key built into the app. The private key lives in Infisical beside the Apple secrets, with a copy in GitHub's `release` environment for the release workflow (ADR 0221). Second, on macOS, the staged bundle has to meet the installed app's designated requirement, the same check Squirrel makes. The signature's trusted comment has to name the exact asset, which carries the app, version and target, so an older signed artifact under a new name is refused. The swap is an atomic exchange. Where the file system can't do one, the app links to the download instead. A version that failed isn't offered again.

**A copy has to prove it starts before it is installed.** Before a swap, the daemon runs a self-check of the new copy and of the installed one. Each reports its version and the formats of every database its daemon opens. A copy that can't start on this machine fails there, and nothing is swapped. The new version has to be newer than the installed one. The daemon runs every check, and everything that changes the files or their marker, under its locks, and checks each copy's identity again just before the swap.

**An update rolls back only when the old and new versions use the same database formats.** Then either version can open every database, whichever user or instance of the install wrote it. The new daemon records each attempt to start. If it hasn't started serving within 60 seconds, it ends itself. If an attempt fails, the next start in the same boot puts the old copy back. A clean stop or a restart of the computer doesn't count as a failure. An update that changes a format never rolls back. If it was interrupted, the next start finishes it. While automatic updates are off, or that setting can't be read, the installed copy runs and the update waits. `EVENT_FORMAT` in each app is a number for developers to raise when a release must not roll back for another reason.

**The updater trusts only its own private files.** Its staging folder, with the marker and the attempts, has to belong to the user, and nobody else may have any access to it. The updater opens everything in it without following links. The new copy and the old one inside it only have to belong to the user, because the folder around them is private and the updater checks their contents. If anything there fails that check, the daemon changes nothing in it, says updates are blocked, and serves. Before it puts the old copy back, it checks that copy again: its signature and designated requirement on macOS, its recorded SHA-256 on Linux, and the version its own self-check reports, which has to be the one the update replaced. That rollback is the only way an update can lower the version. The check reads owners and permission bits, not macOS access control lists. It doesn't protect against a process that runs as the same user, or against anyone who can already replace the app.

**Ensemblr 0.2 updates into Ensemblr.** The Rust Ensemblr is `dev.ensemblr.app` (ADR 0218) and is signed by the same team, so these releases are also 0.2's next update: through Squirrel on macOS, through 0.2's own swap on Linux. No Electron release ships for it. The first launch after the hand-off opens the cutover review of ADR 0127, which adopts 0.2's projects and workspaces once the user confirms the plan. Ensemblr never writes 0.2's database or its Electron profile, so 0.2.6 can still be reinstalled. On Linux, both apps use the same `~/.config/ensemblr/config.json` (ADR 0106), so a Settings change in one also changes it for the other. Before Ensemblr changes that file for the first time, it saves a copy as `electron-config.json` in its data directory. 0.2 reports top-level keys it doesn't know, and its docs don't say whether it keeps them when it saves. Ensemblr 0.2's Canary copies read the `nightly` tag, which no release carries, and stay on their last nightly.

**The two apps tell each other about updates, and each installs its own.** Each app checks, installs, confirms and rolls back by itself. While both run the same version, the Bridge (ADR 0112) carries two hints between them. One names a version an app has seen, and the other app checks its own feed for it. The other names a version the user has chosen to install. An app that gets that hint installs the version at once if it has it ready, updates are on, no work is running and no desktop app is connected to its daemon. Otherwise it installs the version the next time its daemon starts, if it has it ready and updates are still on, and an open app shows its own Restart notice. An app that runs only in the tray or menu bar is still connected, so one click on Restart usually updates the other app too only when that app isn't running. A hint never skips a check or interrupts work. It also never closes an app, because that could lose text that wasn't sent. If one app's update fails, the other keeps its own, and the Bridge refuses to connect them until their versions match again. A missing, older or silent app never holds the other back.

**A copy the user can't replace gets a message, never an admin prompt.** If the user can't write to the folder that holds the app, or macOS runs it translocated from a disk image or the Downloads folder, the daemon downloads nothing. The app shows the new version with a link to its DMG, or asks to be moved to Applications. No part of the updater runs as root.

**Package managers keep their own copies.** Copies built by Nix or Homebrew still report `ManagedExternally` and never update themselves (ADR 0127). The casks in `ensemblr-hq/tap` install the release DMGs and declare `auto_updates true`, so the apps update themselves and `brew upgrade` leaves them alone. The Ensemblr cask moves from Ensemblr 0.2's DMG to the Rust one: 0.2 turns its updater off in a cask install, so the cask is how those users reach the Rust app. Concierge gets a cask of its own.

## Considered options

- **Sparkle 2 on macOS.** Its admin prompt for standard users is the best available. It has no Linux side, its tools aren't in nixpkgs (nixpkgs has Sparkle 1), and showing our own strings needs a custom user driver written against its Objective-C API.
- **Velopack.** One library for both platforms, with delta updates, but it replaces the DMG and notarization pipeline of ADR 0067 and needs .NET in the dev shell.
- **An admin prompt for standard users.** New code that runs as root, for users Squirrel never updated either.
- **SHA-256 alone on Linux.** Anyone who can write to the release can replace the AppImage and `SHA256SUMS` together.
- **A range of compatible versions on the Bridge.** One click usually updates both apps, and the Bridge keeps one exact version.
- **One transaction across both apps,** where both commit or both roll back. It was built first, and the council found that two apps on different versions would wait for each other forever, a failure in one app rolled back a working update in the other, and a removed app could block the one that was left.
- **Copying the database before each update, to restore it on a rollback.** The databases can be large, and copying them could take longer than the minute the new daemon has to start.
- **A watchdog process that restarts the daemon and rolls it back.** It was built first. It had to find, signal and restart another process through launchd or systemd and carry its paths and environment, and macOS's `lsof` doesn't show the locks it needed.
- **Confirming an update before it migrates a database.** Another user or instance of the same install could migrate its own database first, and no check between instances closed every gap.

## Consequences

- A DMG or AppImage from a release now updates itself, where ADR 0127 gave it no updater, and ADR 0181's in-app updater is this one. TSC-333's AppImage updater becomes part of it, shipped with Ensemblr's AppImage.
- `just release` pushes the tag. The workflow builds the DMGs, update zips and AppImages, signs the update zips and AppImages with minisign, writes the feed documents and leaves a verified draft. `just release-publish` verifies and publishes the draft, fast-forwards the release branch and bumps the tap’s casks (ADR 0221).
- The feed's names and shapes are frozen from the first release on, as 0.2's were.
- There are no delta updates. Each update downloads the whole zip or AppImage.
- An update that keeps every database format rolls back if its daemon doesn't start. A release that changes a format never rolls back, so if its daemon can't start, the user installs a fixed release by hand. A release that starts but misbehaves is fixed by the next release.
- If a copy passes its self-check but then fails before its own code runs, nothing rolls it back.
- Another user or instance can run the new version before it's confirmed. If it writes an event the old version can't read and the update then rolls back, the old version hides that Workspace or Task until the app updates again.
- The two apps can end up on different versions: one update fails, a turn is running, or one app has updates off. Each app still updates itself, and the Bridge works again once the versions match.
- Electron users on macOS 13 update into an app that won't open (ADR 0219).
