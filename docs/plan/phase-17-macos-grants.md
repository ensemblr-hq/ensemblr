# Phase 17: Grants on macOS: Browser control and Computer use

- Linear: [THE-253](https://linear.app/theswisscheese/issue/THE-253)
- Milestone: M4 macOS app
- Depends on: [phase 16](phase-16-macos-signing.md)
- ADRs: 0008, 0010, 0063,
  [0069](../adr/0069-computer-use-on-macos-captures-with-screencapturekit-posts-cgevents-and-stops-on-an-event-tap.md)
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

## Hand-offs

1. The backend, the kill switch and the permissions. Done, in
   `crates/concierge-computer-use/src/macos/`, as ADR 0069 describes: each
   session on the main display; screenshots from `SCScreenshotManager`,
   scaled by ScreenCaptureKit so the long edge is at most 1568 pixels,
   drawn into an sRGB bitmap and encoded by the frame code Linux uses,
   which moved to `crates/concierge-computer-use/src/frame.rs`; input as
   `CGEvent`s at the HID tap, with X keysyms mapped to Mac key codes,
   modifiers carried on every event, text without a modifier sent as its
   characters, and AppKit's click counts. The kill switch is
   Control-Option-Shift-Escape on an active event tap with a thread and run
   loop of its own, which swallows the keys and stops Computer use if
   macOS takes the tap away. Arming it checks Accessibility and Screen &
   System Audio Recording, has macOS ask for each one missing, both at once,
   and fails with where to turn them on; the session checks again.
   `CheckGrants` reports Computer use available on macOS whatever the
   permissions, so turning the Grant on is never what keeps them from being
   asked for. The app's prompt and overlay name the Mac's keys before the
   daemon does. `just test-live-computer-use` takes two screenshots, moves
   the pointer, and arms the kill switch and presses its keys through the
   session, which fires it. It passed on
   macOS 27, run by a program that already held both permissions, so
   macOS's prompts and the consent prompt and overlay are still to be
   seen in the manual tests below.
2. Browser control needs no macOS code: `--chrome`, `--no-chrome` and the
   Folder access allowlist are the same on both platforms, and their tests
   run on both. `claude --chrome` finds Chrome's native host through Unix
   sockets in `/tmp/claude-mcp-browser-bridge-<user>/`, which no sandbox
   reaches, so below Full access Browser control is unconfirmed on both
   platforms (ADR 0069).

## Manual tests

The test suite uses fakes, so the backend is checked by hand. Run these on
macOS 14 and on macOS 26 or later, with the signed app from `just bundle`
(or a development daemon from `just daemon-start`, whose permissions macOS
forgets at every rebuild, ADR 0069).

Setup:

1. Start the app, then run `just concierge grants`. Computer use should say
   `available`.
2. Run `just test-live-computer-use` once from a terminal to see the
   backend work on its own; grant the terminal what macOS asks for.

Steps:

1. Start a Task at Full access with Computer use on, with the pickers in
   the app or with `just concierge chat --access full --grant computer-use
   "Open TextEdit from Spotlight, type hello from Concierge and save the
   file to the Desktop."`
2. Answer Concierge's consent prompt with Allow. The first time, macOS asks
   for Accessibility and for Screen & System Audio Recording for
   `concierge-daemon`, and Claude gets a message naming both panes. Turn on
   `concierge-daemon` in both, choose Restart daemon in Settings ›
   Diagnostics if macOS says it needs restarting, and ask Claude to try
   again.
3. Allow again. The overlay appears at the top of the screen and names
   Control-Option-Shift-Escape.
4. Watch Claude take a screenshot, open Spotlight, click and type. Clicks
   should land where Claude aims on a Retina display and on a non-Retina
   one, and a double click should select a word.
5. Start another Task that types a long text, and press
   Control-Option-Shift-Escape while it types. Typing stops within a key or
   two, the overlay goes away and the turn is interrupted. The app in front
   doesn't get the keys.
6. Check the declines: answer Deny to Concierge's prompt, and turn a
   permission off in System Settings. Each time Claude gets a message
   saying why, and no overlay stays up.
7. Quit the app mid-session. The session ends as soon as the app goes.
8. While the overlay shows, open the Main window. New Chat, another Task's
   Send, Run now, the Automation editor's Save and attaching a Folder are
   greyed out with "Not while Claude is using your computer."
9. Turn on Browser control in a Task at Full access and ask Claude to open
   a page in Chrome, with the Claude in Chrome extension installed and
   signed in. Then try the same at Folder access, and record what happens.

Record the macOS version, the display scale and what happened in the
Linear issue.

## Done when

- The checks from [phase 10](phase-10-linux-grants.md) pass on macOS 14 and
  on macOS 26 or later.
