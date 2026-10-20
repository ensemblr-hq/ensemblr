# Phase 15: macOS UI: the GPUI app from Linux, with native traffic lights and the system font

- Linear: [THE-251](https://linear.app/theswisscheese/issue/THE-251)
- Milestone: M4 macOS app
- Depends on: [phase 13](phase-13-macos-daemon.md)
- ADRs: 0002 (superseded), 0003, 0063
- Code: `crates/concierge-app`

Changed on 2026-10-11: macOS no longer gets a SwiftUI front end. It runs the
same GPUI app as Linux, so [phase 14](phase-14-uniffi-bridge.md), the UniFFI
bridge, is canceled (ADR 0063).

## Goal

The macOS app is the GPUI app from Linux, built for macOS, and it looks and
behaves the same. The only visible differences are the title bar, which holds
the native traffic lights, and the UI font, which is the macOS system font.
The chrome is translucent over a plain blur of what is behind the window, as
on Linux, which the window server draws; there is no Liquid Glass and no
tinted vibrancy (ADR 0063).

## Work

### The app crate

- `concierge-linux` becomes `concierge-app`, one crate for both platforms.
  Platform code lives in `cfg(target_os = …)` modules, one per concern, each
  with a `linux` and a `macos` submodule behind one API: tray icon, global
  hotkey, single instance, opening files, the clipboard's copied files,
  reduced motion and the folder chooser.
- No behaviour in the UI. Anything both platforms need goes into the daemon.
- The Swift scaffolding the old plan set up is removed: `macos/`,
  `concierge-ffi`, the Swift recipes in the justfile, Periphery, SwiftLint,
  swift-format, XcodeGen and the Swift sections of AGENTS.md.

### Title bar

- Windows open with `TitlebarOptions { appears_transparent: true,
  traffic_light_position: Some(…) }`, so the real traffic lights sit inside
  the app's own title bar, the way Zed does it.
- The Linux window buttons are hidden on macOS. The traffic lights get their
  space on the left, vertically centered in the title bar.
- Dragging the title bar moves the window. Double-clicking it does what the
  system setting says, zoom or minimize.
- Full screen, Split View and Stage Manager work as in any other Mac app.

### System font

- UI text uses the system font. The family name `.SystemUIFont` resolves to
  SF Pro in GPUI's macOS text system; confirm this on the pinned GPUI 0.3.8.
- Monospace text keeps JetBrains Mono unless the Taste review says otherwise.
- Check spacing and line heights with the new font, since SF Pro's metrics
  differ from the font used on Linux.

### macOS glue

These don't change how the UI looks. The app needs them to behave like a Mac
app.

- The menu-bar icon as an `NSStatusItem` with a template image, through the
  `tray-icon` crate, so it follows a light or dark menu bar.
- A standard menu bar through `cx.set_menus`: the app menu with About
  Concierge, Settings… (⌘,), Services, Hide Concierge (⌘H), Hide Others,
  Show All and Close All Windows (⌘Q), then File, Edit, View, Window and
  Help. Each item does something the app already does from a button, a
  shortcut or Settings (ADR 0063, "The menu bar's menus").
- Concierge runs in the background, as on KDE
  ([THE-283](https://linear.app/theswisscheese/issue/THE-283)): ⌘Q closes
  the windows and the red traffic light the Main window, the menu-bar
  icon's Quit ends the app, and the Dock icon shows only while the Main
  window is open.
- ⌘ wherever Linux uses Ctrl, through GPUI's `secondary` modifier. ⌘Enter
  sends ([THE-261](https://linear.app/theswisscheese/issue/THE-261/settings-screen-hotkeys-defaults-for-new-tasks-diagnostics-and-about)).
- The Quick panel and the other overlays as GPUI `WindowKind::PopUp` windows,
  which are non-activating panels on macOS. They open near the top of the
  screen the pointer is on, on the current Space and over full-screen apps.
  GPUI sets their collection behaviour; `objc2` finds the screen under the
  pointer and keeps a panel's top edge in place as it grows.
- The global hotkey through `RegisterEventHotKey`, by way of the
  `global-hotkey` crate. It needs no Accessibility permission. The default is
  ⌃⌥Space.
- The single instance as a Unix socket at
  `~/Library/Application Support/Concierge/app.sock`. It takes activation,
  `OpenTask` and Shares; today only a second launch sends to it, because the
  daemon's notifications only log on macOS and `concierge share` runs on
  Linux only. A click on the Dock icon, while it shows, opens the Main
  window.
- No microphone button in the composer. Dictation is macOS's own (ADR 0027).

### Surfaces

Every surface below is the same as on Linux, in the GPUI app. Nothing in this
list is written twice.

- The Main window with the surfaces from
  [phase 7](phase-07-linux-main-window.md), Automations from
  [phase 9](phase-09-automations.md) and the Outputs list.
- The Quick panel from [phase 8](phase-08-linux-quick-panel.md).
- Claude's Questions in the Main window and the Quick panel (ADR 0038,
  THE-257).
- Settings' Network section (ADR 0048, THE-266).
- The setup screen (ADR 0050, THE-268). On macOS it links to the setup guide,
  as on Linux, until the installer in the follow-up below exists.
- Subagent cards in the Task view, with their steps under them and the count
  of those running in the header (ADR 0053, THE-272).
- Settings' Storage section and the Task delete confirmation with its
  checkboxes (ADR 0051, THE-267). Deleted Tasks with nothing left on disk
  stay out of its list (ADR 0085, THE-296).
- The Task header's button that opens the Task's Scratch in Finder, with a
  menu of its Project directory and Folders from the daemon's
  `TaskDirectories` request, and the same items in the sidebar's Task menu.
  The right-click menu on every file the Task shows: Open through
  `NSWorkspace`, Show in folder, an Open with… submenu, Copy path, and Copy
  image on pictures. Open never runs a file: `concierge-core`'s `Opening`
  sends scripts, programs and launchers (`.command`, `.app`) to Finder
  instead (THE-277).
- Work files kept apart, in a folded "Work files (N)" section under the
  Outputs, and a file that is gone leaves the Outputs and greys out its chip
  (ADR 0057, THE-279).
- Permission prompts that say why they ask and quote what made them ask,
  "Allow for the rest of this Task" on a delete prompt in Auto, a line in the
  history for each prompt, and the third Approval mode, Never ask, with its
  confirmation and the header's warning colour (ADR 0084, THE-298, THE-299).

## Moved out of this phase

- The Share extension (the macOS side of
  [THE-260](https://linear.app/theswisscheese/issue/THE-260/share-target-receive-files-links-and-text-from-any-linux-app-with-a))
  moves to [phase 16](phase-16-macos-signing.md). App extensions are separate
  bundles, so this small piece may still be Swift.
- Starting at login with the windows hidden, through `SMAppService.mainApp`,
  moves to phase 16, because it needs a signed app bundle.
- Installing Claude Code from the setup screen (Homebrew
  `brew install --cask claude-code` or the native installer, and
  `claude update` or `brew upgrade claude-code`) is its own follow-up issue.
  The daemon has to run the command and stream its output.

## Design

Run a Taste review on the macOS build next to the Linux one before merge,
looking at the title bar and the font in particular.

## Done when

- The checks from phases 7, 8 and 9 pass on macOS.
- `just check` passes on macOS and on Linux.
