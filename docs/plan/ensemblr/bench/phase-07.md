# Bench: phase 7

From `nix develop -c just bench` on a quiet machine (load average under 2), twice: once on the integration with the two crash fixes not yet committed, then on 1e3ee0ca, the commit that holds them. Both pass every budget; the tables below are the second run's. Phase 7 adds the app: `ensemblr-app`, built with `--features bench`, opens a real 1920 × 1080 window on this desktop against the bench's daemon. It is started cold five times after one discarded launch, then plays the scenario: 3 s of warm-up, 60 s of streaming with five Sessions' Workspaces on screen, 20 s of typing into the sidebar's filter at 12 keys a second, 60 Workspace switches 500 ms apart, then 30 s on the Board.

## Against phase 6

| Measure | Phase 6 | Phase 7, run 1 / 2 |
|---|---|---|
| update_latency_p99 | 2.1 ms | 2.2 / 2.2 ms |
| daemon_cpu_load | 4.4 % | 4.4 / 4.4 % |
| daemon_rss_load | 37.3 MB | 37.0 / 37.1 MB |
| daemon_ready | 25.0 ms | 31.5 / 31.2 ms |
| daemon_ready_loaded | 19.0 ms | 31.2 / 30.9 ms |
| Frames out/s | 339.4 | 339.4 / 339.2 |
| Bytes out/s | 133,306 | 133,156 / 132,885 |
| app_cold_start (worst of 5) | | 129.5 / 136.3 ms |
| app_frame_p99 | | 4.5 / 3.8 ms |
| app_frame_max | | 6.4 / 5.1 ms |
| app_input_p99 | | 11.3 / 9.4 ms |
| app_switch_p99 | | 10.3 / 9.2 ms |
| app_cpu_load | | 28.8 / 24.7 % |
| app_rss_load | | 141.0 / 141.4 MB |
| app_daemon_cpu_idle | | 0.0 / 0.0 % |

The daemon's load figures are where phase 6 left them: phase 7 changed only how the daemon ranks a Board card it moves. Its start times are 6 ms and 12 ms slower in both runs, back near phase 5's 31.4 ms; phase 6 already saw them move both ways between two commits, and they stay under a sixth of the 200 ms budget. The cause wasn't looked into further. The app itself is far inside its budgets. Its worst frame in 90 s of streaming and Board was 5.1 ms against 16.7, no frame was dropped, and it idles at 0 % CPU with the window open.

## `just bench` (60 s under load, then the app)

- Machine: 12th Gen Intel(R) Core(TM) i9-12900K (24 threads), 63 GiB RAM, Advanced Micro Devices, Inc. [AMD/ATI] Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M], Linux 6.18.57, DP-1 3840×2160 @ 144 Hz.
- Scenario: 50 Sessions in 10 Workspaces of 2 Projects, 5 on screen; scripts mix-a, mix-b, mix-c; rate 1, seed 1; warm-up 5 s, load 60 s, idle 10 s.
- Run: 1e3ee0ca241d9e548c4462c8850bf0d543324c49, release build, rustc 1.99.0 (b940084d7 2026-09-28), started 2026-10-24T15:36:36Z.

| Measure | Budget | Measured | Result |
|---|---|---|---|
| daemon_ready | ≤ 200 ms | 31.2 ms | pass |
| update_latency_p99 | ≤ 20 ms | 2.2 ms | pass |
| daemon_cpu_load | ≤ 50 % | 4.4 % | pass |
| daemon_rss_load | ≤ 250 MB | 37.1 MB | pass |
| daemon_cpu_idle | ≤ 1 % | 0.0 % | pass |
| daemon_ready_loaded | ≤ 200 ms | 30.9 ms | pass |
| app_cold_start | ≤ 500 ms | 136.3 ms | pass |
| app_frame_p99 | ≤ 8.3 ms | 3.8 ms | pass |
| app_frame_max | ≤ 16.7 ms | 5.1 ms | pass |
| app_input_p99 | ≤ 16 ms | 9.4 ms | pass |
| app_switch_p99 | ≤ 100 ms | 9.2 ms | pass |
| app_cpu_load | ≤ 60 % | 24.7 % | pass |
| app_rss_load | ≤ 400 MB | 141.4 MB | pass |
| app_daemon_cpu_idle | ≤ 1 % | 0.0 % | pass |

| Info | Value |
|---|---|
| Latency p50 | 1.1 ms |
| Latency p95 | 1.9 ms |
| Latency max | 12.7 ms |
| Latency samples | 3460 |
| Latency samples before their stamp | 0 |
| Events in/s | 2517.6 |
| Deltas in/s | 2395.6 |
| Entries stored/s | 40.8 |
| Store commits/s | 14.7 |
| Store failures | 0 |
| Frames out/s | 339.2 |
| Bytes out/s | 132885.0 |
| Resyncs | 0 |
| Sessions running | 50 |
| Client updates/s | 339.2 |
| Client disconnects | 0 |
| Requests refused | 0 |
| Workspace switch p50 | 0.9 ms |
| Workspace switch p99 | 1.1 ms |
| Words/s per visible Session | 35.2 |
| Tool calls/min per visible Session | 10.2 |
| Daemon CPU p95 of 1 s | 5.0 % |
| Bench client CPU | 1.0 % |

| App | Value |
|---|---|
| Window | 1920 × 1080 at 1.5× |
| Cold starts | 125, 119, 136, 110, 127 ms |
| stream | 6047 frames, frame p50 2.1 / p99 3.8 / max 5.1 ms, dirty to present p99 9.0 ms, 0 dropped |
| Typing | 239 keys, p50 3.0 / p99 9.4 / max 10.2 ms |
| Switch | 60 switches, p50 1.9 / p99 9.2 / max 9.2 ms |
| board | 2948 frames, frame p50 1.8 / p99 3.1 / max 4.1 ms, dirty to present p99 9.0 ms, 0 dropped |
| App CPU, stream | 24.7 % |
| App CPU, board | 21.0 % |
| App RSS peak | 141.4 MB |
| App CPU idle | 0.00 % |

Frame time is the UI thread's draw and present, not the GPU's or the compositor's. Keys are synthetic, sent at `dispatch_keystroke`, so the OS's delivery isn't counted. A switch ends at the first frame drawn after the selection changes: phase 7 shows no Workspace detail yet, so that frame is the settled one.

The fake Harness runs inside the daemon: its timers and text count as the daemon's CPU, and no Harness output is parsed.

The first runs of the bench found two crashes the snapshots can't: the window crashed the first time the pointer rested on a sidebar row, and the bench's typing crashed the app because it sent keys while holding the window's root view. Both are fixed in 1e3ee0ca and noted in `docs/gpui.md`.
