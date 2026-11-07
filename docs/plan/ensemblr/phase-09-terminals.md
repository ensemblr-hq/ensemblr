# Phase 9: Terminals and run scripts

- Linear: [TSC-321](https://linear.app/theswisscheese/issue/TSC-321)
- Milestone: M3 App
- Depends on: [phase 4](phase-04-daemon-workspaces.md), [phase 7](phase-07-app-shell-and-board.md)
- ADRs: 0105, 0107, 0108, 0114, 0115, 0116; Ensemblr 0.2 ADRs 0034, 0078 (behaviour only)
- Crates: new `ensemblr-terminal` under `apps/ensemblr/crates/`; `ensemblr-daemon`, `ensemblr-app`, `ensemblr-ui`, `ensemblr-protocol`, `ensemblr-bench`

## Goal

Terminals that cost nothing when you can't see them. The daemon owns every PTY and its terminal state (ADR 0114), so closing the app stops nothing, and the app draws only the rows that changed in a terminal on screen. On top of that: the dock, run scripts and setup scripts from `.ensemblr/settings.toml`, and Terminal agents.

## Work

1. Read for behaviour, in `/home/psoldunov/Ensemblr/repos/ensemblr/apps/desktop/docs/`: `guide/07-terminals-and-run-scripts.md` and `guide/12-repository-settings.md`, plus Ensemblr 0.2 ADRs 0034 and 0078. Run the `design-taste-frontend` skill (app-screens) for the dock, a terminal, a script pane and the password field. Commit the direction as `docs/plan/ensemblr/design/terminals.md`.
2. **`ensemblr-terminal`**, the daemon side, on `portable-pty` and `alacritty_terminal` (both permissive, ADR 0103):
   - One `Term` per PTY in the daemon, with scrollback capped by the size set in `config.json`.
   - Damage tracking turns each change into a diff of changed rows. Diffs are sent only to clients subscribed to that terminal, coalesced to at most one update per display frame. A terminal nobody watches does no work beyond parsing its output.
   - Input, resize and selection requests, with the protocol types and tests in `ensemblr-protocol`.
3. **The terminal view** in `ensemblr-app`:
   - Draws the grid from the daemon's snapshot plus diffs, through a cached glyph atlas, with the bundled JetBrains Mono Nerd Font (in `ensemblr-ui`'s assets, with its OFL license file).
   - Selection, copy, clickable links, and attaching a selection to chat (it becomes a composer attachment from phase 8).
   - A hidden terminal holds no rendered rows.
4. **The dock:**
   - Setup, Run and Terminal tabs, the open tab remembered per workspace;
   - toggle-dock and new-terminal as commands;
   - an interactive shell runs the user's login shell;
   - several terminals per workspace.
5. **Run scripts** from `[scripts.run.*]`:
   - `command`, `icon` (the 57 names from 0.2 map onto bundled icons, with a test that every name resolves), `default`, `available_in` (only `local` is offered) and `run_mode`;
   - start-or-stop the default script as a command;
   - an "Open :PORT" action when the script prints a listening address;
   - the archive script runs when a workspace is archived (phase 4's archive calls it).
6. **Setup script panes**: read-only, fed by phase 4's setup runner. When a password prompt is detected, a masked field appears and the value is never stored (0.2 ADR 0078). Scripts run under a POSIX shell, with the login shell's `PATH` unless an Environment layer sets `PATH`, even to an empty value: `config.json`'s `environment` or the repository's personal variables. `[environment_variables]` in `.ensemblr/settings.toml` does nothing, as in 0.2.
7. **Environment:** every terminal and script gets `ENSEMBLR_ROOT_PATH`, `ENSEMBLR_WORKSPACE_NAME`, `ENSEMBLR_WORKSPACE_PATH`, `ENSEMBLR_DEFAULT_BRANCH` and `ENSEMBLR_PORT`. Each workspace gets one port from 41000 to 41999, stable while it exists. The names and the range are contracts from guide 07 (ADR 0107).
8. **Daemon restarts:**
   - closing the app leaves every terminal running;
   - when the daemon stops, interactive terminals save their scrollback to `.context/terminals/`;
   - after a restart, each comes back as read-only history above a fresh shell.
9. **Secrets:** add the output redactor as an interface now; it's a no-op until phase 14 hands it resolved secret values.
10. **Terminal agents** (Claude Code, Codex and Vibe running in their own TUIs) start from a command behind a setting that's off by default, and run in a dock tab. Phase 12 adds the control layer's env and MCP config to them. ADR 0141 removed them later.
11. **Command table:** add every command this phase creates (toggle dock, new terminal, close terminal, next and previous terminal, run or stop the default script, the per-script run commands, attach selection to chat) to phase 7's table. The macOS menu stays complete and no chord has two meanings.
12. **Bench:**
    - The scenario gains 10 terminals across its workspaces, printing about 200 lines a second in total, one of them in the visible workspace's dock.
    - Measure the daemon's cost per terminal, the app's frame times with the dock open, and the app's CPU with every terminal hidden.
    - Fix until ADR 0108's budgets hold.
13. **Snapshots and taste:**
    - `just ui-snapshots` adds the dock in each tab, a terminal showing colour and wide glyphs, a running script with its Open :PORT action, a setup pane with the masked field, and the restored-history state;
    - each at the five sizes, light and dark, in both chromes;
    - run the taste skill on them and fix what it flags.
14. **Mac:** run `nix develop -c just mac-check` (PTYs differ on macOS), and `just mac-ui-capture` for the dock where the Mac allows.

## Done when

- `nix develop -c just check` is green for both apps, the icon-name test included.
- `vim`, `htop` and a 256-colour test script render correctly in the terminal view. Resizing reflows. Selection and copy work.
- Quitting and reopening the app finds every terminal still running. Restarting the daemon restores the scrollback as history.
- Every run script in this repo's `.ensemblr/settings.toml` starts and stops from the dock, with the five variables set.
- `nix develop -c just bench` is within every ADR 0108 budget with the terminals running. Hidden terminals add no measurable app CPU. The summary is committed as `docs/plan/ensemblr/bench/phase-09.md`.
- `just ui-snapshots` covers each state above at every size, light and dark, in both chromes, and the taste skill's findings are fixed.
- `nix develop -c just mac-check` is green, and the Mac captures are committed or their absence logged.
- Tests used temp dirs only (ADR 0106).
- TSC-321 is In Review, with a comment giving the bench numbers, the snapshot paths and any assumption logged in `docs/plan/ensemblr/ASSUMPTIONS.md`.
