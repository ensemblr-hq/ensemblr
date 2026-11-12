# Ensemblr shows its mark on every title band and About in Settings

The owner's QA asks for the e in the welcome screen's title band and on every
screen, and for Concierge's About Settings layout in Ensemblr instead of the
version-only dialog.

## Decision

The Main window's shared title band always shows the existing e. This
supersedes ADR 0137's suppression beside the product name and over onboarding.
The welcome and onboarding hero wordmarks keep their existing composition.

About is a You pane in Settings. The existing About command, from the macOS
menu bar, Linux menu, tray and palette, opens that pane through the normal
Settings route, raising the Main window when needed. Back and Escape follow
Settings' existing behavior. The separate About dialog is removed.

The pane adapts Concierge's title, version, build and installation facts,
creator, app id, license, open source credits and Copy version info. Its data
and dependencies belong to Ensemblr. It displays Apache-2.0, never Concierge's
proprietary license, and works without a daemon connection or valid config.

## Considered options

- Fix only the welcome band: leaves other screens without the requested mark.
- Expand the About dialog: does not meet the requested Settings destination.
- Depend on Concierge's pane or model: crosses ADR 0102's public/private boundary.
