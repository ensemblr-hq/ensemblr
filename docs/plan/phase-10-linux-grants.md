# Phase 10: Grants on Linux: Browser control and Computer use

- Linear: [THE-246](https://linear.app/theswisscheese/issue/THE-246)
- Milestone: M2 Linux app
- Depends on: [phase 6](phase-06-linux-sandbox.md),
  [phase 7](phase-07-linux-main-window.md)
- ADRs: 0004, 0008, [0022](../adr/0022-computer-use-has-its-own-crate-and-the-daemon-holds-its-sessions.md)
- Crates: `concierge-daemon`, `concierge-computer-use` (new), `concierge-linux`

## Goal

A Task can hold Browser control or Computer use when its Access level allows
it, with the consent prompt, overlay and kill switch that ADR 0008 requires.

## Work

- Enforce the floors from `concierge-core`: Browser control needs Folder
  access, Computer use needs Full access.
- Browser control starts `claude` with `--chrome` while the Grant is on, and
  with `--no-chrome` otherwise so a user's default can't grant it.
  Chrome's per-site permissions stay in force. The Folder access network
  allowlist gains `bridge.claudeusercontent.com` while the Grant is on.
- Computer use is an MCP server with tools for screenshots, pointer movement,
  clicks and typing. It is attached with `--mcp-config` only to Tasks that
  hold the Grant. ADR 0022 puts it in its own crate, `concierge-computer-use`:
  a library the daemon links, and a small binary, `concierge-computer-use-mcp`,
  that `claude` starts over stdio and that forwards every call to the daemon
  over a private Unix socket.
- Linux backend: the xdg-desktop-portal ScreenCast and RemoteDesktop portals
  through `ashpd`, with input over libei (for example the `reis` crate). The
  compositor shows its own consent dialog.
- Concierge asks for consent each time a Task starts using Computer use and
  shows an overlay (a layer-shell surface) the whole time. If no UI is running
  to show the overlay, Computer use refuses to start.
- A kill-switch hotkey that the daemon enforces. It closes the portal session
  and stops the MCP server, whatever Claude is doing.
- On a desktop without these portals, the Grant shows as unavailable and says
  why.

## Hand-offs

1. Grant plumbing below the UI, Browser control and ADR 0022. Done:
   `Task::with_grant` / `without_grant`; `grants` on `TaskInfo`, `CreateTask`
   and `AccessChanged`; `SetGrant`, `CheckGrants` and
   `FailureKind::GrantNeedsHigherAccess`; the daemon's one place that builds an
   `Access` from wire data (`crates/concierge-daemon/src/grants.rs`);
   `SpawnSettings::chrome`; `Reach::with_grants`; the client and CLI
   (`--grant`, `concierge grant`, `concierge grants`).
2. The `concierge-computer-use` crate: tools, MCP server, `Backend` trait, the
   daemon's broker and the Unix socket. Done: the tools `screenshot`,
   `pointer_move`, `click`, `type_text` and `key`; the MCP server and the
   `concierge-computer-use-mcp` binary, which forwards every call to the
   daemon over `computer-use.sock` with a per-launch token; the `Backend`,
   `BackendSession` and `KillSwitch` traits and their fakes;
   `SpawnSettings::mcp_configs`; the daemon's broker
   (`crates/concierge-daemon/src/computer_use/`). The broker asks for consent
   once per turn, refuses when no UI hosts the overlay, and arms the kill
   switch and waits for `OverlayShown` before it starts a session. The turn
   ending, `StopComputerUse`, the kill switch or the last host leaving ends
   it. On the wire: `SubscribeComputerUse`, `AnswerComputerUseConsent`,
   `OverlayShown` and `StopComputerUse`; in the CLI, `concierge computer-use
   stop`. The Linux backend and kill switch are placeholders that refuse, so
   Computer use fails closed until step 3.
3. The portal backend, the kill switch and the availability probe. Done, in
   `crates/concierge-computer-use/src/linux/`: one combined RemoteDesktop
   session with a ScreenCast monitor source per Computer use session,
   nothing persisted; screenshots from the session's PipeWire stream
   (shared memory only, at most 10 frames a second, long edge at most 1568
   pixels, PNG), with screenshot pixels mapped to the stream's logical
   coordinates; input through `NotifyPointerMotionAbsolute`,
   `NotifyPointerButton` (evdev codes) and `NotifyKeyboardKeysym`. The
   daemon binds the kill switch through GlobalShortcuts (`kill-switch`,
   `CTRL+ALT+SHIFT+Escape` by default) for the length of each session, on
   a connection of its own registered as
   `com.theswisscheese.concierge.daemon`, and fails closed when it can't.
   `CheckGrants` reports Computer use as available only when
   `concierge-computer-use-mcp` is installed and the portal offers all
   three portals, and otherwise names the gap; the answer is kept for 30
   seconds. The Nix package installs the MCP server next to the daemon and
   a hidden desktop entry for the daemon's app id. ADR 0022 has the
   details. What the compositor does is untested until someone runs the
   manual tests below.
4. The Linux UI: Access level and Grant pickers, the consent prompt and the
   overlay. Done: the Task view's Access level picker sends `SetAccessLevel`
   and names the Grants a lower level switches off. Its Grant picker sends
   `SetGrant` and greys out a Grant below its floor, or one `CheckGrants`
   reports unavailable, with the reason under it. The daemon's refusals show
   under the history. The Automation editor switches Grants with the same
   rules, and the daemon checks them on save. The app holds
   `SubscribeComputerUse` for as long as it runs (`ComputerUseHost`). Each
   consent question gets a layer-shell prompt that closes once answered or
   resolved elsewhere. Each session gets a bar at the top of the screen that
   never takes the keyboard, sends `OverlayShown` from its first frame, and
   has Stop and the kill-switch shortcut on it. Closing either window, where
   the desktop lets you, counts as "Don't allow" or Stop.
5. Holding back work outside the session's Task
   ([THE-256](https://linear.app/theswisscheese/issue/THE-256)). Done: while
   a session runs, the daemon refuses, from every client, a message to any
   other Task, a new Task, Run now and the terminal command, saving an
   Automation or turning one on, and attaching a Folder to a Task or a
   Project, besides the widening changes and other Tasks' prompt answers it
   already refused. One exhaustive check covers every request kind
   (`crates/concierge-daemon/src/computer_use/guard.rs`). Runs the daemon's
   own Triggers start go ahead. The Linux UI greys out the matching
   controls with "Not while Claude is using your computer." ADR 0022 has
   the list.

## Manual tests

The test suite uses fakes, so the portal backend is only checked by hand.
Run these on KDE Plasma 6 and on GNOME 48 or later, on Wayland, with the
Linux UI from hand-off 4 so the consent prompt and the overlay can show.

Setup:

1. Build the package with `nix build .#concierge`, or for a development
   daemon run `cargo build -p concierge-computer-use --bins` before
   `just daemon-start`. The daemon needs `concierge-computer-use-mcp` next
   to its own binary.
2. Start the app, then run `just concierge grants`. Computer use should say
   `available`. On a desktop without the portals it should name the missing
   one instead.
3. Have the UI open, since Computer use refuses to start without the
   overlay.

Steps:

1. Start a Task at Full access with Computer use on, with the pickers in
   the app or with `just concierge chat --access full --grant computer-use
   "Open a text editor from the app launcher, type hello from Concierge and
   save the file to the Desktop."`
2. Answer Concierge's consent prompt with Allow. The overlay appears.
3. The desktop asks to bind the kill switch, at least the first time.
   Accept it. KDE shows the keys in its own dialog; GNOME shows its
   shortcut dialog.
4. The compositor's screen sharing dialog asks for a screen and for input.
   Pick the monitor and allow remote control. It asks again in every new
   session; nothing is remembered.
5. Watch Claude take a screenshot, open the launcher, click and type. The
   clicks should land where Claude aims, including on a scaled display
   (try 150% or 200%).
6. Start another Task that types a long text, and press
   Ctrl+Alt+Shift+Escape while it types. Typing stops within a key or two,
   the overlay goes away, the turn is interrupted, and the compositor's
   screen sharing indicator disappears.
7. Check the declines: answer Deny to Concierge's prompt, then Cancel in
   the compositor's dialog, then Cancel in the shortcut dialog. Each time
   Claude gets a message saying why, and no portal session stays open.
8. Close the app mid-session. The session ends as soon as the last UI goes.
9. While the overlay shows, open the Main window. New Chat, another Task's
   Send, Run now, the Automation editor's Save and attaching a Folder are
   greyed out with "Not while Claude is using your computer." A question
   in the Quick panel isn't sent and shows the same reason. The session's
   own Task still takes a message.

Record the desktop, its version, the display scale and what happened in
the Linear issue.

## Done when

- On KDE Plasma and GNOME, Claude opens an app, clicks and types in it, and
  the kill switch stops it mid-action.
- A Task below the floor can't switch either Grant on, through the UI or the
  protocol.
