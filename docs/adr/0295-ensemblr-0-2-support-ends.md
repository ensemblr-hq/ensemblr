# Ensemblr 0.2 support ends

Applies to Ensemblr. Amends [ADR 0106](0106-ensemblr-keeps-its-own-root-and-config-until-cutover.md), [ADR 0107](0107-ensemblr-0-2s-files-on-disk-keep-working.md), [ADR 0127](0127-a-build-knows-its-channel-and-update-owner-and-release-cutover-applies-only-a-reviewed-plan.md), [ADR 0220](0220-the-apps-update-themselves-through-a-shared-crate-and-ensemblr-0-2-updates-into-ensemblr.md), [ADR 0226](0226-workspace-names-use-readable-words.md) and [ADR 0231](0231-keep-the-macos-bundle-name-and-relaunch-after-ensemblr-0-2.md).

The 0.3 releases carried a cutover that adopted Ensemblr 0.2's Projects, Workspaces and Sessions, and a packaging hand-off that let 0.2 update itself into the new app. The people who actively used 0.2 have most likely upgraded by now, and the cutover alone was about 14,700 lines across six crates, their tests and eleven languages.

## Decision

**Nothing migrates from Ensemblr 0.2 any more.** Someone still on 0.2 installs the current version and adds their Projects by hand.

Gone:

- The cutover: the daemon's scan and apply, `ensemblr cutover`, the review screen, its palette and menu command and its protocol messages. `PROTOCOL_VERSION` goes to 97. The daemon no longer copies `config.json` to `electron-config.json`.
- The hand-off in packaging: the ShipIt relaunch helper, the desktop executable passing an `ensemblr` invocation on to `ensemblr-cli`, and the package priority over 0.2 in `nix/ensemblr.nix`.
- The readers of old forms that no release wrote: queued messages without a prompt id, question replies without a request id, English state labels in the Issues layout, a Linear script with the old AppImage arguments, and Concierge's move from `account.json`.
- The repair at startup of hyphenated and branch-derived Workspace names (ADR 0226), which only 0.3.0 wrote.

**The one thing kept is the record of an adopted root.** A root that came through the cutover holds content of its own. The cutover wrote `cutover-applied` in the data directory, naming that root, and the setup wizard's root check still reads it: the named root passes, any other root with unmanaged content is refused, and a missing or unreadable file counts as not adopted.

**The macOS release checks the installed 0.3 app's requirement.** The updater accepts a bundle only if it meets the running app's designated requirement, so the release checks `Ensemblr.app` against that one instead of naming 0.2.6. It is the same rule 0.2.6 had: the bundle id `dev.ensemblr.app` and the team.

The update feed's format and the 23 asset names stay, since the 0.3 apps read the same documents. The files of ADR 0107, a single-string `run` and the `ui.theme` fallback are current forms and stay.

## Considered options

- **Keep the cutover for one more release.** It keeps the code and its translations to serve installs that have had every 0.3 release to move.
- **Stop publishing to 0.2's feed names.** The 0.3 apps read the same names, so this would break their updates too.

## Consequences

- A 0.2 install that still updates itself gets this build with no migration. On macOS it doesn't open again by itself.
- On macOS, `Contents/MacOS/ensemblr` now starts the app, because the default volume ignores case. A symlink or a saved Linear script that used it has to point at `ensemblr-cli`. v0.3.0 and v0.3.1 put the command-line tool at that path, and the notes of v0.3.2 said the path would keep working.
- Someone who updates from 0.3.0 straight to this build keeps the hyphenated Workspace names it wrote.
- Files the cutover left in the data directory stay where they are.
