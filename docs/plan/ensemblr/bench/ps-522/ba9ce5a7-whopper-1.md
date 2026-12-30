# Ensemblr bench

- Machine: 12th Gen Intel(R) Core(TM) i9-12900K (24 threads), 63 GiB RAM, Advanced Micro Devices, Inc. [AMD/ATI] Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M], Linux NixOS 27.05 (Axolotl) (x86_64, kernel 6.18.71), DP-1 3840×2160 @ 144 Hz.
- Scenario: 52 Sessions in 10 Workspaces of 2 Projects, 7 on screen, 2 Child worktrees in each Workspace; scripts mix-a, mix-b, mix-c, phase23-retrying, phase23-context-full; rate 1, seed 1; 10 terminals at 200 lines/s in all; warm-up 5 s, load 60 s, hidden 15 s, idle 10 s.
- Run: ba9ce5a75887743f99de08203b4240518402dfcc, release build, rustc 1.99.0 (b940084d7 2026-09-28), started 2026-12-30T18:04:38Z.

| Measure | Budget | Measured | Result |
|---|---|---|---|
| daemon_ready | ≤ 200 ms | 10.1 ms | pass |
| update_latency_p99 | ≤ 20 ms | 5.1 ms | pass |
| terminal_latency_p99 | ≤ 20 ms | 1.9 ms | pass |
| daemon_cpu_load | ≤ 50 % | 20.1 % | pass |
| daemon_rss_load | ≤ 250 MB | 215.0 MB | pass |
| daemon_cpu_idle | ≤ 1 % | 0.3 % | pass |
| daemon_ready_loaded | ≤ 200 ms | 30.3 ms | pass |
| gate_p99 | ≤ 1 ms | 0.0 ms | pass |
| control_p99 | ≤ 5 ms | 0.1 ms | pass |
| app_cold_start | ≤ 500 ms | 162.7 ms | pass |
| app_frame_p99 | ≤ 8.3 ms | 10.4 ms | MISS |
| app_frame_max | ≤ 16.7 ms | 13.4 ms | pass |
| app_terminal_frames_hidden | ≤ 0 frames | 0.0 frames | pass |
| app_input_p99 | ≤ 16 ms | 44.0 ms | MISS |
| app_transcript_first_paint | ≤ 150 ms | 96.8 ms | pass |
| app_fling_frame_p99 | ≤ 8.3 ms | 11.5 ms | MISS |
| app_fling_frame_max | ≤ 16.7 ms | 13.2 ms | pass |
| app_diff_open_first_paint | ≤ 150 ms | 96.5 ms | pass |
| app_settings_open_p99 | ≤ 100 ms | 52.8 ms | pass |
| app_palette_input_p99 | ≤ 16 ms | 49.4 ms | MISS |
| app_switch_p99 | ≤ 100 ms | 49.5 ms | pass |
| app_diff_scroll_frame_p99 | ≤ 8.3 ms | 14.7 ms | MISS |
| app_diff_scroll_frame_max | ≤ 16.7 ms | 18.6 ms | MISS |
| app_composer_input_p99 | ≤ 16 ms | 45.4 ms | MISS |
| app_cpu_load | ≤ 60 % | 26.0 % | pass |
| app_rss_load | ≤ 600 MB | 478.2 MB | pass |
| app_daemon_cpu_idle | ≤ 1 % | 1.1 % | MISS |
| app_cpu_hidden_terminals | ≤ 0.3 % | -0.1 % | pass |

| Info | Value |
|---|---|
| Latency p50 | 1.2 ms |
| Latency p95 | 2.2 ms |
| Latency max | 23.9 ms |
| Latency samples | 3703 |
| Latency samples before their stamp | 0 |
| Events in/s | 3147.6 |
| Deltas in/s | 2599.7 |
| Entries stored/s | 147.6 |
| Store commits/s | 28.8 |
| Store failures | 0 |
| Frames out/s | 653.5 |
| Bytes out/s | 727055.6 |
| Resyncs | 0 |
| Sessions running | 102 |
| Client updates/s | 448.5 |
| Client disconnects | 0 |
| Requests refused | 0 |
| Workspace switch p50 | 1.0 ms |
| Workspace switch p99 | 3.1 ms |
| Words/s per visible Session | 32.0 |
| Tool calls/min per visible Session | 9.3 |
| Daemon CPU p95 of 1 s | 44.0 % |
| Bench client CPU | 2.5 % |
| Terminal latency p50 | 0.4 ms |
| Terminal latency max | 2.0 ms |
| Terminal latency samples | 240 |
| Daemon CPU per terminal | 0.1 % |
| Daemon RSS per terminal | 2.5 MB |
| Visible terminal frames out/s | 20.0 |
| Visible terminal bytes out/s | 186553.9 |

| App | Value |
|---|---|
| Window | 1920 × 1080 at 1.5× |
| Cold starts | 159, 163, 161, 144, 160 ms |
| stream | 2628 frames, frame p50 5.1 / p99 8.3 / max 10.6 ms, dirty to present p99 47.4 ms, 0 dropped |
| dock-open | 731 frames, frame p50 6.3 / p99 10.4 / max 13.4 ms, dirty to present p99 48.5 ms, 0 dropped |
| Terminals hidden | 0 terminal frames received in 15 s |
| Typing | 231 keys, p50 25.0 / p99 44.0 / max 44.4 ms |
| typing-composer | 233 keys, p50 22.2 / p99 43.3 / max 45.1 ms |
| typing-long-draft | 117 keys, p50 21.3 / p99 45.4 / max 45.4 ms |
| Open transcript | 20 opens, first paint p50 69.6 / p99 96.8 / max 96.8 ms, any paint p99 51.7 ms |
| Fling | 242 frames, frame p50 6.2 / p99 11.5 / max 13.2 ms, 0 with a skeleton, 8 pages, at most 529 entries held |
| diff-open | 30 opens of up to 14002 rows, first paint p50 86.0 / p99 96.5 / max 96.5 ms |
| diff-open-warm | 30 opens of up to 14002 rows, first paint p50 87.0 / p99 109.6 / max 109.6 ms |
| diff-scroll | 757 frames, frame p50 5.7 / p99 11.8 / max 18.6 ms, unified |
| diff-scroll-split | 361 frames, frame p50 6.5 / p99 14.7 / max 18.3 ms, split |
| Open Settings | 30 opens, open p50 22.9 / p99 52.8 / max 52.8 ms |
| Palette typing | 200 keys, p50 27.0 / p99 49.4 / max 49.4 ms |
| Switch | 60 switches, p50 27.1 / p99 49.5 / max 49.5 ms |
| board | 738 frames, frame p50 6.7 / p99 10.2 / max 13.1 ms, dirty to present p99 49.6 ms, 0 dropped |
| App CPU, stream | 26.0 % |
| App CPU, dock-open | 20.2 % |
| App CPU, board | 20.2 % |
| App RSS peak | 478.2 MB |
| App CPU idle | 0.81 % |
| App CPU, terminals hidden | 0.74 % |

Frame time is the UI thread's draw and present, not the GPU's or the compositor's. Keys are synthetic, sent at `dispatch_keystroke`, so the OS's delivery isn't counted.

Profile the miss: `just bench-profile`.

The temporary root was kept: `/var/tmp/ensemblr-bench-WDieOt`.

The fake Harness runs inside the daemon: its timers and text count as the daemon's CPU, and no Harness output is parsed.
