# Phase 16: macOS signing, notarization and packaging

- Linear: [THE-252](https://linear.app/theswisscheese/issue/THE-252)
- Milestone: M4 macOS app
- Depends on: [phase 15](phase-15-swiftui-app.md)
- ADRs: 0010
- Code: `macos/project.yml`, CI

## Goal

A notarized `.app`, signed with a Developer ID, that carries the daemon and
its launchd agent. This comes before Grants on macOS because Screen Recording
and Accessibility permissions are tied to the code signature, and an ad-hoc
build loses them on every rebuild.

## Work

- Developer ID signing with the hardened runtime and no App Sandbox, for the
  app and the daemon inside it.
- The app registers the daemon's launchd agent (`SMAppService.agent`).
- Notarization and stapling in CI, with the signing material kept in CI
  secrets.
- A DMG as the release artifact.

## Done when

- A downloaded build opens on a clean Mac without a Gatekeeper warning and
  starts the daemon at login.
- Permissions granted to one build are still there after installing the next.

## Open questions

- How updates reach Mac users (Sparkle, or a manual download). No ADR covers
  it yet.
