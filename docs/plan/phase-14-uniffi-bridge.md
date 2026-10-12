# Phase 14: UniFFI bridge for Swift

> Canceled on 2026-10-11. macOS runs the GPUI app from Linux, so Swift never
> reaches the daemon and nothing needs a bridge (ADR 0063,
> [phase 15](phase-15-macos-ui.md)). `concierge-ffi` and `ConciergeKit` are
> removed. The text below is kept as history.

- Linear: [THE-249](https://linear.app/theswisscheese/issue/THE-249)
- Milestone: M4 macOS app
- Depends on: [phase 12](phase-12-linux-release-gate.md). Testing it end to
  end also needs [phase 13](phase-13-macos-daemon.md).
- ADRs: 0002, 0003
- Code: `concierge-ffi`, `macos/Packages/ConciergeKit`

## Goal

Swift reaches the daemon only through `concierge-ffi`, which exposes
`concierge-client` and adds nothing of its own.

## Work

- UniFFI bindings over the client's API. Async calls become Swift `async`
  functions, and event subscriptions become an `AsyncStream` through callback
  interfaces.
- A `just` recipe that builds a static library and an XCFramework. Generated
  bindings and build products stay out of git.
- A bridge module in `ConciergeKit` that isn't MainActor-isolated.
- The first Swift test target. AGENTS.md says it also needs a test action in
  `macos/project.yml` and a `just` recipe.

## Done when

- A Swift Testing test starts a Chat on a running daemon and receives its
  events through the bridge.
- `just swift-check` passes, with Periphery finding no dead code.
