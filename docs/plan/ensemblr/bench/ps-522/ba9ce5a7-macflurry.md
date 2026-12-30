# Ensemblr bench

- Machine: Apple M1 Pro (8 threads), 16 GiB RAM, Apple M1 Pro, macOS 27.0.1 (arm64, kernel 27.0.0), Color LCD 1512×982 @ 120 Hz.
- Scenario: 52 Sessions in 10 Workspaces of 2 Projects, 7 on screen, 2 Child worktrees in each Workspace; scripts mix-a, mix-b, mix-c, phase23-retrying, phase23-context-full; rate 1, seed 1; 10 terminals at 200 lines/s in all; warm-up 5 s, load 60 s, hidden 15 s, idle 10 s.
- Run: e95c613d02cb8110fbde1db51be1d364ec68491a (dirty), release build, rustc 1.99.0 (b940084d7 2026-09-28), started 2026-12-30T18:11:14Z.

| Measure | Budget | Measured | Result |
|---|---|---|---|
| daemon_ready | ≤ 200 ms | 29.1 ms | pass |
| update_latency_p99 | ≤ 20 ms | 12.7 ms | pass |
| terminal_latency_p99 | ≤ 20 ms | 6.3 ms | pass |
| daemon_cpu_load | ≤ 50 % | 27.4 % | pass |
| daemon_rss_load | ≤ 250 MB | 195.6 MB | pass |
| daemon_cpu_idle | ≤ 1 % | 0.6 % | pass |
| daemon_ready_loaded | ≤ 200 ms | 68.7 ms | pass |
| gate_p99 | ≤ 1 ms | 0.0 ms | pass |
| control_p99 | ≤ 5 ms | 0.2 ms | pass |
| app_cold_start | ≤ 500 ms | 512.5 ms | MISS |
| app_frame_p99 | ≤ 8.3 ms | 11.0 ms | MISS |
| app_frame_max | ≤ 16.7 ms | 17.5 ms | MISS |
| app_terminal_frames_hidden | ≤ 0 frames | 0.0 frames | pass |
| app_input_p99 | ≤ 16 ms | 16.7 ms | MISS |
| app_transcript_first_paint | ≤ 150 ms | 30.4 ms | pass |
| app_fling_frame_p99 | ≤ 8.3 ms | 6.8 ms | pass |
| app_fling_frame_max | ≤ 16.7 ms | 8.5 ms | pass |
| app_diff_open_first_paint | ≤ 150 ms | 36.3 ms | pass |
| app_settings_open_p99 | ≤ 100 ms | 23.1 ms | pass |
| app_palette_input_p99 | ≤ 16 ms | 23.8 ms | MISS |
| app_switch_p99 | ≤ 100 ms | 17.4 ms | pass |
| app_diff_scroll_frame_p99 | ≤ 8.3 ms | 7.3 ms | pass |
| app_diff_scroll_frame_max | ≤ 16.7 ms | 18.6 ms | MISS |
| app_composer_input_p99 | ≤ 16 ms | 17.7 ms | MISS |
| app_cpu_load | ≤ 60 % | 37.9 % | pass |
| app_rss_load | ≤ 600 MB | 366.3 MB | pass |
| app_daemon_cpu_idle | ≤ 1 % | 0.6 % | pass |
| app_cpu_hidden_terminals | ≤ 0.3 % | 0.2 % | pass |

| Info | Value |
|---|---|
| Latency p50 | 1.3 ms |
| Latency p95 | 3.4 ms |
| Latency max | 35.3 ms |
| Latency samples | 3665 |
| Latency samples before their stamp | 0 |
| Events in/s | 3095.5 |
| Deltas in/s | 2579.4 |
| Entries stored/s | 140.2 |
| Store commits/s | 25.9 |
| Store failures | 0 |
| Frames out/s | 599.4 |
| Bytes out/s | 675229.8 |
| Resyncs | 0 |
| Sessions running | 102 |
| Client updates/s | 421.6 |
| Client disconnects | 0 |
| Requests refused | 0 |
| Workspace switch p50 | 2.1 ms |
| Workspace switch p99 | 11.0 ms |
| Words/s per visible Session | 30.8 |
| Tool calls/min per visible Session | 8.8 |
| Daemon CPU p95 of 1 s | 43.7 % |
| Bench client CPU | 2.4 % |
| Terminal latency p50 | 0.3 ms |
| Terminal latency max | 9.3 ms |
| Terminal latency samples | 240 |
| Daemon CPU per terminal | – |
| Daemon RSS per terminal | 2.8 MB |
| Visible terminal frames out/s | 20.0 |
| Visible terminal bytes out/s | 186433.2 |

| App | Value |
|---|---|
| Window | 1512 × 949 at 2× |
| Cold starts | 512, 418, 427, 438, 435 ms |
| stream | 3234 frames, frame p50 5.1 / p99 11.0 / max 17.5 ms, dirty to present p99 17.0 ms, 0 dropped |
| dock-open | 2067 frames, frame p50 4.8 / p99 8.4 / max 11.0 ms, dirty to present p99 15.3 ms, 618 dropped |
| Terminals hidden | 0 terminal frames received in 15 s |
| Typing | 221 keys, p50 9.5 / p99 16.7 / max 16.9 ms |
| typing-composer | 222 keys, p50 7.7 / p99 15.2 / max 18.5 ms |
| typing-long-draft | 110 keys, p50 7.2 / p99 17.7 / max 17.7 ms |
| Open transcript | 20 opens, first paint p50 13.9 / p99 30.4 / max 30.4 ms, any paint p99 8.5 ms |
| Fling | 1196 frames, frame p50 3.5 / p99 6.8 / max 8.5 ms, 0 with a skeleton, 8 pages, at most 529 entries held |
| diff-open | 30 opens of up to 14002 rows, first paint p50 30.4 / p99 36.3 / max 36.3 ms |
| diff-open-warm | 30 opens of up to 14002 rows, first paint p50 14.0 / p99 23.6 / max 23.6 ms |
| diff-scroll | 3577 frames, frame p50 2.7 / p99 7.3 / max 18.3 ms, unified |
| diff-scroll-split | 1785 frames, frame p50 3.2 / p99 6.9 / max 18.6 ms, split |
| Open Settings | 30 opens, open p50 9.6 / p99 23.1 / max 23.1 ms |
| Palette typing | 200 keys, p50 6.9 / p99 23.8 / max 23.8 ms |
| Switch | 60 switches, p50 13.1 / p99 17.4 / max 17.4 ms |
| board | 1739 frames, frame p50 4.6 / p99 10.4 / max 15.7 ms, dirty to present p99 16.3 ms, 1 dropped |
| App CPU, stream | 34.6 % |
| App CPU, dock-open | 37.9 % |
| App CPU, board | 33.0 % |
| App RSS peak | 366.3 MB |
| App CPU idle | 0.05 % |
| App CPU, terminals hidden | 0.25 % |

Frame time is the UI thread's draw and present, not the GPU's or the compositor's. Keys are synthetic, sent at `dispatch_keystroke`, so the OS's delivery isn't counted.

Profile the miss: `just bench-profile`.

The temporary root was kept: `/var/tmp/ensemblr-bench-i1iWhc`.

The fake Harness runs inside the daemon: its timers and text count as the daemon's CPU, and no Harness output is parsed.
