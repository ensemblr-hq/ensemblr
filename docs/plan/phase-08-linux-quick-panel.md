# Phase 8: Linux Quick panel and global hotkey

- Linear: [THE-243](https://linear.app/theswisscheese/issue/THE-243)
- Milestone: M2 Linux app
- Depends on: [phase 7](phase-07-linux-main-window.md)
- ADRs: 0001, 0005
- Crate: `concierge-linux`

## Goal

The Quick panel drops in near the top of the screen from the tray icon or a
global hotkey, then grows to show the answer. The first token arrives as fast
as the warm spare from [phase 2](phase-02-claude-driver.md) allows.

## Work

- The Quick panel is a wlr-layer-shell surface anchored to the top. GNOME has
  no layer-shell, so there it is a regular window.
- KWin background blur now, and `ext-background-effect-v1` once the open Zed
  pull requests land.
- The global hotkey goes through the XDG GlobalShortcuts portal with `ashpd`.
  KDE, GNOME 48+ and Hyprland have the portal.
- COSMIC and wlroots compositors don't have it yet. For them, add a
  `concierge-linux --quick-panel` command that signals the running UI, and
  document binding it in the compositor's own config.
- Pop a Task out of the Quick panel into the Main window.
- Latency budget: the panel is visible within 100 ms of the hotkey. Measure
  time to first token and keep a record of it.

## Done when

- On KDE Plasma, GNOME 48+, Hyprland and Sway, the panel opens from the hotkey
  or the documented fallback, answers, and pops out into the Main window.
- A recorded measurement shows hotkey-to-panel latency inside the budget.
