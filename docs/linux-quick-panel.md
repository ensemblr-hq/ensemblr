# Opening the Quick panel on Linux

The Quick panel opens from the tray icon's "Quick panel" item, from a global keyboard shortcut, or from the command `concierge-linux --quick-panel`. The command and the shortcut both toggle: press the key again and the panel closes. Esc closes it too.

Concierge asks the desktop for the shortcut through the XDG GlobalShortcuts portal and suggests Ctrl+Alt+Space. KDE Plasma, GNOME 48 and later and Hyprland have the portal. Sway, COSMIC and the other wlroots compositors don't, and there you bind the command yourself. When the portal is missing or refuses, the Main window says so once per start.

`concierge-linux --quick-panel` reaches the Concierge that is already running over D-Bus and exits. If none is running, it starts Concierge with only the Quick panel open. The examples below assume `concierge-linux` is on your `PATH`; in a development checkout use the full path, such as `target/release/concierge-linux`.

## KDE Plasma

The first time Concierge starts, Plasma asks you to confirm the shortcut. To change it later, open System Settings, then Keyboard, then Shortcuts, and find Concierge.

If the portal isn't there, add the command under System Settings, Keyboard, Shortcuts, "Add New", "Command or Script".

KWin blurs what is behind the panel without any setup.

## GNOME 48 and later

GNOME asks you to confirm the shortcut the first time Concierge starts. On older GNOME, or to bind the command instead, open Settings, Keyboard, "View and Customize Shortcuts", "Custom Shortcuts", and add `concierge-linux --quick-panel`.

GNOME has no layer shell, so the panel is a normal borderless window there, and GNOME decides where it goes. The panel's background is nearly opaque because GNOME doesn't blur it.

## Hyprland

Hyprland has the portal through `xdg-desktop-portal-hyprland`, so the shortcut normally just works. To bind the command yourself, add to `hyprland.conf`:

```
bind = CTRL ALT, space, exec, concierge-linux --quick-panel
```

Hyprland blurs layer surfaces only when a rule asks for it. The panel's layer namespace is `concierge-quick-panel`:

```
layerrule = blur, concierge-quick-panel
```

Hyprland has changed its rule syntax between releases. If the line above doesn't parse, write the same rule in the form the Hyprland wiki gives for your version.

## Sway and other wlroots compositors

Sway has no GlobalShortcuts portal. Add to `~/.config/sway/config`:

```
bindsym Ctrl+Alt+space exec concierge-linux --quick-panel
```

Sway doesn't blur. Other wlroots compositors work the same way: bind the command in their config.

## COSMIC

COSMIC has no GlobalShortcuts portal yet. Open Settings, Keyboard, "Keyboard Shortcuts", "Custom Shortcuts", add a shortcut, and set its command to `concierge-linux --quick-panel`.

## From a script

The running Concierge answers on the session bus, so anything that can call D-Bus can open the panel:

```
gdbus call --session \
  --dest com.theswisscheese.concierge \
  --object-path /com/theswisscheese/concierge \
  --method com.theswisscheese.concierge.Control.Activate quick-panel
```

`main` instead of `quick-panel` brings the Main window forward.

## For developers

Set `CONCIERGE_NO_GLOBAL_SHORTCUTS=1` to keep a build away from the portal: it binds no shortcut and shows no confirmation dialog, so a desktop's shortcut settings stay as they are. Set `CONCIERGE_LOG=concierge::latency=info` to log how long the panel takes to show (`quick_panel_visible`) and how long Claude takes to send its first token (`first_token`). See `docs/measurements/phase-08-quick-panel-latency.md` for the numbers so far.
