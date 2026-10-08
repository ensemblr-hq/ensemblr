# Computer use is an MCP server the daemon provides

The `claude` CLI has no computer-use mode as of 2.1.29x. It has `--chrome` for driving the browser, but nothing for the desktop. So the daemon ships its own MCP server with tools for taking screenshots and moving the pointer, clicking and typing, and attaches it only to Tasks that hold the Computer use Grant. On macOS it uses ScreenCaptureKit for capture and CGEvent for input, which requires the Screen Recording and Accessibility permissions. On Linux it uses the xdg-desktop-portal ScreenCast and RemoteDesktop portals (libei) through `ashpd`. Each compositor shows its own consent dialog, and a desktop without those portals doesn't get Computer use.

Browser control is different: it goes through Claude Code's own Chrome integration (`--chrome`), and Chrome's per-site permissions stay in force.

Both Grants act outside the OS sandbox from ADR 0004. That is why they're separate from the Access level ladder and come with floors: Folder access for Browser control and Full access for Computer use. Computer use also gets a consent prompt each time a Task starts using it, an overlay that stays on screen, and a kill-switch hotkey that the daemon enforces no matter what Claude is doing.
