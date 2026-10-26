# Bench: phase 11

From two `nix develop -c just bench` runs on 1d1237c3, phase 11 integrated on top of phases 9, 10 and 15, and one `ensemblr-bench checkpoint` run on the same commit. Both bench runs pass every budget. The first run's worst frame was 16.6 ms, 0.1 ms under `app_frame_max`, in the stream step; the second's was 7.8 ms.

Phase 11 adds two measures:

- `gate_p99` times `ensemblr_policy::gate` over 20,000 calls in the bench's own process, the mix of calls the 50 fake Sessions make, in each mode. It is the gate alone: the daemon adds a lock and an `Arc` clone around it, and the time from a request's dequeue to its answer isn't measured yet (`ensemblr-bench/src/gate.rs` says so).
- `checkpoint_p99` comes from `ensemblr-bench checkpoint`. It clones this checkout, dirties 20 tracked files, adds 5 untracked ones and takes 200 checkpoints with the daemon's git commands, in its order.

## The new measures

| Measure | Budget | Measured |
|---|---|---|
| gate_p99 | ≤ 1 ms | 0.0 / 0.0 ms (under 0.05 ms) |
| checkpoint_p99 | ≤ 50 ms | 20.1 ms (p50 15.8 ms, max 21.4 ms) |

## Against phases 10 and 15

Phase 10's column is the second run in `phase-09.md`, and phase 15's is the second run in `phase-15.md`.

| Measure | Budget | Phase 10 | Phase 15 | Phase 11, run 1 / 2 |
|---|---|---|---|---|
| daemon_ready | ≤ 200 ms | 11.7 ms | 13.1 ms | 19.1 / 12.7 ms |
| update_latency_p99 | ≤ 20 ms | 2.2 ms | 2.2 ms | 2.6 / 2.8 ms |
| terminal_latency_p99 | ≤ 20 ms | 0.6 ms | 0.8 ms | 1.0 / 0.9 ms |
| daemon_cpu_load | ≤ 50 % | 5.5 % | 5.2 % | 7.8 / 7.7 % |
| daemon_rss_load | ≤ 250 MB | 114.1 MB | 120.6 MB | 123.3 / 121.5 MB |
| daemon_cpu_idle | ≤ 1 % | 0.0 % | 0.0 % | 0.0 / 0.0 % |
| daemon_ready_loaded | ≤ 200 ms | 18.8 ms | 19.2 ms | 18.9 / 25.1 ms |
| app_cold_start | ≤ 500 ms | 119.3 ms | 122.2 ms | 116.9 / 124.3 ms |
| app_frame_p99 | ≤ 8.3 ms | 5.3 ms | 3.9 ms | 5.4 / 4.6 ms |
| app_frame_max | ≤ 16.7 ms | 8.5 ms | 6.4 ms | 16.6 / 7.8 ms |
| app_terminal_frames_hidden | 0 frames | 0 | 0 | 0 / 0 |
| app_input_p99 | ≤ 16 ms | 11.5 ms | 7.0 ms | 10.6 / 11.0 ms |
| app_transcript_first_paint | ≤ 150 ms | 26.1 ms | 14.1 ms | 25.7 / 25.2 ms |
| app_fling_frame_p99 | ≤ 8.3 ms | 4.6 ms | 3.3 ms | 4.8 / 3.9 ms |
| app_fling_frame_max | ≤ 16.7 ms | 6.3 ms | 3.6 ms | 7.2 / 7.0 ms |
| app_diff_open_first_paint | ≤ 150 ms | 36.4 ms | 40.7 ms | 48.1 / 54.1 ms |
| app_settings_open_p99 | ≤ 100 ms | | 14.9 ms | 12.6 / 14.8 ms |
| app_palette_input_p99 | ≤ 16 ms | | 3.8 ms | 7.1 / 6.5 ms |
| app_switch_p99 | ≤ 100 ms | 16.1 ms | 12.2 ms | 15.4 / 15.3 ms |
| app_diff_scroll_frame_p99 | ≤ 8.3 ms | 5.5 ms | 4.5 ms | 6.4 / 6.0 ms |
| app_diff_scroll_frame_max | ≤ 16.7 ms | 9.3 ms | 6.1 ms | 9.1 / 9.0 ms |
| app_composer_input_p99 | ≤ 16 ms | 11.6 ms | 7.0 ms | 10.9 / 9.9 ms |
| app_cpu_load | ≤ 60 % | 30.9 % | 32.1 % | 29.8 / 31.3 % |
| app_rss_load | ≤ 400 MB | 331.1 MB | 366.5 MB | 358.7 / 353.7 MB |
| app_daemon_cpu_idle | ≤ 1 % | 0.0 % | 0.0 % | 0.0 / 0.0 % |
| app_cpu_hidden_terminals | ≤ 0.3 % | 0.0 % | 0.0 % | 0.0 / 0.0 % |

The daemon's CPU under load rose by about 2.4 points of a core, to 7.8 %. Every tool call of the 50 Sessions now asks the gate, and every turn takes a checkpoint first, its git commands run from the daemon. That is well under the 50 % budget.

Phase 15's two runs had a quieter machine than these, so most of the app's latencies sit between phase 10's and phase 15's. The worst cold diff open, 48 and 54 ms, is in the range phase 15's earlier runs on a busier machine measured (54.6 and 56.5 ms) with the 10,000-file Workspace, and about a third of its budget.

## `just bench-soak`

One soak covers phases 9, 10, 15 and 11 together. It ran on 88d8e440: phase 11 on phase 15, with the two soak fixes (da8e0273, daemon startup reading a row or two per Session; 5c7973ad, the bench saying where a stalled diff open stood). After a 5-minute warm-up the daemon ran the 50 Sessions' load for 30 minutes, then the app played its cycle 48 times: stream, the dock, the composer, the long transcript, the big diffs, a round of switches, the Board and the Workspace again. The machine's one-minute load average stayed between 0.8 and 4.1 (median 1.7).

| Measure | Budget | Phase 10's second soak | This soak |
|---|---|---|---|
| soak_rss_growth (daemon) | ≤ 5 % | 0.3 % | 1.9 % |
| app_soak_rss_growth | ≤ 5 % | -1.3 % | -11.3 % |
| daemon_rss_load | ≤ 250 MB | 182.8 MB | 197.6 MB |
| app_rss_load | ≤ 400 MB | 347.3 MB | 386.4 MB |
| app_frame_p99 (worst step) | ≤ 8.3 ms | 6.7 ms | 6.2 ms |
| app_frame_max | ≤ 16.7 ms | | 10.1 ms |
| daemon_ready_loaded | ≤ 200 ms | 135.4 ms | 18.9 ms |
| app_cpu_hidden_terminals | ≤ 0.3 % | 1.5 % | 0.0 % |
| gate_p99 | ≤ 1 ms | | 0.0 ms |

Every budget passes. All 192 cold opens of the big diffs painted, the slowest in 81.3 ms, so the stall the third soak on 8f762fc0 hit didn't come back. `daemon_ready_loaded`, measured on the store the soak leaves, fell from 135 and 565 ms in phase 10's soaks to 18.9 ms. `app_cpu_hidden_terminals` is 0.0 %, as the run-script fix (8f762fc0) meant it to be.
