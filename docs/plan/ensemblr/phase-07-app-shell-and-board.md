# Phase 7: App shell, sidebar and board

- Linear: [TSC-319](https://linear.app/theswisscheese/issue/TSC-319)
- Milestone: M3 App
- Depends on: [phase 4](phase-04-daemon-workspaces.md), [phase 5](phase-05-benchmark.md)
- ADRs: 0105, 0108, 0115, 0116; Concierge 0063; Ensemblr 0.2 ADR 0046 (behaviour only)
- Crates: new `ensemblr-app` under `apps/ensemblr/crates/`; `ensemblr-ui`, `ensemblr-client`, `ensemblr-bench`

## Goal

The GPUI app's frame, designed fresh in Concierge's visual language (ADR 0116, 0119; the values are in [`design-language.md`](design-language.md)): the window and its title bar on Linux and macOS, the sidebar of Projects and Workspaces, and the board. One command table drives the native macOS menu bar, the in-app menus and, from phase 15, the command palette. The frame stays inside ADR 0108's frame budgets with 50 agents streaming.

## Work

1. **Design before code.** Run the `design-taste-frontend` skill (its app-screens run) for the shell, the sidebar, the board and the workspace landing. Feed it what each view must do, from `guide/04-concepts.md`, `guide/05-workspaces.md` and `ux-conventions.md` in `/home/psoldunov/Ensemblr/repos/ensemblr/apps/desktop/docs/`. Use those for what the views must offer, never for how the old app looked (ADR 0103).

   Commit the direction as `docs/plan/ensemblr/design/shell.md`. It covers:
   - the regions and why (four regions are the starting frame, and the note may change them with reasons);
   - density, type scale and colour tokens from `ensemblr-ui`'s theme;
   - the minimum window size;
   - the empty, loading, error and crowded states of each view, and the keyboard map.
2. **The command table**, in `ensemblr-app/src/command.rs`, one place for every command: id, label, its group in the menu, an optional accelerator, and whether a handler is live in the current context.
   - **macOS menu bar:** built from the table.
   - **In-app menus:** context menus and the title bar menu on Linux, built from the same table.
   - **Command palette:** phase 15 builds it from the same table.
   - **Missing handler:** an item with no handler in the current context is shown disabled, never hidden and never dead.
   - **Accelerators:** a command gets one only when the chord has one meaning app-wide. AppKit matches key equivalents before the window sees the key, so a menu item showing a shortcut claims it everywhere. This is the rule of Ensemblr 0.2 ADR 0046, rebuilt fresh.
   - **Tests:** every command in the table has a handler or a reason to be disabled, and no two commands share an accelerator.
3. **Window and title bar**: one `TitleBar` component in `ensemblr-ui` with a platform parameter.
   - **macOS:** follow Concierge ADR 0063. Windows open with `TitlebarOptions { appears_transparent: true, traffic_light_position: Some(…) }`, and the layout reserves the traffic lights' space on the left and aligns its own controls with them vertically. A double click follows the system setting. UI text uses `.SystemUIFont`. The chrome blurs what's behind the window, as Concierge does.
   - **Linux:** the component draws its own window controls, matching Concierge's `window_frame`.
   - **Window state:** size and position persist where the platform allows (Wayland forbids positioning).
4. **Sidebar**:
   - Projects grouped, each with its Workspaces;
   - per workspace: change stats (+/−), pin, an unread mark, a running indicator, collapse and ordering;
   - a footer showing the daemon connection and each Harness's readiness;
   - virtualized, so 50 workspaces cost what's on screen.

   The sidebar subscribes to summaries only (ADR 0108).
5. **Board**:
   - five columns, Backlog, In progress, In review, Done and Canceled;
   - drag to move between columns and reorder within one, with the same moves by keyboard;
   - a card menu built from the command table;
   - a reserved place for tracker issues, which phase 14 fills;
   - columns virtualized.

   The column change is a daemon request; the app holds no board state of its own (ADR 0105).
6. **Workspace landing:** the summary card for a workspace with no chat open.
6a. **Tray and menu bar icon**, so Ensemblr works in the background the way Concierge does:
   - **Shared code first:** move Concierge's tray (`concierge-app/src/tray/`, ksni on Linux, `tray-icon` on macOS) and open-at-login code (`open_at_login/`, `login_item.rs`, Concierge ADR 0081) into a new shared crate, `crates/ensemblr-desktop` (Apache-2.0). Concierge keeps working through it unchanged, checked by its own tests and pixel-identical snapshots.
   - **Closing the window:** the window closes, the app stays in the tray, and agents keep running in the daemon (ADR 0105). The tray says so the first time.
   - **Quitting:** Quit Ensemblr closes the app and leaves the daemon running. A separate "Stop all agents and quit" names how many sessions it would stop and asks first.
   - **The icon:** it shows when agents are running, and when something needs the user (an approval, a question, a failure). On macOS it's a template image that follows the menu bar's light or dark appearance.
   - **The menu:** open Ensemblr; the workspaces with running or waiting agents, each opening that workspace; the two quit items. It's built from the command table, so it follows the same rules as every other menu.
   - **Notifications:** an approval or question in a hidden window posts a desktop notification that opens the right chat.
   - **Open at login:** a setting, off by default, as Concierge ADR 0081 does it. It starts the app hidden in the tray.
   - **Snapshots:** add the tray menu to `just ui-snapshots`. Check the icon on the Mac with `just mac-ui-capture`.
6b. **History:** archived Workspaces, with Restore and Delete… on each row. An unlocked row can be ticked. Select-all skips locked rows, and the bar over the rows deletes the ticked Workspaces after one confirmation. Each row can be locked or unlocked (ADR 0230) ([`design/shell.md`](design/shell.md)).
7. **App frame timing** in `just bench`. `ensemblr-app --bench` connects to the bench daemon, shows the scenario's visible workspace, and records frame times from GPUI's frame callbacks and the time from a synthetic key event to the frame that shows it. The bench report gains the app's p99 frame time, input latency, workspace switch time, and the app's CPU and RSS.
8. **Snapshots:** `just ui-snapshots` covers `ensemblr-app` through `ensemblr-ui`'s snapshot helper. Each view and state is rendered at the minimum size, 1280x800, 1440x900, 1920x1080 and 2560x1440, light and dark, and with both platform chromes. Linux renders the macOS title bar through the platform parameter, so every size is checked without a Mac.
9. **Taste review:** run the skill again on the rendered snapshots of every view, fix what it flags, and record what changed in the design note.
10. **On the Mac:** run `nix develop -c just mac-check`. Then add `just mac-ui-capture`, which rsyncs, builds `ensemblr-app` on the Mac at `CONCIERGE_MAC_HOST`, launches it with a bench daemon, and captures the menu bar and the title bar with `screencapture`. That needs a logged-in GUI session that allows screen capture over SSH. If the Mac doesn't allow it, log that in `ASSUMPTIONS.md`, and leave the recipe ready for the morning.

## Done when

- `nix develop -c just check` is green for both apps, the command table tests included.
- `nix develop -c just bench` is within every ADR 0108 budget, the app's frame, input and switch budgets included. The summary is committed as `docs/plan/ensemblr/bench/phase-07.md`.
- `just ui-snapshots` renders every view at all five sizes, light and dark, in both chromes. The taste skill's findings are fixed, and the design note records them.
- In the macOS chrome snapshots, nothing sits under the traffic lights, and the title bar's controls line up with them.
- Closing the window leaves the tray icon and the agents running. Reopening from the tray shows the same state. Quit Ensemblr leaves the daemon running, and "Stop all agents and quit" stops it after asking. Concierge's tray and open-at-login still work from `ensemblr-desktop`.
- `nix develop -c just mac-check` is green. The `screencapture` images are committed under `docs/plan/ensemblr/design/mac/`, or their absence is logged in `ASSUMPTIONS.md`.
- Tests used temp dirs only (ADR 0106).
- TSC-319 is In Review, with a comment giving the bench numbers, the snapshot paths and any assumption logged.
