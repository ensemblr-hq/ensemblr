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
- **Menu bar.** Standard menus through `cx.set_menus`: the app menu with About Concierge, Settings… (⌘,), Services, Hide Concierge (⌘H), Hide Others, Show All and Close All Windows (⌘Q), then File, Edit, View, Window and Help; see [The menu bar's menus](#the-menu-bars-menus). There is no Quit Concierge; see [Running in the background](#running-in-the-background).
- **Shortcuts.** In-app shortcuts use GPUI's `secondary` modifier, which is ⌘ on macOS and Ctrl on Linux. ⌘Enter sends where Linux uses Ctrl+Enter.
- **Global hotkey.** It goes through `RegisterEventHotKey`, by way of the `global-hotkey` crate. That needs no Accessibility permission. The default is ⌃⌥Space, the same as the Linux suggestion.
- **Quick panel and other overlays.** The Quick panel, the Share picker and the Computer use overlay are GPUI `WindowKind::PopUp` windows, which are non-activating panels at the pop-up level. GPUI already has them join every Space and float over full-screen apps. They open near the top of the screen the pointer is on. A panel that takes the keyboard gets it without taking the app in front away from the user. Two things go through `objc2`, because GPUI has no API for them: finding the screen under the pointer, and keeping a panel's top edge in place when it grows, since AppKit keeps the bottom edge.
- **Single instance.** There is no session bus on macOS. The running app listens on a Unix socket at `~/Library/Application Support/Concierge/app.sock`. It takes the same requests as ADR 0020's D-Bus `Activate` and ADR 0049's `OpenTask`, and a Share. Today only a second launch sends to it: the daemon's notifications only log on macOS, and `concierge share` runs on Linux only.
- **Dock.** The Dock icon shows only while the Main window is open, and a click on it opens the Main window.
- **Dictation.** It is macOS's own, in every text field (ADR 0027), so the composer shows no microphone button there.
- **Linux-only words stay off the Mac.** Settings' Diagnostics names the global hotkey where Linux names the GlobalShortcuts portal, and leaves out the layer shell and the display server. `--install` and `--uninstall`, which set up the AppImage, exist only on Linux. The notices for a missing menu-bar icon or hotkey point at the Dock and the menu-bar icon, not at GNOME or a compositor binding.

## Running in the background

Added on 2026-10-13 ([THE-283](https://linear.app/theswisscheese/issue/THE-283)). On the Mac, Concierge keeps running in the background, as it does with the tray icon on KDE (ADR 0020). The menu-bar icon's Quit is what ends it.

- **⌘Q closes the windows.** Quit's shortcut, ⌘Q until the user picks another, closes the Main window, the Quick panel and the Share picker, and the app goes on in the menu bar. The Main window asks first while the editor holds unsaved edits, as its close button does. Computer use's prompts and overlay stay open, because they belong to a Task at work. The red traffic light closes the Main window only, as before.
- **The app menu has no Quit.** Its last item is Close All Windows (⌘Q), which says what the key does. On the Mac, Settings' list of shortcuts calls the command "Close all windows" and says the menu-bar icon quits. Its id in `shortcuts.json` stays `quit`.
- **The Dock icon shows only while the Main window is open.** The app sets its activation policy to Regular when the Main window opens and to Accessory when it closes, with GPUI's `App::set_activation_policy`, so this needs no `objc2`. The Quick panel, the Share picker and Computer use's windows leave the policy alone, since they never activate the app. A start that opens no Main window, such as `--hidden` or `--quick-panel`, launches as Accessory, so no Dock icon flashes up first. Since ADR 0067 every start launches as Accessory, and the bundle sets `LSUIElement`, because a login item can't be told `--hidden`.
- **Without a menu-bar icon, the Dock icon stays.** When the status item can't be added, the Dock icon is the way back, and its menu's Quit ends the app. Settings' About pane then shows its Quit Concierge button, as it does on Linux without a tray icon.
- **The system can still end the app.** The Dock icon's own Quit, logging out and shutting down send `terminate:`, which ends it. Catching that to close the windows instead would catch logout too.

Linux doesn't change: Ctrl+Q ends the app, and closing the last window leaves it in the tray.

## The menu bar's menus

Added on 2026-10-13. The first build had only the app menu and Edit. The menu bar now has the menus a Mac app has, and each item does something the app already does from a button, a shortcut, the menu-bar icon's menu or Settings.

- **File:** New Chat, New Cowork task…, New Project, New Automation and Close Window (⌘W). New Project shows the sidebar if it is hidden, then the box to name the Project. Close Window closes the window the user is in, as its close button would, so the Main window asks first while the editor holds unsaved edits.
- **Edit:** Undo to Select All, as before, then Search Tasks.
- **View:** Toggle Sidebar, Toggle Outputs, Previous Task and Next Task.
- **Window:** Minimize (⌘M), Zoom and Quick panel. AppKit lists the open windows below them, because the menu is named "Window".
- **Help:** Keyboard Shortcuts and Diagnostics, which open those Settings sections, then Claude Code's setup guide and Concierge's source on GitHub.

An item with an in-app shortcut carries that shortcut's action, so it shows the key the user picked in Settings, and the menus are set again whenever a shortcut changes. ⌘H, ⌥⌘H, ⌘W and ⌘M are bound before the in-app shortcuts, so a shortcut the user puts on one of them wins over the menu item.

GPUI dispatches a menu item's action through the window the user is in and holds that window until the dispatch ends. Code that reaches for the window before then fails as if the window had closed. About Concierge did that, and opened a second Main window. Every item now does its work once the dispatch ends, as Quit's shortcut and the Main window's shortcuts already did.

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
- **⌘Q ends the app, as in most Mac apps.** This was the first build. Rejected: it takes the menu-bar icon with it, so the Quick panel and the hotkey stop working until the user starts Concierge again, which isn't how it works on KDE.
- **Keep the label Quit Concierge on the item that closes the windows**, as some menu-bar apps do. Rejected: the menu would say something the key doesn't do.
- **A real Quit Concierge in the app menu, with no key.** Rejected. The app menu shows only while a window is open, and the menu-bar icon's Quit is always there. One way to quit is easier to explain.
- **View items that read Show Sidebar or Hide Sidebar**, as in Apple's apps. Rejected for now. The label would have to follow the window, so the menu bar would be rebuilt on every change to the layout. Toggle says what the item does in either state.
- **Menu items as actions of the Main window's views**, as Zed has them, so AppKit greys out what the window in front can't do. Rejected. About, Settings… and the Help items must work with no window open, and the in-app shortcuts already act through the app.

## Consequences

- Xcode is still needed on macOS for the linker and the SDK, but not for Swift.
- `just check` on macOS runs the Rust gates only.
- The Taste review of the macOS build beside the Linux one, looking at the title bar and the font, is still to run before release. SF Pro's metrics differ from the Linux font, so spacing and line heights need a check then. It needs a person at the Mac: `just ui-snapshots` can't render there, because GPUI's Mac platform must start on the main thread and the test harness runs tests on threads of their own, and `screencapture` over SSH is refused.
- ADR 0003's client is linked directly by both platforms, so nothing exposes the client to Swift any more.
- The switch between a Dock icon and none needs the same person at the Mac: tests can't run GPUI's Mac platform, so only the rule that decides it is tested.
- The menus need that person too. Tests on GPUI's test platform check only that every item has something to do, that a shortcut the user moved onto a menu key keeps it, and that About shows Settings in the Main window already open.

Update (ADR 0292): The Share extension is built, in Rust like the rest.
