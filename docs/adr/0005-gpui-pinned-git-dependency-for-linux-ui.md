# The Linux UI is GPUI plus gpui-component, pinned to a Zed commit

Concierge's Linux UI is written in GPUI, Zed's GPU UI framework, with `gpui-component` providing the widgets. GPUI is the only Rust UI framework we found (October 2026) that ships its own complete Wayland client instead of going through winit. That client already covers what the Linux design needs: text-input-v3 for IME, fractional scaling, clipboard and drag and drop, wlr-layer-shell for the Quick panel, and KWin background blur. Support for `ext-background-effect-v1` is in open Zed pull requests.

The published `gpui` crate on crates.io has been frozen at 0.2.2 since October 2025, so we depend on a pinned Zed git commit and only bump it on purpose. We'll take the API churn that comes with that.

## Considered options

- **Slint** has stable crates.io releases and good text rendering, but it runs on winit, which has no layer-shell. The Quick panel would need a small third-party wrapper or would turn into an ordinary window.
- **iced** uses a pinned winit fork that has open Wayland bugs (frozen redraws, clipboard), and gets layer-shell only through third-party forks.
- Makepad, Freya, Dioxus Native/Blitz and Xilem were ruled out. Each one was either too early, missing layer-shell and blur, or both.

## Consequences

- GNOME has no layer-shell, so on GNOME the Quick panel is a regular window. GNOME also needs the AppIndicator extension to show the tray icon.
- The global hotkey goes through the XDG GlobalShortcuts portal via `ashpd`, because the `global-hotkey` crate only supports X11 on Linux. KDE, GNOME 48+ and Hyprland have the portal; COSMIC and wlroots compositors don't yet.
- ADR 0015 changes where GPUI comes from: GPUI Kit's `gpui-pre` snapshots on crates.io, not a Zed git commit.

Update (ADR 0063): GPUI also runs the macOS UI. One crate, `concierge-app` (was `concierge-linux`), builds for both platforms, with platform code in `linux` and `macos` submodules.
