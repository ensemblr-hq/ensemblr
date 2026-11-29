# The app id is dev.soldunov.concierge

Superseded by ADR 0216: the app id is now `dev.ensemblr.concierge`. The text below is kept as the record of the earlier decision.

Concierge's app id was `com.theswisscheese.concierge`. It is now `dev.soldunov.concierge`, and the daemon's is `dev.soldunov.concierge.daemon`. The id names Concierge to the desktop: the Wayland app id and X11 WM class of its windows, its desktop entries and icon, the D-Bus name, object path and interface the Linux UI serves (ADR 0020), the id the UI and the daemon register with the portals (ADR 0022), and the Mac app's bundle id. Philipp Soldunov (GitHub `psoldunov`) made Concierge. The workspace's Cargo `authors` and the Mac app's copyright line name him.

Nothing moves what the desktop kept under the old id. Concierge hasn't had a release, so the only installs are development builds, and migration code would run for nobody but the developers.

## Considered options

- **Migrating on the first start under the new id.** The app and the daemon would carry over the global shortcuts Plasma keeps by app id, the AppImage would remove its own files under the old name, and the Main window would point out desktop entries the desktop copied. That becomes worth building once a release has users whose installs would lose something.

## Consequences

- A development install keeps what the desktop stored under the old id until someone removes it. On Plasma, `kglobalshortcutsrc` keeps the Quick panel under `[com.theswisscheese.concierge]` and the Computer use kill switch under `[com.theswisscheese.concierge.daemon]`, and kglobalaccel keeps their keys reserved for the old id. The same shortcuts under the new id get no keys, and a kill switch without keys makes Computer use refuse to start. Remove the old ones under System Settings, Shortcuts, or with:

  ```
  busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel unregister ss com.theswisscheese.concierge quick-panel
  busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel unregister ss com.theswisscheese.concierge.daemon kill-switch
  ```

- An AppImage started before the change wrote `com.theswisscheese.concierge.desktop` to `~/.config/autostart` and `~/.local/share/applications`, `com.theswisscheese.concierge.daemon.desktop` to the latter and `com.theswisscheese.concierge.svg` to the hicolor icons. `--uninstall` from a newer AppImage doesn't remove them, so delete them by hand, along with any copy Plasma made of the old desktop entry in `~/.local/share/applications`.
- The first release needs no migration either, as long as it comes after this change.
