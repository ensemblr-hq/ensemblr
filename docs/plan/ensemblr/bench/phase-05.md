# Bench: phase 5

The first baseline, from `nix develop -c just bench` and `nix develop -c just bench-soak` on commit 70fb0c57. Later phases add `bench/phase-NN.md` and compare against the last one. The fake Harness runs inside the daemon, so its timers and text count as the daemon's CPU, and no real Harness output is parsed.

## `just bench` (60 s under load)

- Machine: 12th Gen Intel(R) Core(TM) i9-12900K (24 threads), 63 GiB RAM, Advanced Micro Devices, Inc. [AMD/ATI] Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M], Linux 6.18.57, DP-1 3840×2160 @ 144 Hz.
- Scenario: 50 Sessions in 10 Workspaces of 2 Projects, 5 on screen; scripts mix-a, mix-b, mix-c; rate 1, seed 1; warm-up 5 s, load 60 s, idle 10 s.
- Run: 70fb0c57f15305c74629582cb140328e62adc9a2, release build, rustc 1.99.0 (b940084d7 2026-09-28), started 2026-10-24T09:51:49Z.

| Measure | Budget | Measured | Result |
|---|---|---|---|
| daemon_ready | ≤ 200 ms | 31.4 ms | pass |
| update_latency_p99 | ≤ 20 ms | 2.1 ms | pass |
| daemon_cpu_load | ≤ 50 % | 4.5 % | pass |
| daemon_rss_load | ≤ 250 MB | 33.1 MB | pass |
| daemon_cpu_idle | ≤ 1 % | 0.0 % | pass |
| daemon_ready_loaded | ≤ 200 ms | 19.0 ms | pass |

| Info | Value |
|---|---|
| Latency p50 | 1.1 ms |
| Latency p95 | 1.8 ms |
| Latency max | 3.5 ms |
| Latency samples | 3460 |
| Latency samples before their stamp | 0 |
| Events in/s | 2517.2 |
| Deltas in/s | 2395.3 |
| Entries stored/s | 40.8 |
| Store commits/s | 15.0 |
| Store failures | 0 |
| Frames out/s | 348.9 |
| Bytes out/s | 188214.1 |
| Resyncs | 0 |
| Sessions running | 50 |
| Client updates/s | 348.9 |
| Client disconnects | 0 |
| Requests refused | 0 |
| Workspace switch p50 | 0.8 ms |
| Workspace switch p99 | 1.2 ms |
| Words/s per visible Session | 35.2 |
| Tool calls/min per visible Session | 10.2 |
| Daemon CPU p95 of 1 s | 6.0 % |
| Bench client CPU | 1.2 % |

The fake Harness runs inside the daemon: its timers and text count as the daemon's CPU, and no Harness output is parsed.

## `just bench-soak` (30 minutes under load)

Same scenario, 300 s warm-up, 1,800 s of load. Growth is the median RSS of the last minute against minutes 5–6.

| Measure | Budget | Measured | Result |
| daemon_ready | ≤ 200 ms | 31.6 ms | pass |
| update_latency_p99 | ≤ 20 ms | 2.1 ms | pass |
| daemon_cpu_load | ≤ 50 % | 4.5 % | pass |
| daemon_rss_load | ≤ 250 MB | 35.3 MB | pass |
| daemon_cpu_idle | ≤ 1 % | 0.0 % | pass |
| soak_rss_growth | ≤ 5 % | 0.1 % | pass |
| daemon_ready_loaded | ≤ 200 ms | 19.1 ms | pass |

RSS once a minute: 11.4 MB at start, 32.3 MB after the first minute of load, then 34.8 to 35.2 MB from minute 4 to minute 35, flat.

## What it took

- The daemon exits promptly when asked even while its store is held up by a slow disk (be29b0a4).
- glibc's allocator kept freed memory and the soak grew 9.7%. The daemon now uses jemalloc in one arena (ADR 0118): 0.1% growth, with CPU and latency unchanged. mimalloc grew 6.3% and used twice the memory.
