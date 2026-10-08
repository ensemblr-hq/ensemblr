# Computer use has its own crate, the daemon holds its sessions, and Browser control is `claude --chrome`

Phase 10 puts the two Grants on Linux (ADR 0008): Browser control, which needs Folder access, and Computer use, which needs Full access. ADR 0008 only says the daemon provides them. This ADR says how, and where the code lives.

## Computer use

Computer use lives in its own crate, `concierge-computer-use`. It holds the tool definitions (screenshot, pointer move, click, type, scroll), a hand-written MCP JSON-RPC server, a `Backend` trait and the platform backends. The Linux backend needs `ashpd`, PipeWire and `bindgen`. None of that belongs in `concierge-core` or `concierge-daemon`, which would otherwise carry native libraries in every build and every test run. `concierge-sandbox` stays out of it too: Computer use needs Full access, which has no sandbox.

The crate builds a library the daemon links and a small binary, `concierge-computer-use-mcp`, installed next to the daemon. `claude` starts that binary over stdio from an inline `--mcp-config`, and the daemon attaches the config only while the Task holds the Grant. The binary captures and injects nothing. It forwards each tool call over a private Unix socket (mode 0600, in the daemon's runtime directory) to the daemon, with a per-launch token the daemon checks. All sessions, consent and enforcement stay in the daemon, as ADR 0003 asks, and the process Claude Code starts holds no authority of its own.

The daemon runs a Computer use session this way:

- It asks for consent each time a Task starts using Computer use, once per turn. A turn that never calls a Computer use tool asks nothing.
- It opens a portal session only after a UI has acknowledged a visible overlay for the Task. With no UI running, Computer use refuses to start. The overlay is a layer-shell surface (ADR 0020) that stays up for the whole session.
- It binds the kill-switch hotkey itself, through the GlobalShortcuts portal, so it works whatever Claude is doing. It ends the session, closes the portal session and fails any call in flight when the hotkey fires or when the last UI that hosts an overlay disconnects.
- Computer use is unavailable on a desktop without the RemoteDesktop, ScreenCast and GlobalShortcuts portals. `CheckGrants` says so, with the reason.

Input goes through the RemoteDesktop portal's `Notify*` methods for now. libei through the `reis` crate is the upgrade path, and the `Backend` trait is where it would plug in. Screenshots come from the ScreenCast PipeWire stream, so the pointer coordinates Claude sees are in the same space as the pixels it clicks on.

### On the Linux portals

Each Computer use session is one RemoteDesktop session with a ScreenCast monitor source in it, so one compositor dialog covers both the screen and the input. Neither persists: no restore token is kept, and the compositor asks every time. The session asks for the keyboard and the pointer and refuses to start if the user grants less.

The capture runs a PipeWire loop on a thread of its own, on the fd from `OpenPipeWireRemote`. It offers shared-memory formats only (no DMA-BUF modifiers), asks for at most 10 frames a second and falls back to the compositor's own rate, and keeps a copy of the latest frame. A screenshot waits 200 ms after the last input, takes that frame, converts it to RGB, scales it down so its long edge is at most 1568 pixels and encodes it as PNG. The tools take coordinates in screenshot pixels; the backend maps them to the stream's logical size, which the portal reports and which differs from the frame size on a scaled display. A pointer call before the first screenshot is refused.

The kill switch is one GlobalShortcuts shortcut, id `kill-switch`, described as "Stop Computer use", with `CTRL+ALT+SHIFT+Escape` as the preferred trigger. Plain Ctrl+Alt+Escape is the shortcut KDE Plasma kills a window with. The user can pick other keys in the desktop's settings, and the desktop may show its own dialog the first time it binds. The daemon binds the shortcut when it arms a session and closes the portal session, which unbinds it, when the session ends. If the shortcut can't be bound, Computer use doesn't start. If the portal stops reporting presses or closes the shortcut's session, the daemon stops Computer use too, because the kill switch could no longer stop it.

Every portal call goes over a session-bus connection the daemon opens for it, never one shared with a UI. Before using it, the daemon registers the connection with the portal's host Registry as `com.theswisscheese.concierge.daemon` (best effort: portals older than xdg-desktop-portal 1.19 don't have the Registry). A hidden desktop entry with that id ships with the daemon, so the desktop can name who asks.

`CheckGrants` reads what the portal frontend offers without opening a session or showing anything: `AvailableDeviceTypes` on RemoteDesktop (keyboard and pointer), `AvailableSourceTypes` on ScreenCast (monitor), and the `version` of GlobalShortcuts. The answer names the first gap ("No desktop portal is running.", "Your desktop's portal doesn't offer Remote Desktop.", and so on), and the backend keeps it for 30 seconds. A daemon without `concierge-computer-use-mcp` next to it reports "Computer use isn't installed." and doesn't ask the portal at all.

## Browser control

Browser control is Claude Code's own Claude in Chrome. `claude` starts with `--chrome` while the Grant is on and with `--no-chrome` otherwise. The explicit `--no-chrome` matters: a user who turned Chrome on in their own Claude Code settings would otherwise hand browser control to every Task, Grant or not. The flag turns one capability on or off. It doesn't change where Claude Code reads its settings, so ADR 0001 still holds. Chrome's per-site permissions stay in force, since Chrome enforces them.

`SpawnSettings` carries the choice as `chrome: bool`, so a warm spare started for a Task without the Grant never serves one with it.

Claude in Chrome talks to `wss://bridge.claudeusercontent.com` and needs a claude.ai sign-in. Below Full access the network is an allowlist, so `concierge-sandbox` adds `bridge.claudeusercontent.com` to the Folder access allowlist (`BROWSER_CONTROL_HOSTS`) while the Task holds the Grant. Home access and Full access have open network and need nothing.

The daemon can't tell whether the Chrome extension is installed or signed in. `CheckGrants` reports Browser control as available when the located `claude` lists `--chrome` in its help, and otherwise tells the user to update Claude Code.

## The Grant on the wire

A Task's Grants travel with its Access level: `grants` on `TaskInfo`, on `CreateTask` and on the `AccessChanged` history entry, `SetGrant` to switch one, `CheckGrants` to ask what the machine can provide. A Grant below its floor fails with `GrantNeedsHigherAccess` and the core message. The daemon builds an `Access` from wire data in one place, so no path can hold a Grant its level doesn't permit. Switching a Grant restarts the Task's `claude` the way an Access level change does, because `--chrome` and `--mcp-config` are fixed at spawn. Lowering the level records a Notice naming the Grants it switched off.

## Considered options

- **Computer use inside `concierge-daemon`.** It saves a crate, but every daemon build and test would link PipeWire and portal code, on machines that may have no desktop session at all.
- **An MCP endpoint the daemon serves over HTTP.** Claude Code could connect to it with no helper binary, but the daemon would need a loopback TCP port and an HTTP stack, and any local process could reach the port. A Unix socket with a per-launch token is narrower.
- **Letting the MCP binary hold the portal session.** It would be simpler, but then a hotkey, a consent prompt or a disconnecting UI would have to reach a second process. The daemon already owns Tasks and UIs.
- **Leaving Chrome to the user's own default.** A Task without the Grant could then drive the browser, which breaks ADR 0008.

## Consequences

- Phase 10 splits in steps. The Grant plumbing, `--chrome` and the sandbox allowlist land first. The crate, the broker and the portal backend follow, then the UI controls.
- `CheckGrants` reports Computer use as available only when `concierge-computer-use-mcp` is installed and the portal frontend offers all three portals. Otherwise it says which piece is missing.
- The daemon links `libpipewire-0.3` on Linux, because it holds the sessions. Building it needs PipeWire's headers and libclang for the bindings; the dev shell and the Nix package provide both. A daemon on a machine without `libpipewire-0.3` won't start, so every package has to ship or depend on it. Loading it with `dlopen` would lift that if a headless install ever matters.
- What the compositor does with the portals can't be tested in CI or by the test suite, which uses fakes. The phase 10 plan lists the manual test steps for KDE Plasma and GNOME.
- A real `--chrome` run needs the Chrome extension and a claude.ai sign-in, so it can't run in CI. Its tests check the arguments `claude` receives.
- Claude in Chrome below Full access is untested against the sandbox, which blocks `AF_UNIX` sockets (ADR 0017) and gives each Task a private `/tmp`. If the extension's native host needs either, Browser control will only work at Home access and Full access, and this ADR gets a follow-up.
