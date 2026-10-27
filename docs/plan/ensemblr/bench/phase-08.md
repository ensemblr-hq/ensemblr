# Bench: phase 8

From `nix develop -c just bench` on a quiet machine (load average under 1), run twice on acc1e00c, the integrated phase. Both runs pass every budget; the tables below are the second run's. Phase 8 puts the chat in the centre. The visible Workspace streams in an open chat tab while the scenario runs, the composer takes keys with an empty draft and with a 4,000-character one, and a Session past 10,000 entries is opened cold 20 times and flung through. The Workspace switches and the Board then run as in phase 7.

## Against phase 7

| Measure | Phase 7 | Phase 8, run 1 / 2 |
|---|---|---|
| update_latency_p99 | 2.2 ms | 2.3 / 2.3 ms |
| daemon_cpu_load | 4.4 % | 4.2 / 4.4 % |
| daemon_rss_load | 37.1 MB | 37.1 / 37.3 MB |
| daemon_ready | 31.2 ms | 31.2 / 25.2 ms |
| daemon_ready_loaded | 30.9 ms | 31.1 / 25.1 ms |
| Frames out/s | 339.2 | 339.2 / 339.4 |
| app_cold_start (worst of 5) | 136.3 ms | 135.3 / 123.6 ms |
| app_frame_p99 | 3.8 ms | 6.9 / 7.1 ms |
| app_frame_max | 5.1 ms | 8.6 / 9.0 ms |
| app_input_p99 (sidebar filter) | 9.4 ms | 13.7 / 13.7 ms |
| app_composer_input_p99 | | 11.7 / 12.5 ms |
| app_transcript_first_paint | | 26.4 / 25.3 ms |
| app_fling_frame_p99 | | 6.0 / 6.1 ms |
| app_fling_frame_max | | 8.6 / 7.2 ms |
| app_switch_p99 | 9.2 ms | 17.3 / 18.1 ms |
| App CPU, stream | 24.7 % | 31.7 / 32.0 % |
| App CPU, board | 21.0 % | 24.3 / 22.5 % |
| app_rss_load | 141.4 MB | 306.4 / 322.9 MB |
| app_daemon_cpu_idle | 0.0 % | 0.0 / 0.0 % |

The daemon is where phase 7 left it. The app does more in every frame of the stream, and that accounts for the numbers that moved. In phase 7 the centre held the static landing card; now it holds a timeline that streams Markdown and highlighted code, so a frame costs more (p99 6.9 and 7.1 ms against the 8.3 ms budget). A key in the sidebar's filter lands in a frame that also draws the stream (13.7 ms against 16), and a switch now opens the other Workspace's chat and reads its timeline page (18.1 ms against 100). On the Board, with the chat suspended behind it, CPU is back to phase 7's.

RSS grows with the transcript steps and doesn't come back down: about 160 MB through the typing steps, then roughly +50 MB over the 20 cold opens, +60 MB over the fling and +25 MB over the switches. That leaves 77 MB under the 400 MB budget. Nobody has yet told a leak from the allocator keeping pages; a soak would.

The bench found two integration bugs that inflated the earlier runs, both fixed in fde07ede with tests. Every chat tab left behind leaked its composer and its timeline through the field's token renderer, still subscribed and parsing, so the Board ran at 41.9 % CPU and RSS peaked at 388 MB. And the shown chat kept streaming behind the Board, marking its Session read while nobody looked.

Across today's six full runs the stream's frame p99 ranged from 4.9 to 7.2 ms, a wider spread than phase 7 saw; the desktop was in use between runs.

## `just bench` (60 s under load, then the app)

- Machine: 12th Gen Intel(R) Core(TM) i9-12900K (24 threads), 63 GiB RAM, Advanced Micro Devices, Inc. [AMD/ATI] Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M], Linux 6.18.57, DP-1 3840×2160 @ 144 Hz.
- Scenario: 50 Sessions in 10 Workspaces of 2 Projects, 5 on screen; scripts mix-a, mix-b, mix-c; rate 1, seed 1; warm-up 5 s, load 60 s, idle 10 s.
- Run: acc1e00c3eadd0953675611400830d482ca69af9, release build, rustc 1.99.0 (b940084d7 2026-09-28), started 2026-10-25T11:22:58Z.

| Measure | Budget | Measured | Result |
|---|---|---|---|
| daemon_ready | ≤ 200 ms | 25.2 ms | pass |
| update_latency_p99 | ≤ 20 ms | 2.3 ms | pass |
| daemon_cpu_load | ≤ 50 % | 4.4 % | pass |
| daemon_rss_load | ≤ 250 MB | 37.3 MB | pass |
| daemon_cpu_idle | ≤ 1 % | 0.0 % | pass |
| daemon_ready_loaded | ≤ 200 ms | 25.1 ms | pass |
| app_cold_start | ≤ 500 ms | 123.6 ms | pass |
| app_frame_p99 | ≤ 8.3 ms | 7.1 ms | pass |
| app_frame_max | ≤ 16.7 ms | 9.0 ms | pass |
| app_input_p99 | ≤ 16 ms | 13.7 ms | pass |
| app_transcript_first_paint | ≤ 150 ms | 25.3 ms | pass |
| app_fling_frame_p99 | ≤ 8.3 ms | 6.1 ms | pass |
| app_fling_frame_max | ≤ 16.7 ms | 7.2 ms | pass |
| app_switch_p99 | ≤ 100 ms | 18.1 ms | pass |
| app_composer_input_p99 | ≤ 16 ms | 12.5 ms | pass |
| app_cpu_load | ≤ 60 % | 32.0 % | pass |
| app_rss_load | ≤ 400 MB | 322.9 MB | pass |
| app_daemon_cpu_idle | ≤ 1 % | 0.0 % | pass |

| Info | Value |
|---|---|
| Latency p50 | 1.1 ms |
| Latency p95 | 1.9 ms |
| Latency max | 9.3 ms |
| Latency samples | 3460 |
| Latency samples before their stamp | 0 |
| Events in/s | 2517.7 |
| Deltas in/s | 2395.7 |
| Entries stored/s | 40.8 |
| Store commits/s | 13.6 |
| Store failures | 0 |
| Frames out/s | 339.4 |
| Bytes out/s | 135045.6 |
| Resyncs | 0 |
| Sessions running | 50 |
| Client updates/s | 339.4 |
| Client disconnects | 0 |
| Requests refused | 0 |
| Workspace switch p50 | 1.3 ms |
| Workspace switch p99 | 1.6 ms |
| Words/s per visible Session | 35.2 |
| Tool calls/min per visible Session | 10.2 |
| Daemon CPU p95 of 1 s | 5.0 % |
| Bench client CPU | 1.1 % |

| App | Value |
|---|---|
| Window | 1920 × 1080 at 1.5× |
| Cold starts | 124, 120, 119, 114, 117 ms |
| stream | 3784 frames, frame p50 4.5 / p99 7.1 / max 9.0 ms, dirty to present p99 13.9 ms, 0 dropped |
| Typing | 237 keys, p50 4.9 / p99 13.7 / max 14.4 ms |
| typing-composer | 237 keys, p50 5.4 / p99 12.5 / max 12.9 ms |
| typing-long-draft | 119 keys, p50 4.5 / p99 11.5 / max 11.5 ms |
| Open transcript | 20 opens, first paint p50 21.9 / p99 25.3 / max 25.3 ms, any paint p99 16.7 ms |
| Fling | 1397 frames, frame p50 3.8 / p99 6.1 / max 7.2 ms, 0 with a skeleton, 9 pages, at most 584 entries held |
| Switch | 60 switches, p50 8.8 / p99 18.1 / max 18.1 ms |
| board | 2265 frames, frame p50 2.7 / p99 3.9 / max 4.8 ms, dirty to present p99 10.2 ms, 0 dropped |
| App CPU, stream | 32.0 % |
| App CPU, board | 22.5 % |
| App RSS peak | 322.9 MB |
| App CPU idle | 0.00 % |

Frame time is the UI thread's draw and present, not the GPU's or the compositor's. Keys are synthetic, sent at `dispatch_keystroke`, so the OS's delivery isn't counted.

The fake Harness runs inside the daemon: its timers and text count as the daemon's CPU, and no Harness output is parsed.
