# Phase 8: Quick panel latency

Phase 8's budget: the Quick panel is visible within 100 ms of the hotkey. This file also keeps the time to Claude's first token, which the warm spare brings down (ADR 0023).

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

| Date | Machine | Daemon | Claude Code | Warm spare | n | Median | Min | Max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-10-09 | i9-12900K, 62 GB | debug build of this tree | 2.1.292, claude.ai Max login, default model | off | 6 | 5581 ms | 5082 ms | 6937 ms |
| 2026-10-09 | same | same | same | on | 6 | 3484 ms | 3116 ms | 4012 ms |

With the spare the first token comes about 2.1 seconds sooner (38%). Six runs per mode is too few for a p95, so the table gives the extremes.

Every run, in milliseconds from `send_message` to the first `Update::Text`:

- spare off: 5825, 6937, 5220, 6178, 5338, 5082
- spare on: 3418, 3116, 3732, 3549, 4012, 3348

How it was run: a private daemon built from this tree in the foreground, with `CONCIERGE_SOCKET`, `CONCIERGE_WEBHOOK_PORT` and the four XDG directories pointing into a temp directory, so it touched neither the user's daemon nor its history. `HOME` stayed the real one, because `claude` keeps its login there. A throwaway client created a Chat, subscribed to it, sent "Reply with exactly: ok", and timed the call from just before `send_message` to the first text delta. It waited 8 seconds between Chats, so the next spare was ready. The modes alternated (off, on, off, on, three Chats each, a new daemon each time), so a warm file cache doesn't favor one of them. Each run's Chat answered `ok`. Twelve Chats in all; the temp directory and the twelve transcripts `claude` wrote under `~/.claude/projects/` were deleted afterwards.

What the numbers leave out and show:

- Creating the Chat took 3 to 13 ms with or without the spare, and `send_message` returned in under 5 ms. The 2.1 seconds is the CLI's startup, which the spare moves out of the path.
- The remaining 3.5 seconds is the API's time to the first token for this prompt, plus whatever Claude Code does between taking the message and calling the API. The spare doesn't touch it.
- These are the daemon's numbers. The UI's `first_token` line adds the trip to the UI process, which this run didn't include.
- The daemon logs `a warm spare is ready` about 2 seconds after each hand-off, which is how long one `claude` takes to start here. A Chat created inside that window starts its own `claude` and gets the cold number.
