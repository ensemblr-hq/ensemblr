# Computer use on macOS captures with ScreenCaptureKit, posts CGEvents and stops on an event tap

ADR 0008 says Computer use on macOS takes screenshots with ScreenCaptureKit and injects input with CGEvent, which needs the Screen Recording and Accessibility permissions. ADR 0022 says how the daemon holds a session, its consent, its overlay and its kill switch, and how the Linux backend does each part through the portals. Until phase 17 the macOS daemon got a backend and a kill switch that refused, so the Grant failed closed. This ADR says how the macOS backend works. Everything in ADR 0022 above the backend, from the consent prompt and the overlay to the guard and the MCP binary, stays as it is.

## Decision

**The daemon captures and injects, so the daemon holds the permissions.** As on Linux, the process `claude` starts forwards every call to the daemon, which runs the session (ADR 0022). macOS gives permissions to the program that asks, so the user gives them to the daemon, and System Settings lists it as `concierge-daemon`. The release signs it as `dev.soldunov.concierge.daemon` with the same Developer ID every time (ADR 0067), so the permissions stay with the next version.

**Each session runs on the main display, with no dialog of its own.** The main display is the one with the menu bar. Linux's compositor asks the user which monitor to share every time; macOS has nothing like that for a program that holds Screen Recording, and the per-session question is Concierge's own consent prompt. Claude sees and reaches only that display.

**Screenshots come from `SCScreenshotManager`.** Each one lists the shareable content, finds the session's display and asks for one picture of it, cursor included. ScreenCaptureKit scales it to the size Claude gets: the display's pixels, scaled down so the long edge is at most 1568, as on Linux. The picture is drawn into an sRGB bitmap with a padding byte per pixel, whatever the display's colour space and format, and from there it takes the Linux path: the frame code moved from the Linux backend to `crates/concierge-computer-use/src/frame.rs`, which turns a frame into RGB, then PNG, and maps screenshot pixels back to the screen. On macOS that is the display's frame in global points, the space `CGEvent` takes. A screenshot waits 200 ms after the last input, like Linux's, and a pointer call before the first screenshot is refused.

**Input is `CGEvent`s posted at the HID tap**, where the hardware's events enter, so they reach whatever app is in front. The tools keep speaking X keysyms (`keys`), and the backend maps them:

- `ctrl` is Control, `alt` is Option, and `super`, `meta` and `cmd` are Command. A modifier goes as a flags-changed event, and the session keeps the modifiers it holds and puts them on every event, the pointer's included.
- A named key has its Mac key code: BackSpace is Delete, Delete is Forward Delete, Insert is Help, Menu is the context menu key and Print is F13.
- A character has the key code of its key on the ANSI layout, or none when that layout has no key for it. With no modifier held, the event also carries the character itself, so text types the same whatever the keyboard layout. With a modifier held, as in Command-C, the key code alone decides, the way an app reads a shortcut.
- A press counts its clicks the way AppKit does: the same button in the same place within half a second is the next click, so the driver's double click is a double click. A move while a button is down is a drag.

**The kill switch is Control-Option-Shift-Escape, watched by an event tap.** For each session the daemon starts a thread with a run loop of its own and an active event tap on the login session's key presses. The tap only compares each press with the keys and keeps nothing; when they match, it swallows them and fires. Option-Command-Escape stays Force Quit's. macOS turns a tap off when its callback is slow or the user's input asks it to; the tap turns itself back on, and if it can't, the kill switch counts as lost and Computer use stops, as on Linux. The keys can't be changed, and the overlay names them. Input the session posts passes the tap too, so Claude pressing the keys stops Computer use.

**macOS asks for both permissions the first time Computer use needs them.** The broker arms the kill switch after the user consents and before the overlay shows (ADR 0022). Arming checks Accessibility with `AXIsProcessTrusted` and Screen Recording with `CGPreflightScreenCaptureAccess`, and asks macOS to ask the user for each one missing, both at once. macOS shows its prompt only the first time, with a button that opens the right pane, and adds the daemon to that pane's list. The call then fails with a message for the user and for Claude: which permission, what for, and where to turn it on, such as "Turn on concierge-daemon in System Settings › Privacy & Security › Accessibility, then try again." A missing Screen Recording adds that macOS may need the daemon restarted first, with Restart daemon in Settings › Diagnostics. Starting the session checks again.

**`CheckGrants` reports Computer use available on macOS without asking about the permissions.** macOS can't tell a permission never asked for from one the user turned off, and a Grant reported unavailable can't be turned on, so the permissions could never be asked for. The first use asks instead, as Linux's compositor dialog does. A daemon without `concierge-computer-use-mcp` next to it still reports that Computer use isn't installed.

**The consent prompt and the overlay are the app's pop-up windows** (ADR 0063): non-activating panels at the pop-up level, on every Space and over full-screen apps, that don't take the keyboard from the app Claude drives. The overlay isn't click-through, because it carries Stop. Like Linux's, it shows in Claude's screenshots.

**Browser control is unchanged.** It is `claude --chrome` on every platform (ADR 0022), and its tests run on both.

## Considered options

- **Carbon's `RegisterEventHotKey`, as the app's own hotkey uses (ADR 0063).** It needs no permission, but it delivers through the main thread's event loop, which the daemon doesn't run, and it can't bind keys another app holds. An event tap works on any thread with a run loop and needs Accessibility, which input needs anyway.
- **A listen-only event tap.** It needs Input Monitoring, a third permission, and can't swallow the keys, so the app in front would get a Control-Option-Shift-Escape too.
- **`CGDisplayCreateImage` or `CGWindowListCreateImage`.** Both are obsolete in the macOS 15 SDK, and ADR 0008 chose ScreenCaptureKit.
- **An `SCStream` per session, like Linux's PipeWire stream.** It would keep the last frame ready, but it captures all the time to serve a call every few seconds. `SCScreenshotManager` takes one picture when asked, and needs macOS 14, below Concierge's minimum of 15.
- **`SCContentSharingPicker`.** The system's picker would let the user choose the display each session without Screen Recording, like Linux's dialog, but it needs an app with a window, and the daemon holds sessions (ADR 0022).
- **`CGPreflightPostEventAccess` for Accessibility.** Reports disagree on whether it covers an active event tap and whether it notices a change while the program runs; `AXIsProcessTrusted` is the check the Accessibility pane answers.
- **Reporting a missing permission as unavailable in `CheckGrants`.** The Grant would grey out with the reason, and nothing would ever ask macOS for the permission.
- **Asking for each permission where it is first needed.** The kill switch needs only Accessibility, so a new user would get its prompt, fail, and get Screen Recording's prompt a turn later. Asking for both while arming takes one round.
- **Capturing in the app.** The app may hold the permissions more naturally, being the program the user opened, but then the kill switch, the guard and a closing app would have to reach a second process. ADR 0022 rejected the same for the MCP binary.

## Consequences

- The tests use fakes, so the macOS backend is checked by `just test-live-computer-use`, which takes screenshots, moves the pointer, and arms the kill switch and fires it with its keys posted the way Claude's `key` tool posts them, and by the manual tests in the phase 17 plan.
- Shortcuts with letters follow the ANSI layout's key positions. On a layout that moves letters, such as Dvorak, `cmd+c` presses the key where C is on a US keyboard. Translating through the current layout (`UCKeyTranslate`) would fix it; macOS wants that on the main thread, which the daemon doesn't run.
- While a secure text field, such as a password field, has the keyboard, macOS sends key presses to no event tap, so the kill switch doesn't see its keys. The overlay's Stop and `concierge computer-use stop` still end the session.
- A development daemon from `just daemon-start` is signed ad hoc, and macOS ties an ad hoc program's permissions to that exact build. After a rebuild the switch in System Settings may show on and not work; remove the entry with − and let macOS ask again.
- From macOS 15 on, the system asks every so often whether a program that records the screen without its picker may go on doing so. That question comes from macOS, not Concierge.
- Claude in Chrome's `claude` side finds the extension's native host through Unix sockets in `/tmp/claude-mcp-browser-bridge-<user>/`. The Seatbelt sandbox reaches no Unix socket (ADR 0055) and Linux's seccomp filter makes none (ADR 0017), so Browser control below Full access is still unconfirmed on both platforms, as ADR 0022 already says. Letting a Task with the Grant reach that one directory would be a sandbox change of its own, with its own ADR.
