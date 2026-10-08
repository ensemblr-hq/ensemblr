# Phase 8: Quick panel latency

Phase 8's budget: the Quick panel is visible within 100 ms of the hotkey. This file also keeps the time to Claude's first token, which the warm spare is meant to bring down.

Both numbers come from the UI's own log. Run it with `CONCIERGE_LOG=concierge::latency=info` and it writes one line per event:

- `quick_panel_visible`: from the moment the command that opens the panel reaches the UI process (the portal's `Activated` signal, a D-Bus `Activate` call, a tray click or the `--quick-panel` start) to the moment GPUI starts the panel's first frame. `source` says which.
- `first_token`: from `TaskModel::send` in the UI to the first `Update::Text` of that turn arriving in the UI.

## Hotkey to visible

| Date | Machine | Compositor | GPU | Build | Path | n | Median | p95 | Worst |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-10-08 | i9-12900K, 24 threads, 3840x2160 at 144 Hz | KDE Plasma 6.7.5, KWin Wayland, layer surface | Radeon RX 7900 XTX, RADV, Vulkan | release, Rust 1.99.0, uncommitted tree on `f250ef1` | D-Bus `Activate` | 30 | 13.9 ms | 19.0 ms | 65.8 ms |

All 30 opens are inside the 100 ms budget. The worst one was the first open after the UI started; every later open took between 13.0 and 19.0 ms.

How it was run: a release build started with `--hidden`, `CONCIERGE_SOCKET` pointing at a path with no daemon behind it, and `CONCIERGE_NO_GLOBAL_SHORTCUTS=1`, so the portal was never asked and no shortcut changed on the desktop. A script then ran `concierge-linux --quick-panel` 30 times to open the panel and 30 more to close it, with pauses of 0.8 s and 0.5 s, and collected the `quick_panel_visible` lines.

What the number leaves out:

- The portal. A real hotkey press goes from the compositor through `xdg-desktop-portal` to the UI's `Activated` signal before the clock starts. This run started the clock at the D-Bus call instead, which skips that hop. Measuring it needs the shortcut bound on a desktop where the confirmation dialog is acceptable.
- The second process. Starting `concierge-linux --quick-panel` and its D-Bus call happen before the clock starts. A compositor binding pays that cost; the portal path doesn't.
- Drawing and presentation. The clock stops when GPUI starts the first frame (`on_next_frame` fires before the frame is drawn and presented), not when the compositor puts it on screen. That leaves out drawing the frame, which was not measured, and up to one refresh (7 ms at 144 Hz).
- A connected daemon. The panel opened with nothing to talk to. It reads nothing from the daemon before it shows, so this shouldn't change the number.

## Send to first token

| Date | Machine | Daemon | Warm spare | n | Median | p95 |
| --- | --- | --- | --- | --- | --- | --- |
| pending: warm-spare hand-off | | | | | | |

The UI logs `first_token` for every turn, in the Quick panel and the Main window alike. The warm spare isn't wired yet; the hand-off that wires it (ADR 0023) records the numbers here, with and without the spare, against a logged-in `claude`.
