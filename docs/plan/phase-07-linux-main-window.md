# Phase 7: Linux UI: tray and Main window

- Linear: [THE-241](https://linear.app/theswisscheese/issue/THE-241)
- Milestone: M2 Linux app
- Depends on: [phase 4](phase-04-daemon-protocol-client.md). Can run
  alongside phases 5 and 6.
- ADRs: 0002, 0003, 0005
- Crate: `concierge-linux`

## Goal

A resident GPUI app that starts at login with its windows hidden, owns the
tray icon and shows the Main window. Everything it shows comes from the daemon
through `concierge-client`.

## Work

- Pin `gpui` and `gpui-component` to one Zed commit and add the Zed repository
  to `allow-git` in `deny.toml`. `concierge-linux` keeps a stub `main` on
  macOS so the workspace builds there.
- A tray icon over StatusNotifierItem, for example with the `ksni` crate.
  GNOME needs the AppIndicator extension, so say that in the UI when the tray
  can't register.
- The Main window: a Task sidebar with Projects, standalone Tasks and
  Automations; a Task view with streaming text, tool calls and Outputs;
  permission request cards for Ask mode; pickers for Access level, Approval
  mode and Grants (Grants stay disabled until
  [phase 10](phase-10-linux-grants.md)); search over the store.
- New Chat, new Cowork task, new Project, and attaching a Folder through the
  XDG file chooser portal (`ashpd`). Instructions open in the user's editor.
- Clear states for an unreachable daemon, a version mismatch and a `claude`
  that isn't logged in.
- No behaviour in the UI. If the SwiftUI app would need the same logic, it
  belongs in the daemon.
- View-model tests with GPUI's test context.

## Done when

- On KDE Plasma and Hyprland a user can start a Chat and a Cowork task,
  approve a write in Ask mode, change the Access level, see Outputs and find
  an old Task through search.
- Killing and restarting the UI leaves running Tasks untouched.
