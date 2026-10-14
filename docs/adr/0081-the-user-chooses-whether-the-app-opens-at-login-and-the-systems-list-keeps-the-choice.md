# The user chooses whether the app opens at login, and the system's list keeps the choice

The app opens at login on both platforms, and until now Concierge gave the user no say in it. ADR 0067 registers the Mac app as a login item on its first start and leaves the rest to System Settings. The AppImage (ADR 0024) writes `~/.config/autostart/dev.soldunov.concierge.desktop` and rewrites it on every start when it is missing or out of date, so removing it in the desktop's autostart settings only lasted until the next start. The home-manager module has `programs.concierge.ui.autostart`, which the app never mentioned.

## Decision

**Settings gets a General section with an Open at login switch.** General is first in the list, and Settings opens on it. The switch is about the app alone. The daemon's launchd agent and systemd unit still start at login, so Automations run with the app closed.

**The system's own list of what starts at login is the setting.** Concierge keeps no preference of its own. The switch reads the list each time the section is shown, since the user may have changed it in System Settings or in the desktop since, and a change writes to the list from a background thread.

**On macOS the switch registers or unregisters `SMAppService.mainApp`.** A change also writes the `concierge/login-item` file from ADR 0067, so no later start registers the app over the user's choice. If the user turned the app off in System Settings and the system reports it as needing approval, the switch is greyed out and names System Settings › General › Login Items & Extensions. The binary `just app` builds has no login item, and the pane says so.

**In the AppImage the autostart entry is the choice.** Turning the switch off removes the file, and turning it on writes it for the running AppImage. Once the AppImage's daemon unit is installed, a missing entry means the user turned it off, in Settings or in their desktop, so neither a start nor `--install` writes it back. An entry a desktop turned off in place, with `Hidden=true` or `X-GNOME-Autostart-enabled=false`, counts as off and is left as it is. A first install still writes the entry, and so does the first start after `--uninstall`. When the AppImage leaves the installation alone because something else made it (home-manager, `just daemon-start`, or an autostart folder linked from a dotfiles repository), the switch is greyed out.

**For the Nix package `programs.concierge.ui.autostart` decides.** The switch shows whether home-manager linked `concierge-ui.service` into `graphical-session.target.wants`, is greyed out, and names the option. A build from source shows the same.

## Considered options

- **A preference in Concierge's config that the login item and the installer obey.** That is a second record beside System Settings and the desktop's autostart list, and the two disagree as soon as the user changes one of them outside Concierge.
- **Writing `Hidden=true` into the AppImage's entry instead of removing it.** Desktops turn an autostart program off by deleting its file, and the AppImage would keep writing that file back. Treating a missing file as off covers both.
- **Running `systemctl --user disable concierge-ui` on a Nix install.** home-manager owns that link and puts it back at the next switch. Nix users already make this choice in their configuration.

## Consequences

- An AppImage autostart entry the user deletes by hand stays deleted. The switch brings it back, and so does `--uninstall` followed by a new start.
- Settings opens on General rather than Hotkeys. The menu bar's Keyboard Shortcuts item still opens Hotkeys.
- Nobody has yet confirmed on a logged-in Mac how macOS reports an app the user turned off under Open at Login: unregistered or needing approval. The switch shows what `SMAppService` reports either way.
