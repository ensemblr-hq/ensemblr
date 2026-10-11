# A click on a notification opens its Task in the Main window

The daemon raises a desktop notification when a Task waits for an approval or an answer and no client is subscribed to it (phase 4, ADR 0038). On Linux it ran `busctl` once per notification and passed no actions. Clicking the notification on KDE Plasma did nothing: the notification had no action to invoke, and the connection that raised it was gone before anyone clicked.

**The daemon raises notifications on a session bus connection it keeps.** It already links zbus for logind (ADR 0021), so `busctl` goes. One connection, opened at the first notification and again after the bus goes away, calls `Notify` and listens for the server's `ActionInvoked`, `ActivationToken` and `NotificationClosed`. Plasma sends those only to the connection that raised the notification, so a one-shot call can't hear them.

**Each notification has a `default` action and names the app's desktop entry.** A click on the notification invokes `default`. The `desktop-entry` hint is `dev.soldunov.concierge` (ADR 0037), so the desktop shows Concierge's name and icon. The daemon remembers which Task each notification id is for, the newest 64 of them, and forgets one when the server says it closed.

**A click asks the running UI to open the Task.** The UI's Control object (ADR 0020) gets `OpenTask(task, platform_data)`. `task` is the Task id as a string, and `platform_data` carries the `activation-token` the server sent for the click when it sent one. The UI opens the Task in the Main window and brings the window forward, as it does for a Share into a named Task. A `task` that isn't a Task id is refused with `InvalidArgs`.

**When the UI isn't running, nothing opens.** The call fails because nobody owns `dev.soldunov.concierge`, and the daemon logs it. The notification's body still says how to answer from the terminal.

## Considered options

- **The UI raises the notifications.** It could handle the click itself. But the daemon is what knows nobody is watching a Task (ADR 0003), and with the UI closed nobody would be told at all.
- **The daemon starts the UI when a click comes and the UI isn't running.** The UI would run inside the daemon's systemd unit, and a restart (ADR 0025) kills whatever is left in the unit under `KillMode=mixed`. Inside the AppImage the binary also lives in the daemon's mount.
- **A D-Bus service file, so the bus starts the UI for `OpenTask`.** This is the freedesktop way to cover a closed UI, and `gdbus call` would start the app too. It needs the file in the Nix package, the home-manager module and the AppImage's `--install`, and none of those can be tried here. It stays open as a follow-up; nothing in this ADR is in its way.
- **Keeping `busctl` and listening with `busctl monitor`.** The monitor is another connection, so Plasma's targeted signals never reach it.

## Consequences

- The daemon and the UI change together. A new daemon that clicks through to an older UI gets `UnknownMethod` and logs it.
- The UI reads the activation token but can't yet give an open window focus with it (ADR 0020). On a compositor that denies focus to a window nobody clicked, the Main window shows the right Task but may only ask for attention.
- macOS still only logs; phase 13 brings its notifier.
- The wire protocol doesn't change, so `PROTOCOL_VERSION` stays where it is.
