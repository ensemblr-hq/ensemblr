# Ensemblr bench

- Machine: 12th Gen Intel(R) Core(TM) i9-12900K (24 threads), 63 GiB RAM, Advanced Micro Devices, Inc. [AMD/ATI] Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M], Linux NixOS 27.05 (Axolotl) (x86_64, kernel 6.18.71), DP-1 3840×2160 @ 144 Hz.
- Scenario: 52 Sessions in 10 Workspaces of 2 Projects, 7 on screen, 2 Child worktrees in each Workspace; scripts mix-a, mix-b, mix-c, phase23-retrying, phase23-context-full; rate 1, seed 1; 10 terminals at 200 lines/s in all; warm-up 5 s, load 60 s, hidden 15 s, idle 10 s.
- Run: 591ecedaecc48c81f72a2dc1a07126221d4ccf0f (dirty), release build, rustc 1.99.0 (b940084d7 2026-09-28), started 2026-12-30T17:25:37Z.

| Measure | Budget | Measured | Result |
|---|---|---|---|
| daemon_ready | ≤ 200 ms | 13.3 ms | pass |
| update_latency_p99 | ≤ 20 ms | 4.5 ms | pass |
| terminal_latency_p99 | ≤ 20 ms | 1.6 ms | pass |
| daemon_cpu_load | ≤ 50 % | 19.4 % | pass |
| daemon_rss_load | ≤ 250 MB | 216.9 MB | pass |
| daemon_cpu_idle | ≤ 1 % | 0.1 % | pass |
| daemon_ready_loaded | ≤ 200 ms | 23.3 ms | pass |
| gate_p99 | ≤ 1 ms | 0.0 ms | pass |
| control_p99 | ≤ 5 ms | 0.1 ms | pass |
| app_cold_start | ≤ 500 ms | 176.8 ms | pass |
| app_frame_p99 | ≤ 8.3 ms | 9.3 ms | MISS |
| app_frame_max | ≤ 16.7 ms | 11.1 ms | pass |
| app_terminal_frames_hidden | ≤ 0 frames | 0.0 frames | pass |
| app_input_p99 | ≤ 16 ms | 10.9 ms | pass |
| app_transcript_first_paint | ≤ 150 ms | 29.0 ms | pass |
| app_fling_frame_p99 | ≤ 8.3 ms | 6.9 ms | pass |
| app_fling_frame_max | ≤ 16.7 ms | 12.9 ms | pass |
| app_diff_open_first_paint | ≤ 150 ms | 157.3 ms | MISS |
| app_settings_open_p99 | ≤ 100 ms | 15.2 ms | pass |
| app_palette_input_p99 | ≤ 16 ms | 10.4 ms | pass |
| app_switch_p99 | ≤ 100 ms | 15.8 ms | pass |
| app_diff_scroll_frame_p99 | ≤ 8.3 ms | 5.8 ms | pass |
| app_diff_scroll_frame_max | ≤ 16.7 ms | 13.9 ms | pass |
| app_composer_input_p99 | ≤ 16 ms | 9.9 ms | pass |
| app_cpu_load | ≤ 60 % | 53.3 % | pass |
| app_rss_load | ≤ 600 MB | 522.1 MB | pass |
| app_daemon_cpu_idle | ≤ 1 % | 0.1 % | pass |
| app_cpu_hidden_terminals | ≤ 0.3 % | 0.1 % | pass |

| Info | Value |
|---|---|
| Latency p50 | 1.1 ms |
| Latency p95 | 2.1 ms |
| Latency max | 8.8 ms |
| Latency samples | 3703 |
| Latency samples before their stamp | 0 |
| Events in/s | 3154.8 |
| Deltas in/s | 2600.8 |
| Entries stored/s | 149.0 |
| Store commits/s | 28.7 |
| Store failures | 0 |
| Frames out/s | 652.6 |
| Bytes out/s | 724469.3 |
| Resyncs | 0 |
| Sessions running | 102 |
| Client updates/s | 448.1 |
| Client disconnects | 0 |
| Requests refused | 0 |
| Workspace switch p50 | 1.2 ms |
| Workspace switch p99 | 2.1 ms |
| Words/s per visible Session | 32.0 |
| Tool calls/min per visible Session | 9.3 |
| Daemon CPU p95 of 1 s | 47.0 % |
| Bench client CPU | 2.4 % |
| Terminal latency p50 | 0.4 ms |
| Terminal latency max | 2.5 ms |
| Terminal latency samples | 240 |
| Daemon CPU per terminal | 0.1 % |
| Daemon RSS per terminal | 2.6 MB |
| Visible terminal frames out/s | 20.0 |
| Visible terminal bytes out/s | 186545.3 |

| App | Value |
|---|---|
| Window | 1920 × 1080 at 1.5× |
| Cold starts | 177, 163, 165, 170, 170 ms |
| stream | 7618 frames, frame p50 3.6 / p99 6.5 / max 9.3 ms, dirty to present p99 12.7 ms, 1 dropped |
| dock-open | 2270 frames, frame p50 4.9 / p99 9.1 / max 11.1 ms, dirty to present p99 22.5 ms, 755 dropped |
| Terminals hidden | 0 terminal frames received in 15 s |
| Typing | 235 keys, p50 5.4 / p99 10.9 / max 12.5 ms |
| typing-composer | 238 keys, p50 2.0 / p99 7.4 / max 9.1 ms |
| typing-long-draft | 119 keys, p50 2.2 / p99 9.9 / max 9.9 ms |
| Open transcript | 20 opens, first paint p50 19.3 / p99 29.0 / max 29.0 ms, any paint p99 16.8 ms |
| Fling | 1413 frames, frame p50 3.5 / p99 6.9 / max 12.9 ms, 0 with a skeleton, 9 pages, at most 594 entries held |
| diff-open | 30 opens of up to 14002 rows, first paint p50 25.8 / p99 157.3 / max 157.3 ms |
| diff-open-warm | 30 opens of up to 14002 rows, first paint p50 18.8 / p99 142.4 / max 142.4 ms |
| diff-scroll | 4300 frames, frame p50 2.7 / p99 5.3 / max 11.8 ms, unified |
| diff-scroll-split | 2147 frames, frame p50 3.1 / p99 5.8 / max 13.9 ms, split |
| Open Settings | 30 opens, open p50 6.0 / p99 15.2 / max 15.2 ms |
| Palette typing | 200 keys, p50 3.7 / p99 10.4 / max 10.4 ms |
| Switch | 60 switches, p50 11.0 / p99 15.8 / max 15.8 ms |
| board | 1138 frames, frame p50 5.9 / p99 9.3 / max 10.7 ms, dirty to present p99 47.5 ms, 0 dropped |
| App CPU, stream | 53.3 % |
| App CPU, dock-open | 41.1 % |
| App CPU, board | 23.6 % |
| App RSS peak | 522.1 MB |
| App CPU idle | 0.00 % |
| App CPU, terminals hidden | 0.07 % |

Frame time is the UI thread's draw and present, not the GPU's or the compositor's. Keys are synthetic, sent at `dispatch_keystroke`, so the OS's delivery isn't counted.

Profile the miss: `just bench-profile`.

The temporary root was kept: `/var/tmp/ensemblr-bench-R2au0K`.

The fake Harness runs inside the daemon: its timers and text count as the daemon's CPU, and no Harness output is parsed.
