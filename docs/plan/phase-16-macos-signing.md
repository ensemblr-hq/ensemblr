# Phase 16: macOS signing, notarization and packaging

- Linear: [THE-252](https://linear.app/theswisscheese/issue/THE-252)
- Milestone: M4 macOS app
- Depends on: [phase 15](phase-15-macos-ui.md)
- ADRs: 0010, 0063, 0064, 0067, 0068
- Code: `packaging/macos/`, `crates/concierge-app` (`login_item`,
  `app_service`, `service`), the daemon's log file, and `just release`

## Goal

A notarized `.app` of the GPUI app from [phase 15](phase-15-macos-ui.md),
signed with a Developer ID, that carries the daemon and its launchd agent. This comes before Grants on macOS because Screen Recording
and Accessibility permissions are tied to the code signature, and an ad-hoc
build loses them on every rebuild.

## Work

- `Concierge.app` built from the Rust binaries by `just bundle`
  (`packaging/macos/bundle.sh`): an `Info.plist` with the bundle id
  `dev.ensemblr.concierge` and `LSUIElement`, the icon as `.icns`, the app,
  the daemon and its helpers, and the daemon's launchd plist (ADR 0067).
- Developer ID signing with the hardened runtime and no App Sandbox, for the
  app and every program inside it, each under an identifier that stays the
  same from build to build (`packaging/macos/sign.sh`). Without a
  certificate, `just bundle` signs ad hoc.
- The app registers the daemon's launchd agent (`SMAppService.agent`)
  through `objc2`, and registers it again when the daemon doesn't answer
  (ADR 0064). The daemon logs to `~/Library/Logs/Concierge/daemon.log`
  through `CONCIERGE_LOG_FILE`.
- The app starts at login with its windows hidden, as an
  `SMAppService.mainApp` login item it registers on its first start. It
  knows a start at login from the launch's Apple event.
- Notarization and stapling of the app and then the DMG (`just notarize`,
  `packaging/macos/notarize.sh`).
- A DMG as the release artifact (`just dmg`), published beside the AppImage.
  `just release` builds both on the developer's machines, the DMG on the Mac
  over SSH, with the signing material from Infisical, and publishes them with
  `gh`; no workflow builds releases (ADR 0068).

Moved out of this phase: the Share extension, now
[THE-287](https://linear.app/theswisscheese/issue/THE-287). An app extension
runs in the App Sandbox and can't reach the app's socket, so it needs a
design of its own (ADR 0067). ADR 0292 has that design, and the bundle carries
the extension.

## Done when

- A downloaded build opens on a clean Mac without a Gatekeeper warning and
  starts the daemon at login.
- Permissions granted to one build are still there after installing the next.

Both need the Developer ID certificate as a `.p12` in the Infisical project
(the notary key is there already), then `just release`, then a person at a
Mac. Until then, what has been checked is an ad hoc build (`just bundle` and
`just dmg` on a Mac, with `codesign --verify --strict` passing) and the
notary key, which Apple's notary service accepts.

On 2026-10-13 the `.p12` was in Infisical, and `just release-check`'s
preflight signed with it over SSH (phase 12). What's left is `just release`
and a person at a Mac.

## Open questions

- How updates reach Mac users. For now it's a manual download from GitHub
  Releases (ADR 0067); Sparkle or anything else that updates in place needs
  its own ADR.
