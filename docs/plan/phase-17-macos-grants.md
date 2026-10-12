# Phase 17: Grants on macOS: Browser control and Computer use

- Linear: [THE-253](https://linear.app/theswisscheese/issue/THE-253)
- Milestone: M4 macOS app
- Depends on: [phase 16](phase-16-macos-signing.md)
- ADRs: 0008, 0010, 0063
- Code: the Computer use MCP server from
  [phase 10](phase-10-linux-grants.md), `crates/concierge-app`

## Goal

Browser control and Computer use behave on macOS the way they do on Linux.

## Work

- A macOS backend for the Computer use MCP server: ScreenCaptureKit for
  capture and CGEvent for input.
- Prompts for the Screen Recording and Accessibility permissions, with clear
  guidance when one is missing.
- The consent prompt and the overlay come from the GPUI app's existing ones
  (the overlay is a `WindowKind::PopUp` window on macOS). The kill-switch
  hotkey stays enforced by the daemon.
- Browser control through `--chrome`, the same as on Linux.

## Done when

- The checks from [phase 10](phase-10-linux-grants.md) pass on macOS 15 and
  on macOS 26 or later.
