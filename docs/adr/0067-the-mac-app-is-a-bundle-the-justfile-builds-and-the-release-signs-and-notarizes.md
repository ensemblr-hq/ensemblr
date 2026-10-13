# The Mac app is a bundle the justfile builds, and the release signs and notarizes it

ADR 0010 ships the Mac app as a `.app`, signed with a Developer ID and notarized, that carries the daemon's launchd agent. Since ADR 0063 the Mac app is the GPUI app, so there is no Xcode project to build that bundle. ADR 0063 also left two things for phase 16: the Share extension, and starting at login through `SMAppService.mainApp`. Until now the daemon ran on a Mac only as the development agent `just daemon-start` loads.

## Decision

**The justfile builds the bundle from the release binaries.** `just bundle` runs `packaging/macos/bundle.sh` and then `packaging/macos/sign.sh`, and leaves `target/macos/Concierge.app`:

```
Contents/Info.plist                     packaging/macos/Info.plist
Contents/MacOS/concierge-app            the app, CFBundleExecutable
Contents/MacOS/concierge-daemon
Contents/MacOS/concierge-sandbox-init
Contents/MacOS/concierge-computer-use-mcp
Contents/MacOS/concierge                the terminal client (ADR 0036)
Contents/Resources/Concierge.icns
Contents/Library/LaunchAgents/dev.soldunov.concierge.daemon.plist
```

Every program sits in `Contents/MacOS`, because the daemon looks for `concierge-sandbox-init`, `concierge-computer-use-mcp` and `concierge` next to its own binary. The icon is the Linux app's SVG, which is already drawn on the macOS icon grid. resvg, from the dev shell, renders it at every size and `iconutil` packs the sizes. The build runs in the dev shell, which links Rust binaries against the system's libraries only, and `bundle.sh` refuses a binary that names a library in `/nix/store`. It builds for the Mac it runs on, and the release builds arm64.

**The app starts without a Dock icon.** `Info.plist` sets `LSUIElement`, and the app turns the Dock icon on when it opens the Main window, as ADR 0063 already does for `--hidden`. Every start on macOS now launches this way, the unbundled build included, so a start that opens no window never shows the icon.

**Signing uses the hardened runtime, with no App Sandbox and no entitlements.** `sign.sh` signs the four helpers first, each under an identifier of its own: `dev.soldunov.concierge.daemon`, `.sandbox-init`, `.computer-use-mcp` and `.cli`. Then it signs the app, whose identifier is its bundle id. Nothing needs a hardened-runtime exception. The app loads no library from outside the system and compiles no code at run time, and Screen Recording and Accessibility are permissions the user grants, not entitlements. Without `APPLE_SIGNING_IDENTITY`, `sign.sh` signs ad hoc. With `APPLE_TEAM_ID` set, it refuses a program signed by any other team. A release signs every program with the same Developer ID and the same identifier each time, so its designated requirement stays the same and the permissions a user granted carry over to the next version (ADR 0010).

**The bundle's agent is the development agent's plist, pointed into the app.** `bundle.sh` copies `crates/concierge-daemon/launchd/dev.soldunov.concierge.daemon.plist`, removes `ProgramArguments` and adds `BundleProgram`, so both agents restart the daemon by the same rules. launchd expands neither `~` nor variables in `StandardErrorPath`, so the plist sets `CONCIERGE_LOG_FILE` to `~/Library/Logs/Concierge/daemon.log` instead. The daemon expands the `~` and sends its standard output and error to that file itself. Settings' Diagnostics names the file, which the daemon reports as a new `LogSink::File`.

**The app registers the agent with `SMAppService`.** Each start from the bundle registers the agent unless the system already has it. Registering starts the daemon, through `RunAtLoad`, and the system starts it at every login after that. A user who turns it off in System Settings keeps it off: the system reports that as needing approval, and the app doesn't register over it. When nothing answers on the socket (ADR 0064), the app registers the agent again where the unbundled build bootstraps a plist. An agent the system has registered but launchd hasn't loaded, as after `launchctl bootout`, is unregistered and registered again. One the user turned off gets a notice that names System Settings › General › Login Items & Extensions. The unbundled binary `just app` builds still loads the development agent.

**The app is a login item through `SMAppService.mainApp`, registered on its first start only.** After that the user decides in System Settings. Removing the app from the list there leaves it unregistered, and a later start can't tell that from never registered. So a file, `concierge/login-item` in the app's state folder beside the Main window's layout, records that the app registered itself once. A login item starts with no arguments, so nothing can pass it `--hidden`. The app reads the launch's Apple event instead. When an `oapp` event's property data is `keyAELaunchedAsLogInItem`, a login item started the app, and it opens no window.

**The release builds the DMG on macOS, signs it and notarizes it.** `.github/workflows/release.yml` gets a `dmg` job on a `macos-26` runner, beside the AppImage's job. It runs these steps:

1. Builds with `just bundle` in the dev shell, signed ad hoc, with no secret in reach.
2. Imports the Developer ID certificate into a keychain of its own and signs again with it.
3. Notarizes the app with `just notarize` and staples the ticket.
4. Packs the DMG with `just dmg` and signs it.
5. Notarizes and staples the DMG.

The app goes to the notary service first so the copy a user drags out of the DMG carries its own ticket. The signing material comes from five repository secrets, and the Team ID from the repository variable `APPLE_TEAM_ID`; the top of the workflow lists them. They have the names and formats Ensemblr's release uses (`APPLE_CERT_P12`, `APPLE_CERT_PASSWORD`, `APPLE_API_KEY_P8`, `APPLE_API_KEY_ID`, `APPLE_API_ISSUER`, the certificate and the key in base64), so the same values serve both, and the scripts read the same local variables (`APPLE_SIGNING_IDENTITY`, `APPLE_API_KEY_PATH`, `APPLE_API_KEY_ID`, `APPLE_API_ISSUER`). The job makes up its keychain's password, so it needs no `KEYCHAIN_PASSWORD`. The `signoff` job now also wants a `just check (macOS)` status, and `publish` attaches the DMG and a single `SHA256SUMS` for both files.

**Updates are a manual download for now.** A new version is a new DMG on GitHub Releases. Sparkle, or anything else that updates the app in place, needs its own decision.

**The Share extension waits** ([THE-287](https://linear.app/theswisscheese/issue/THE-287)). macOS runs an app extension in the App Sandbox, so it can't reach the app's socket in Application Support the way `concierge share` reaches the running app on Linux. It needs an app group or the `concierge://` scheme, which the Mac app doesn't register yet, and a Swift target in a repository that no longer has one.

## Considered options

- **cargo-bundle.** It writes an `Info.plist` and copies one binary. It doesn't put a plist in `Contents/Library/LaunchAgents`, can't sign the helpers before the app under identifiers of their own, and would be one more tool for the release to pin. The scripts are about as long as the AppImage's.
- **The app's login item as a second agent that passes `--hidden`**, like the Linux autostart entry. The start would be hidden for certain, with no Apple event to read. But System Settings puts all of an app's background items under one switch, so a user who wanted the daemon at login without the app (for Automations, say) couldn't have that. The app would also sit under "Allow in the Background" rather than "Open at Login".
- **Registering the login item on every start.** It would come back after the user removed it.
- **Notarizing only the DMG.** Stapling the DMG leaves the app inside without a ticket of its own, so the copy in Applications has to ask Apple's servers the first time it opens, and fails to open offline.
- **Building the release with rustup on the runner**, as ADR 0024 does for the AppImage. ADR 0024 avoided Nix because a Nix-built Linux binary loads its libraries from `/nix/store`. The darwin dev shell already links against the system's libraries only and uses the runner's Xcode. Building in it gives the release the same toolchain every Mac developer has, and resvg along with it.
- **A universal binary.** It doubles the build to cover Intel Macs, and macOS 26 is the last version that runs on them. Adding it later is a second `cargo build --target x86_64-apple-darwin` and a `lipo`.

## Consequences

- A release needs signoffs on both platforms, the five secrets and `APPLE_TEAM_ID`. Until they are set, `dmg` fails and nothing is published, the AppImage included.
- Nobody has run the release workflow's `dmg` job or `notarize.sh` against Apple's service yet, because there was no certificate or API key to run them with. The first tag is their first real test.
- Someone at a logged-in Mac still has to confirm that macOS puts `keyAELaunchedAsLogInItem` in the launch event of an `SMAppService.mainApp` login item. If it doesn't, a start at login opens the Main window and everything else still works.
- `just daemon-start` and the app's agent share a label. Run `just daemon-stop` before trying a bundled build, or the bundled app finds the development daemon loaded and kickstarts that one.
- What macOS does with a deleted app's registrations hasn't been checked. `docs/macos-install.md` has the user stop the daemon with `launchctl bootout` before deleting the app.
- The development agent logs through `CONCIERGE_LOG_FILE` too, so `just daemon-logs` still reads the same file.
- `hdiutil create` prints a deprecation warning on macOS 27 and still works. Moving to `diskutil image create` can wait until the runners have it.
