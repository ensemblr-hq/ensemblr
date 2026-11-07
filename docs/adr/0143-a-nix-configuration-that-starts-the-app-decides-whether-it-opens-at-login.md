# A Nix configuration that starts the app decides whether it opens at login

ADR 0081 reads whether the app opens at login from the system's own list, so Settings and the system agree. Neither app could tell when a Nix configuration was the one deciding. Ensemblr's switch wrote an XDG autostart entry next to the `ensemblr-ui.service` that home-manager's module installs, so a user could end up with the app starting twice, or turn the switch off and still have it start. Concierge labelled every Linux build that wasn't the AppImage as decided by home-manager, a build from source included, and on macOS it never looked at all.

## Decision

**The app asks the system whether Nix starts it, and then shows that instead of a switch.** `ensemblr-desktop`'s `login::nix` reads two places. On Linux it looks for the app's systemd user unit (`<service>-ui.service`) in `$XDG_CONFIG_HOME/systemd/user` or `/etc/systemd/user`; if that file resolves into `/nix/store`, Nix decides. A link to it in any `*.target.wants` folder means it is on. On macOS it looks for a launchd agent in `~/Library/LaunchAgents` or `/Library/LaunchAgents` whose program is under `/nix/store` and names this app's bundle (or its executable outside a bundle). The agent is on when it runs at load or is kept alive and isn't disabled. Both apps wrap their own login item in `NixOr`, which answers `DecidedBy::Nix` and ignores the switch while Nix decides.

**The home-manager modules always install the app's unit.** `ui.autostart` now only decides whether `graphical-session.target` wants it. With autostart off, the unit is still there, so the app still knows Nix decides, and the missing `.wants` link says it is off. A unit the user wrote by hand outside the store doesn't count.

**Settings shows the value behind a lock.** Where Nix decides, General's Open at login row says "Managed by your Nix configuration." and shows On or Off in a neutral pill with a lock (`settings_parts::locked_value`), with no switch. Concierge also names `programs.concierge.ui.autostart` on Linux.

## Considered options

- **A marker file the module writes.** It would say "Nix decides" directly, but it is one more file in the user's config that can drift from what systemd actually has. The unit and its `.wants` link are what start the app, so they are what the app reads.
- **Judge by the program's path.** An app running from `/nix/store` may still be started by its own XDG entry, and a Nix-built app may be started by nothing; the path says how it was installed, not who starts it.
- **A greyed-out switch.** It reads as a setting that is off or broken, not as one set somewhere else.

## Consequences

- With `ui.autostart = false`, `systemctl --user start ensemblr-ui` (or `concierge-ui`) still works, since the unit is installed.
- A Linux build of Concierge that is neither the AppImage nor started by Nix now reads as opening at login through nothing (`DecidedBy::Nothing`).
- On macOS, two channels' executables outside a bundle share a name, so a dev build run from cargo would read a Release channel's Nix agent as its own. Bundled apps have distinct names.
- Binary property lists aren't read; home-manager and nix-darwin write XML ones.
