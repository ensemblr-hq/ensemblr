# The app ids are dev.ensemblr.concierge and dev.ensemblr.ensemblr

Amended by ADR 0218.

ADR 0037 gave Concierge the app id `dev.soldunov.concierge`, after the person who made it, and Ensemblr's channels later took `dev.soldunov.ensemblr` and `dev.soldunov.ensemblr-next`. Both apps now live in one public repository, `ensemblr-hq/ensemblr`, which `psoldunov/concierge` became. Ensemblr 0.2, the Electron app, moved to `ensemblr-hq/ensemblr-electron`.

## Decision

**The ids name the organization.** Every `dev.soldunov.` prefix becomes `dev.ensemblr.`, and nothing after the prefix changes:

| Was | Is |
| --- | --- |
| `dev.soldunov.concierge` | `dev.ensemblr.concierge` |
| `dev.soldunov.concierge.daemon` and the other Concierge ids under it | `dev.ensemblr.concierge.daemon` and so on |
| `/dev/soldunov/concierge`, the Linux UI's D-Bus object path | `/dev/ensemblr/concierge` |
| `dev.soldunov.ensemblr`, Ensemblr's Release channel | `dev.ensemblr.ensemblr` |
| `dev.soldunov.ensemblr-next`, Ensemblr's Dev channel | `dev.ensemblr.ensemblr-next` |

The id still covers everything ADR 0037 lists: the Wayland app id and X11 WM class, the desktop entries and icons, the D-Bus name, path and interface, the portal registrations, the browser's native messaging host, the Mac bundle ids and the launchd labels.

**Links name the new repository.** Flake references, package homepages, the server image's source label and the About pages point at `ensemblr-hq/ensemblr`. The server image is `ghcr.io/ensemblr-hq/concierge-server`, which the release workflow already derives from the repository's owner.

**Nothing migrates.** Neither app has had a release under the old ids, so the only installs are development builds, the same reasoning ADR 0037 gave.

## Considered options

- **Keep `dev.soldunov.*`.** The ids would name a person while the repository, the tap and the site name the organization.
- **Drop the Dev channel's `-next`.** The Dev channel needs an id of its own beside the Release channel's, and `ensemblr-next` already names its directories and its keyring service.

## Consequences

- ADR 0037's text is kept as the record; the ids in earlier ADRs read with the new prefix.
- Ensemblr's secrets carry over: the keyring service is the channel's `ensemblr` or `ensemblr-next`, not its app id.
- A development Mac keeps the old launch agents and login items until someone removes them. Run `launchctl bootout gui/$(id -u)/dev.soldunov.concierge.daemon` and delete `~/Library/LaunchAgents/dev.soldunov.concierge.daemon.plist`, and remove the old Ensemblr entries under System Settings, General, Login Items. Screen Recording, Accessibility and Automation grants were given to the old bundle ids, so the apps ask for them again.
- A development Linux desktop keeps its `dev.soldunov.*` desktop entries, autostart entries and icons, and Plasma keeps the Quick panel and kill switch shortcuts under the old ids, which reserves their keys. Remove them under System Settings, Shortcuts, or with:

  ```
  busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel unregister ss dev.soldunov.concierge quick-panel
  busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel unregister ss dev.soldunov.concierge.daemon kill-switch
  ```

- A browser set up by hand keeps a native messaging host manifest named `dev.soldunov.concierge.json`; the extension now asks for `dev.ensemblr.concierge`. Home Manager replaces its own on the next switch.
- The Firefox extension's id changes from `share@concierge.soldunov.dev` to `share@concierge.ensemblr.dev`. The extension isn't on addons.mozilla.org yet, so no installed copy depends on the old id except one loaded by hand, which has to be loaded again.
