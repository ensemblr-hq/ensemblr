# Phase 8: Linux Quick panel and global hotkey

- Linear: [THE-243](https://linear.app/theswisscheese/issue/THE-243)
- Milestone: M2 Linux app
- Depends on: [phase 7](phase-07-linux-main-window.md)
- ADRs: 0001, 0005, 0020, 0023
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

## What was built

ADR 0020 records the decisions. In `concierge-linux`:

- `command`: `UiCommand`, what the tray, the hotkey and a second launch ask
  for. One consumer in `app` carries every command out.
- `control` and `launch`: the UI is one instance per session. It owns
  `com.theswisscheese.concierge` on the session bus and serves
  `Activate("main" | "quick-panel")`. A second `concierge-linux` forwards its
  request and exits; `--quick-panel` toggles the panel, a plain launch brings
  the Main window forward, `--hidden` forwards nothing.
- `hotkey`: binds every shortcut in one GlobalShortcuts portal session,
  suggesting Ctrl+Alt+Space. When the portal is missing or refuses, the Main
  window says to bind `concierge-linux --quick-panel` instead.
  `CONCIERGE_NO_GLOBAL_SHORTCUTS` turns the portal off for development.
- `ui::overlay`: opens a top-anchored layer surface, or a borderless normal
  window where there is no layer shell (GNOME, X11). Phase 10 reuses it.
- `model::quick`, `state::quick` and `ui::quick_panel`: the panel creates a
  Chat without opening it in the Main window, streams the answer as
  markdown, says when Claude needs permission, and pops the Chat out into the
  Main window. Esc closes it; the hotkey toggles it. It asks KWin for blur.
  Files dropped on it, and files and pictures pasted into it, go with the
  next question as Attachments (ADR 0035).
- The tray menu has a "Quick panel" item. Clicking the icon still opens the
  Main window.
- The Share picker (ADR 0036), an overlay like the panel: `--share`, the
  files and links a desktop passes, `concierge://share` links and D-Bus
  `Share(share, platform_data)` open it, and a second shortcut, "Send
  selection to Concierge" (`--share-selection` without the portal), opens
  it with the selected text. Picking a Task puts what was shared in its
  Composer, unsent. `docs/linux-share.md` lists every way in.
- `latency`: logs `quick_panel_visible` and `first_token` under
  `concierge::latency`.

`docs/linux-quick-panel.md` explains the bindings for each desktop.
`docs/measurements/phase-08-quick-panel-latency.md` has the measurements:
13.9 ms median and 19.0 ms p95 from a D-Bus `Activate` call to the moment
GPUI starts the panel's first frame on KDE Plasma 6.7, and the time to first
token with and without the warm spare.

The warm spare (ADR 0023) is wired into the daemon: it keeps one `claude`
running for the next plain Chat, with a Task id and Scratch reserved for it,
and `Registry::create` hands it over. With it the first token took 3.5 s at
the median instead of 5.6 s on the development machine. `CONCIERGE_WARM_SPARE=0`
turns it off.

Still open:

- The portal's own latency, which the automated run left out.
- Manual checks on GNOME 48, Hyprland and Sway, and of the portal path on
  KDE, which the automated run left alone to keep the desktop's shortcut
  settings unchanged.
- `ext-background-effect-v1` blur waits for a GPUI Kit release whose GPUI has
  a binding for it.
