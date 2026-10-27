# Bench: phase 6

From `nix develop -c just bench` on a quiet machine (load average under 5): twice back to back on ffa2f200, phase 6's integration, and once on c9964ca9, after its last fixes. Every run passes every budget; the tables below are the last run's. The fake Harness still runs inside the daemon, so its timers and text count as the daemon's CPU, and no real Harness output is parsed.

## Against phase 5

| Measure | Phase 5 | ffa2f200, run 1 / 2 | c9964ca9 |
|---|---|---|---|
| update_latency_p99 | 2.1 ms | 2.0 / 2.1 ms | 2.1 ms |
| daemon_cpu_load | 4.5 % | 4.3 / 4.4 % | 4.4 % |
| daemon_rss_load | 33.1 MB | 37.1 / 37.1 MB | 37.3 MB |
| daemon_ready | 31.4 ms | 37.2 / 37.0 ms | 25.0 ms |
| daemon_ready_loaded | 19.0 ms | 25.1 / 24.9 ms | 19.0 ms |
| Frames out/s | 348.9 | 339.4 / 339.1 | 339.4 |
| Bytes out/s | 188,214 | 133,064 / 133,095 | 133,306 |

Latency and CPU are unchanged, and the hub's quiet throttle sends 29 % fewer bytes. RSS is 4 MB higher in all three runs, so that part is real rather than noise. The likely cause is the Claude Code, Codex and Pi drivers the daemon now links: its RSS is already about 3 MB higher at start, before any Session runs. The start times moved both ways between the two commits and end level with phase 5's. All of it stays far inside the budgets.

## `just bench` (60 s under load)

- Machine: 12th Gen Intel(R) Core(TM) i9-12900K (24 threads), 63 GiB RAM, Advanced Micro Devices, Inc. [AMD/ATI] Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M], Linux 6.18.57, DP-1 3840×2160 @ 144 Hz.
- Scenario: 50 Sessions in 10 Workspaces of 2 Projects, 5 on screen; scripts mix-a, mix-b, mix-c; rate 1, seed 1; warm-up 5 s, load 60 s, idle 10 s.
- Run: c9964ca918253ad057d63dce219c897b6aa45b82, release build, rustc 1.99.0 (b940084d7 2026-09-28), started 2026-10-24T13:34:16Z.

| Measure | Budget | Measured | Result |
|---|---|---|---|
| daemon_ready | ≤ 200 ms | 25.0 ms | pass |
| update_latency_p99 | ≤ 20 ms | 2.1 ms | pass |
| daemon_cpu_load | ≤ 50 % | 4.4 % | pass |
| daemon_rss_load | ≤ 250 MB | 37.3 MB | pass |
| daemon_cpu_idle | ≤ 1 % | 0.0 % | pass |
| daemon_ready_loaded | ≤ 200 ms | 19.0 ms | pass |

| Info | Value |
|---|---|
| Latency p50 | 1.1 ms |
| Latency p95 | 1.9 ms |
| Latency max | 11.4 ms |
| Latency samples | 3460 |
| Latency samples before their stamp | 0 |
| Events in/s | 2517.6 |
| Deltas in/s | 2395.6 |
| Entries stored/s | 40.8 |
| Store commits/s | 15.2 |
| Store failures | 0 |
| Frames out/s | 339.4 |
| Bytes out/s | 133306.1 |
| Resyncs | 0 |
| Sessions running | 50 |
| Client updates/s | 339.4 |
| Client disconnects | 0 |
| Requests refused | 0 |
| Workspace switch p50 | 1.1 ms |
| Workspace switch p99 | 1.3 ms |
| Words/s per visible Session | 35.2 |
| Tool calls/min per visible Session | 10.2 |
| Daemon CPU p95 of 1 s | 6.0 % |
| Bench client CPU | 1.0 % |
