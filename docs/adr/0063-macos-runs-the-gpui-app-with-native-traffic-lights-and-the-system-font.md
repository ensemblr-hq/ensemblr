# macOS runs the GPUI app, with the native traffic lights and the system font

The Mac app is the GPUI app from Linux, built for macOS. It has the same screens and behaves the same way. This replaces the SwiftUI plan of ADR 0002 and every ADR that assumed a Swift app, and ADR 0005's choice of GPUI now covers both platforms. There is one app crate, `concierge-app`, for Linux and macOS. It was `concierge-linux`; its binary is `concierge-app`. Nothing had been released, so the binary was renamed with no compatibility name.

The requirement changed on 2026-10-11: the Mac app has no Liquid Glass and no vibrancy. ADR 0002 accepted two UIs only to get real Liquid Glass, and the cost was drift between them. Without that reason the cost has nothing to buy. The Linux UI already has every surface, and GPUI has a mature macOS backend, since Zed ships on it.

## What differs on macOS

Two things differ in how the app looks. The translucent chrome is the same as on Linux.

**The title bar holds the real traffic lights.** Windows open with `TitlebarOptions { appears_transparent: true, traffic_light_position: Some(…) }`. The app draws no window buttons there and leaves room for the traffic lights on the left. A double click on the title bar does what the system setting says (GPUI's `titlebar_double_click`). Full screen, Split View and Stage Manager come from AppKit.

**UI text uses the system font.** The family name is `.SystemUIFont`, which GPUI's macOS text system resolves to `.AppleSystemUIFont` (SF Pro) on the pinned GPUI 0.3.8 and GPUI Kit 0.7.1. Monospace text keeps the bundled JetBrains Mono.

**The chrome blurs what is behind the window, as on Linux.** The Main window and the overlays are transparent, and the app asks the window server to blur behind each one with `CGSSetWindowBackgroundBlurRadius`. That is a plain blur with no tint, like the one `KWin` gives the Linux app. It is a private CoreGraphics function, the one GPUI itself called before it moved to an `NSVisualEffectView`, and the one Kitty and Ghostty use. The app ships with a Developer ID outside the App Store (ADR 0010), so a private function costs nothing in review, but a macOS update could take it away; the chrome would then be transparent without blur until it is replaced. With Reduce transparency turned on, the chrome is opaque, as on a Linux desktop that doesn't blur. There is still no Liquid Glass and no tinted vibrancy material.

## Platform code

Platform code is one module per concern: tray icon, global hotkey, single instance, opening files on the desktop, the clipboard's copied files, reduced motion and the folder chooser. Each has a `linux` and a `macos` submodule behind one API. The AppImage's self-install and the layer-shell probe stay Linux-only. The rule from phase 7 holds: no behaviour in the UI, and anything shared lives in the daemon.

## macOS glue

- **Menu-bar icon.** An `NSStatusItem` with a template image, through the `tray-icon` crate, so it follows a light or dark menu bar.
- **App menu.** A standard menu through `cx.set_menus`: About Concierge, Settings… (⌘,), Hide Concierge (⌘H), Hide Others, Show All and Quit Concierge (⌘Q), plus an Edit menu with Undo, Redo, Cut, Copy, Paste and Select All.
- **Shortcuts.** In-app shortcuts use GPUI's `secondary` modifier, which is ⌘ on macOS and Ctrl on Linux. ⌘Enter sends where Linux uses Ctrl+Enter.
- **Global hotkey.** It goes through `RegisterEventHotKey`, by way of the `global-hotkey` crate. That needs no Accessibility permission. The default is ⌃⌥Space, the same as the Linux suggestion.
- **Quick panel and other overlays.** The Quick panel, the Share picker and the Computer use overlay are GPUI `WindowKind::PopUp` windows, which are non-activating panels at the pop-up level. GPUI already has them join every Space and float over full-screen apps. They open near the top of the screen the pointer is on. A panel that takes the keyboard gets it without taking the app in front away from the user. Two things go through `objc2`, because GPUI has no API for them: finding the screen under the pointer, and keeping a panel's top edge in place when it grows, since AppKit keeps the bottom edge.
- **Single instance.** There is no session bus on macOS. The running app listens on a Unix socket at `~/Library/Application Support/Concierge/app.sock`. It takes the same requests as ADR 0020's D-Bus `Activate` and ADR 0049's `OpenTask`, and a Share. Today only a second launch sends to it: the daemon's notifications only log on macOS, and `concierge share` runs on Linux only.
- **Dock.** A click on the Dock icon opens the Main window.
- **Dictation.** It is macOS's own, in every text field (ADR 0027), so the composer shows no microphone button there.
- **Linux-only words stay off the Mac.** Settings' Diagnostics names the global hotkey where Linux names the GlobalShortcuts portal, and leaves out the layer shell and the display server. `--install` and `--uninstall`, which set up the AppImage, exist only on Linux. The notices for a missing menu-bar icon or hotkey point at the Dock and the menu-bar icon, not at GNOME or a compositor binding.

## Removed

- `concierge-ffi`.
- The Swift scaffolding under `macos/`: the app target, `ConciergeKit` and `project.yml`.
- The Swift recipes in the justfile: `swift-check`, `xcodeproj`, `xcode`, `mac-build`, `mac-app`, `swift-fmt*`, `swiftlint` and `periphery`.
- Periphery, SwiftLint, swift-format and XcodeGen.
- Phase 14, the UniFFI bridge, is canceled.

## Deferred

- **The Share extension.** An app extension is a separate bundle, so this is the one piece that may still be Swift. It moves to phase 16, which builds the bundle.
- **Starting at login with the windows hidden**, through `SMAppService.mainApp`. It needs a signed app bundle, so it moves to phase 16 too.
- **Installing Claude Code from the setup screen on macOS**, with Homebrew (`brew install --cask claude-code`) or the native installer, and `claude update` or `brew upgrade claude-code` for updates. The daemon has to run the command and stream its output, because behaviour belongs in the daemon (ADR 0003). That is its own follow-up issue. Until then the macOS setup screen links to the setup guide, as it does on Linux.

## Considered options

- **Keep SwiftUI, as ADR 0002 says.** Rejected. It means two UIs that drift, and Liquid Glass is no longer wanted.
- **A thin Swift shell that hosts GPUI views.** Rejected. It adds a second toolchain and a bridge for nothing the UI needs.
- **Opaque windows on macOS.** This was the first build. In review the flat chrome looked unlike Linux, where the sidebar and title bar show the desktop blurred, so it was dropped.
- **GPUI's `Blurred` background.** Tried second. GPUI strips the tint from an `NSVisualEffectView` by hiding some of its layers, and on macOS 27 that leaves the window transparent with no blur at all.
- **AppKit's vibrancy materials or Liquid Glass.** Rejected. Their tint and lensing would make the Mac look unlike Linux, and the requirement dropped them.

## Consequences

- Xcode is still needed on macOS for the linker and the SDK, but not for Swift.
- `just check` on macOS runs the Rust gates only.
- The Taste review of the macOS build beside the Linux one, looking at the title bar and the font, is still to run before release. SF Pro's metrics differ from the Linux font, so spacing and line heights need a check then. It needs a person at the Mac: `just ui-snapshots` can't render there, because GPUI's Mac platform must start on the main thread and the test harness runs tests on threads of their own, and `screencapture` over SSH is refused.
- ADR 0003's client is linked directly by both platforms, so nothing exposes the client to Swift any more.
