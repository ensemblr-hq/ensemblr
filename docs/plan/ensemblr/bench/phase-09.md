# Bench: phase 9

From `nix develop -c just bench`, run twice on 8f762fc0, where phases 9 and 10 were integrated together; phase 10's summary (`phase-10.md`) comes from the same two runs and the soak. Both runs pass every budget. The tables below are the second run's. The tree was dirty only by this file's draft.

Phase 9 adds terminals. Each of the 10 Workspaces runs a printer script at 20 lines a second, and the bench's client follows the visible Workspace's terminal at 120 × 30 and times the stamps in its rows. After the 60 s stream, the app opens the dock on that terminal for 30 s, closes it and counts the terminal frames it still receives over 15 s. The measured run now ends on the Workspace view, so the bench's hidden window, the printers printing with nobody watching, measures the app with its dock collapsed instead of on the Board.

## Against phase 8

| Measure | Phase 8 | Phase 9 and 10, run 1 / 2 |
|---|---|---|
| update_latency_p99 | 2.3 ms | 2.1 / 2.2 ms |
| terminal_latency_p99 | | 0.7 / 0.6 ms |
| daemon_cpu_load | 4.4 % | 5.4 / 5.5 % |
| daemon_rss_load | 37.3 MB | 113.4 / 114.1 MB |
| daemon_ready | 25.2 ms | 19.0 / 11.7 ms |
| daemon_ready_loaded | 25.1 ms | 19.0 / 18.8 ms |
| Frames out/s | 339.4 | 358.8 / 359.1 |
| app_cold_start (worst of 5) | 123.6 ms | 113.5 / 119.3 ms |
| app_frame_p99 | 7.1 ms | 4.7 / 5.3 ms |
| app_frame_max | 9.0 ms | 9.6 / 8.5 ms |
| dock-open frame p99 / max | | 3.8 / 6.9 ms, 3.7 / 7.0 ms |
| app_terminal_frames_hidden | | 0 / 0 frames |
| app_cpu_hidden_terminals | | 0.0 / 0.0 % |
| app_input_p99 (sidebar filter) | 13.7 ms | 10.7 / 11.5 ms |
| app_composer_input_p99 | 12.5 ms | 10.2 / 11.6 ms |
| app_transcript_first_paint | 25.3 ms | 24.7 / 26.1 ms |
| app_fling_frame_p99 | 6.1 ms | 3.6 / 4.6 ms |
| app_fling_frame_max | 7.2 ms | 6.7 / 6.3 ms |
| app_switch_p99 | 18.1 ms | 14.7 / 16.1 ms |
| App CPU, stream | 32.0 % | 30.8 / 28.7 % |
| App CPU, dock-open | | 31.5 / 30.9 % |
| App CPU, board | 22.5 % | 19.6 / 28.7 % |
| app_rss_load | 322.9 MB | 333.6 / 331.1 MB |
| app_daemon_cpu_idle | 0.0 % | 0.0 / 0.0 % |

The visible terminal adds 20 frames and about 187 KB a second to what the daemon sends, and the ten terminals cost it about a point of CPU (0.1 % each). They also account for nearly all of the daemon's RSS growth, 37 to 114 MB. A run of the daemon alone, where the bench seeds no diff fixture, measured 112 MB, so phase 10's fixture adds little. A terminal starts at about 3 MB; the other 4.5 MB or so each is the history it keeps, which its scrollback caps at 10 MB of cells by default. Over the 30-minute soak the daemon settled at about 185 MB and grew 0.3 % after its warm-up (`phase-10.md`).

The app's frames cost less than phase 8's while it does more: stream p99 went from 7.1 to 4.7-5.3 ms and the sidebar's keys from 13.7 to 10.7-11.5 ms. Two changes from this integration account for it: the app allocates with jemalloc now (ADR 0120), and a running run script's dock tab no longer animates (below).

Three problems the first runs found, each fixed:

- The frame that opened the dock took 14.4 to 15.5 ms, and once 22.3 ms, which missed `app_frame_max`. perf, lined up with that frame's logged time, put about 9 ms of it in cosmic-text matching the terminal font: the first line it shapes in a font it hasn't matched opens every installed face to order the fallbacks (`docs/gpui.md` §Fonts). The dock now prewarms the Workspace's terminal font, with its bold and italic, on the background executor as soon as it knows the font (8c723ccf). The dock-open step's worst frame is 6.9 and 7.0 ms.
- The Run tab's working arc turned for as long as the printer ran, redrawing the window eight times a second. With the dock collapsed on the Workspace view that cost 1.5 % of a core against `app_cpu_hidden_terminals`'s 0.3 %; the Board hid it from the bench until the soak, which ends on the Workspace view. A running run script's tab now shows the idle ring, as a running Shell's does, and only Setup keeps the arc (8f762fc0).
- GPUI's profiler, which the bench turns on to read frame times, also kept every thread's task timings. That is the bench's own memory, not the app's; it is covered in `phase-10.md`.

With the dock closed the app received no terminal frames in 15 s and spent no CPU on them: it stops watching a terminal it doesn't show, so the daemon sends it nothing.

The switch p99 and the Board's CPU moved both ways between the two runs (14.7 and 16.1 ms; 19.6 and 28.7 %), as they did in phase 8.

## `just bench` (60 s under load, then the app)

- Machine: 12th Gen Intel(R) Core(TM) i9-12900K (24 threads), 63 GiB RAM, Advanced Micro Devices, Inc. [AMD/ATI] Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M], Linux 6.18.57, DP-1 3840×2160 @ 144 Hz.
- Scenario: 50 Sessions in 10 Workspaces of 2 Projects, 5 on screen; scripts mix-a, mix-b, mix-c; rate 1, seed 1; 10 terminals at 200 lines/s in all; warm-up 5 s, load 60 s, hidden 15 s, idle 10 s.
- Run: 8f762fc0e8aee7fbacd66dff9ea82f1feb963a43 (dirty), release build, rustc 1.99.0 (b940084d7 2026-09-28), started 2026-10-26T01:20:15Z.

| Measure | Budget | Measured | Result |
|---|---|---|---|
| daemon_ready | ≤ 200 ms | 11.7 ms | pass |
| update_latency_p99 | ≤ 20 ms | 2.2 ms | pass |
| terminal_latency_p99 | ≤ 20 ms | 0.6 ms | pass |
| daemon_cpu_load | ≤ 50 % | 5.5 % | pass |
| daemon_rss_load | ≤ 250 MB | 114.1 MB | pass |
| daemon_cpu_idle | ≤ 1 % | 0.0 % | pass |
| daemon_ready_loaded | ≤ 200 ms | 18.8 ms | pass |
| app_cold_start | ≤ 500 ms | 119.3 ms | pass |
| app_frame_p99 | ≤ 8.3 ms | 5.3 ms | pass |
| app_frame_max | ≤ 16.7 ms | 8.5 ms | pass |
| app_terminal_frames_hidden | ≤ 0 frames | 0.0 frames | pass |
| app_input_p99 | ≤ 16 ms | 11.5 ms | pass |
| app_transcript_first_paint | ≤ 150 ms | 26.1 ms | pass |
| app_fling_frame_p99 | ≤ 8.3 ms | 4.6 ms | pass |
| app_fling_frame_max | ≤ 16.7 ms | 6.3 ms | pass |
| app_diff_open_first_paint | ≤ 150 ms | 36.4 ms | pass |
| app_switch_p99 | ≤ 100 ms | 16.1 ms | pass |
| app_diff_scroll_frame_p99 | ≤ 8.3 ms | 5.5 ms | pass |
| app_diff_scroll_frame_max | ≤ 16.7 ms | 9.3 ms | pass |
| app_composer_input_p99 | ≤ 16 ms | 11.6 ms | pass |
| app_cpu_load | ≤ 60 % | 30.9 % | pass |
| app_rss_load | ≤ 400 MB | 331.1 MB | pass |
| app_daemon_cpu_idle | ≤ 1 % | 0.0 % | pass |
| app_cpu_hidden_terminals | ≤ 0.3 % | 0.0 % | pass |

| Info | Value |
|---|---|
| Latency p50 | 1.1 ms |
| Latency p95 | 1.9 ms |
| Latency max | 4.2 ms |
| Latency samples | 3460 |
| Latency samples before their stamp | 0 |
| Events in/s | 2517.7 |
| Deltas in/s | 2395.6 |
| Entries stored/s | 40.8 |
| Store commits/s | 13.1 |
| Store failures | 0 |
| Frames out/s | 359.1 |
| Bytes out/s | 323248.3 |
| Resyncs | 0 |
| Sessions running | 50 |
| Client updates/s | 339.1 |
| Client disconnects | 0 |
| Requests refused | 0 |
| Workspace switch p50 | 1.1 ms |
| Workspace switch p99 | 1.6 ms |
| Words/s per visible Session | 35.6 |
| Tool calls/min per visible Session | 10.2 |
| Daemon CPU p95 of 1 s | 7.0 % |
| Bench client CPU | 1.4 % |
| Terminal latency p50 | 0.4 ms |
| Terminal latency max | 1.4 ms |
| Terminal latency samples | 240 |
| Daemon CPU per terminal | 0.1 % |
| Daemon RSS per terminal | 2.9 MB |
| Visible terminal frames out/s | 20.0 |
| Visible terminal bytes out/s | 186579.5 |

| App | Value |
|---|---|
| Window | 1920 × 1080 at 1.5× |
| Cold starts | 119, 112, 111, 113, 111 ms |
| stream | 5383 frames, frame p50 3.2 / p99 5.3 / max 8.5 ms, dirty to present p99 10.9 ms, 0 dropped |
| dock-open | 3545 frames, frame p50 2.1 / p99 3.7 / max 7.0 ms, dirty to present p99 10.6 ms, 0 dropped |
| Terminals hidden | 0 terminal frames received in 15 s |
| Typing | 238 keys, p50 3.0 / p99 11.5 / max 11.8 ms |
| typing-composer | 237 keys, p50 4.7 / p99 11.6 / max 13.1 ms |
| typing-long-draft | 119 keys, p50 4.8 / p99 10.8 / max 10.8 ms |
| Open transcript | 20 opens, first paint p50 25.1 / p99 26.1 / max 26.1 ms, any paint p99 14.6 ms |
| Fling | 1439 frames, frame p50 3.0 / p99 4.6 / max 6.3 ms, 0 with a skeleton, 9 pages, at most 584 entries held |
| diff-open | 30 opens of up to 14002 rows, first paint p50 22.1 / p99 36.4 / max 36.4 ms |
| diff-open-warm | 30 opens of up to 14002 rows, first paint p50 15.2 / p99 26.4 / max 26.4 ms |
| diff-scroll | 4309 frames, frame p50 3.1 / p99 4.5 / max 8.6 ms, unified |
| diff-scroll-split | 2140 frames, frame p50 4.0 / p99 5.5 / max 9.3 ms, split |
| Switch | 60 switches, p50 9.1 / p99 16.1 / max 16.1 ms |
| board | 3740 frames, frame p50 1.7 / p99 3.4 / max 7.4 ms, dirty to present p99 8.3 ms, 0 dropped |
| App CPU, stream | 28.7 % |
| App CPU, dock-open | 30.9 % |
| App CPU, board | 28.7 % |
| App RSS peak | 331.1 MB |
| App CPU idle | 0.00 % |
| App CPU, terminals hidden | 0.00 % |

Frame time is the UI thread's draw and present, not the GPU's or the compositor's. Keys are synthetic, sent at `dispatch_keystroke`, so the OS's delivery isn't counted.

The fake Harness runs inside the daemon: its timers and text count as the daemon's CPU, and no Harness output is parsed.
