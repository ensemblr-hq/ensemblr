# Ensemblr bench

- Machine: 12th Gen Intel(R) Core(TM) i9-12900K (24 threads), 63 GiB RAM, Advanced Micro Devices, Inc. [AMD/ATI] Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M], Linux NixOS 27.05 (Axolotl) (x86_64, kernel 6.18.71), DP-1 3840×2160 @ 144 Hz.
- Scenario: 52 Sessions in 10 Workspaces of 2 Projects, 7 on screen, 2 Child worktrees in each Workspace; scripts mix-a, mix-b, mix-c, phase23-retrying, phase23-context-full; rate 1, seed 1; 10 terminals at 200 lines/s in all; warm-up 5 s, load 60 s, hidden 15 s, idle 10 s.
- Run: ba9ce5a75887743f99de08203b4240518402dfcc, release build, rustc 1.99.0 (b940084d7 2026-09-28), started 2026-12-30T18:12:14Z.

| Measure | Budget | Measured | Result |
|---|---|---|---|
| daemon_ready | ≤ 200 ms | 10.4 ms | pass |
| update_latency_p99 | ≤ 20 ms | 4.3 ms | pass |
| terminal_latency_p99 | ≤ 20 ms | 2.5 ms | pass |
| daemon_cpu_load | ≤ 50 % | 19.4 % | pass |
| daemon_rss_load | ≤ 250 MB | 220.1 MB | pass |
| daemon_cpu_idle | ≤ 1 % | 0.1 % | pass |
| daemon_ready_loaded | ≤ 200 ms | 23.1 ms | pass |
| gate_p99 | ≤ 1 ms | 0.0 ms | pass |
| control_p99 | ≤ 5 ms | 0.1 ms | pass |
| app_cold_start | ≤ 500 ms | 163.5 ms | pass |
| app_frame_p99 | ≤ 8.3 ms | 11.1 ms | MISS |
| app_frame_max | ≤ 16.7 ms | 14.5 ms | pass |
| app_terminal_frames_hidden | ≤ 0 frames | 0.0 frames | pass |
| app_input_p99 | ≤ 16 ms | 46.3 ms | MISS |
| app_transcript_first_paint | ≤ 150 ms | 99.9 ms | pass |
| app_fling_frame_p99 | ≤ 8.3 ms | 13.2 ms | MISS |
| app_fling_frame_max | ≤ 16.7 ms | 20.2 ms | MISS |
| app_diff_open_first_paint | ≤ 150 ms | 97.3 ms | pass |
| app_settings_open_p99 | ≤ 100 ms | 22.9 ms | pass |
| app_palette_input_p99 | ≤ 16 ms | 14.1 ms | pass |
| app_switch_p99 | ≤ 100 ms | 24.5 ms | pass |
| app_diff_scroll_frame_p99 | ≤ 8.3 ms | 14.4 ms | MISS |
| app_diff_scroll_frame_max | ≤ 16.7 ms | 21.3 ms | MISS |
| app_composer_input_p99 | ≤ 16 ms | 46.3 ms | MISS |
| app_cpu_load | ≤ 60 % | 34.5 % | pass |
| app_rss_load | ≤ 600 MB | 480.0 MB | pass |
| app_daemon_cpu_idle | ≤ 1 % | 1.0 % | MISS |
| app_cpu_hidden_terminals | ≤ 0.3 % | -0.1 % | pass |

| Info | Value |
|---|---|
| Latency p50 | 1.1 ms |
| Latency p95 | 2.1 ms |
| Latency max | 8.7 ms |
| Latency samples | 3703 |
| Latency samples before their stamp | 0 |
| Events in/s | 3154.4 |
| Deltas in/s | 2600.5 |
| Entries stored/s | 149.8 |
| Store commits/s | 29.0 |
| Store failures | 0 |
| Frames out/s | 655.2 |
| Bytes out/s | 727974.6 |
| Resyncs | 0 |
| Sessions running | 102 |
| Client updates/s | 449.3 |
| Client disconnects | 0 |
| Requests refused | 0 |
| Workspace switch p50 | 1.3 ms |
| Workspace switch p99 | 5.7 ms |
| Words/s per visible Session | 32.0 |
| Tool calls/min per visible Session | 9.3 |
| Daemon CPU p95 of 1 s | 40.0 % |
| Bench client CPU | 2.4 % |
| Terminal latency p50 | 0.4 ms |
| Terminal latency max | 3.8 ms |
| Terminal latency samples | 240 |
| Daemon CPU per terminal | 0.1 % |
| Daemon RSS per terminal | 2.8 MB |
| Visible terminal frames out/s | 20.0 |
| Visible terminal bytes out/s | 186547.9 |

| App | Value |
|---|---|
| Window | 1920 × 1080 at 1.5× |
| Cold starts | 163, 152, 146, 153, 156 ms |
| stream | 3039 frames, frame p50 4.7 / p99 8.9 / max 10.6 ms, dirty to present p99 47.3 ms, 0 dropped |
| dock-open | 731 frames, frame p50 6.4 / p99 10.7 / max 13.9 ms, dirty to present p99 49.3 ms, 0 dropped |
| Terminals hidden | 0 terminal frames received in 15 s |
| Typing | 230 keys, p50 23.8 / p99 46.3 / max 46.9 ms |
| typing-composer | 228 keys, p50 24.6 / p99 46.3 / max 47.2 ms |
| typing-long-draft | 115 keys, p50 25.0 / p99 44.8 / max 44.8 ms |
| Open transcript | 20 opens, first paint p50 94.3 / p99 99.9 / max 99.9 ms, any paint p99 50.1 ms |
| Fling | 216 frames, frame p50 8.4 / p99 13.2 / max 20.2 ms, 0 with a skeleton, 8 pages, at most 529 entries held |
| diff-open | 30 opens of up to 14002 rows, first paint p50 88.0 / p99 97.3 / max 97.3 ms |
| diff-open-warm | 30 opens of up to 14002 rows, first paint p50 89.3 / p99 108.7 / max 108.7 ms |
| diff-scroll | 664 frames, frame p50 7.7 / p99 14.1 / max 17.0 ms, unified |
| diff-scroll-split | 333 frames, frame p50 8.3 / p99 14.4 / max 21.3 ms, split |
| Open Settings | 30 opens, open p50 4.9 / p99 22.9 / max 22.9 ms |
| Palette typing | 200 keys, p50 5.8 / p99 14.1 / max 14.1 ms |
| Switch | 60 switches, p50 9.2 / p99 24.5 / max 24.5 ms |
| board | 1370 frames, frame p50 6.7 / p99 11.1 / max 14.5 ms, dirty to present p99 48.6 ms, 2 dropped |
| App CPU, stream | 28.3 % |
| App CPU, dock-open | 20.7 % |
| App CPU, board | 34.5 % |
| App RSS peak | 480.0 MB |
| App CPU idle | 0.91 % |
| App CPU, terminals hidden | 0.81 % |

Frame time is the UI thread's draw and present, not the GPU's or the compositor's. Keys are synthetic, sent at `dispatch_keystroke`, so the OS's delivery isn't counted.

Profile the miss: `just bench-profile`.

The temporary root was kept: `/var/tmp/ensemblr-bench-xa6leG`.

The fake Harness runs inside the daemon: its timers and text count as the daemon's CPU, and no Harness output is parsed.
