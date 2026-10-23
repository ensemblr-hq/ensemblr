# The daemon owns terminals, and the app draws only what is visible

A workspace has a dock of terminals: the setup script, run scripts, interactive shells and Terminal agents (ADR 0110). With 50 agents across 10 workspaces (ADR 0108), dozens of terminals can be writing at once while the user looks at one. Ensemblr 0.2 kept its PTYs in the main process and sent their bytes to xterm.js in the renderer, which parsed every byte whether or not the terminal was on screen. This decides where terminals live and what crosses to the app.

## Decision

**PTYs and terminal state live in the daemon.** The daemon opens each PTY with `portable-pty` and feeds its output into an `alacritty_terminal` grid that it owns. Both crates are permissive (ADR 0103). Because the daemon holds the grid, a terminal keeps running and keeps its scrollback when the app quits or restarts (ADR 0105), and the app shows it again exactly where it was.

**The app subscribes only to the terminals on screen.** While a terminal is visible, the daemon sends the app the rows that changed since the last frame, coalesced to the display's frame rate, with the cursor and selection. The app never receives raw bytes, and doesn't parse escape sequences. When a terminal leaves the screen, the subscription ends and the terminal costs the app one status line: running, exited with a code, or waiting for input.

**Scrollback is bounded.** Each terminal keeps a scrollback limit in megabytes, set in Settings, and drops the oldest lines past it. An interactive terminal's scrollback is saved when the daemon stops, so it comes back after a restart, and is kept on archive under `.context/terminals/`.

**Every terminal gets the same environment.** A GUI launch has no login shell, so when the workspace's environment has no `PATH` key, the daemon resolves the login shell's `PATH` for the worktree and uses it. A `PATH` key, even an empty one, turns that off, as in 0.2. The reserved `ENSEMBLR_*` variables are set for every terminal, including a port per workspace in 41000 to 41999. Interactive terminals run the user's login shell; scripts run under a POSIX shell.

**Script panes are read only.** The setup and run panes accept no typing. When the daemon sees a password prompt, the pane shows a masked field. The value goes to the PTY and is never stored or logged (Ensemblr 0.2 ADR 0078).

**The redactor runs in the daemon.** Secret values that Infisical resolved for a terminal are replaced with `[redacted:NAME]` before rows reach the app, the scrollback file or the control layer.

**One terminal service starts every process.** The dock, run scripts and the four control tools that start processes (`start_terminal`, `write_terminal`, `run_queued`, `launch_harness`) all go through it. So the guardrails, the compute queue, redaction and any later sandbox (ADR 0109) apply to all of them.

## Considered options

- **PTYs in the app, as 0.2 did in its main process.** Quitting the app would kill the user's shells and every agent's dev server.
- **Send raw bytes and emulate in the app.** Every hidden terminal would still cost a parser in the app, which is where 0.2 lost time.
- **A different emulator.** Zed's `terminal` crate is GPL (ADR 0103). `alacritty_terminal` is what Zed's crate wraps, and its license fits.

## Consequences

- The daemon's memory grows with the number of terminals and their scrollback, so `just bench` counts terminals in its budget.
- Selection and copy work from the daemon's grid, so copying a long range doesn't need the whole scrollback in the app.
- A Terminal agent's TUI draws through the same grid. A full-screen TUI updates many rows per frame, and the coalescing keeps that to one update per frame.
- The terminal view is new GPUI code in `ensemblr-app`. It can't reuse Zed's `terminal_view`, which is GPL.
