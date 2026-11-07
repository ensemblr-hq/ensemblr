# Bench: phase 12

From two `nix develop -c just bench` runs on 396289b3 (phase 12 integrated on phase 11), with the bench fix below in the tree. Both runs pass every budget.

Phase 12 adds one measure and one load. 50 control agents run beside the scenario's 50 Sessions, one per Session, each a fake Session on the `control` script that calls `ensemblr_get_workspace_status` through the control server once a second. `control_p99` is the daemon's own dispatch histogram over those calls: from the moment the server has a call to the moment it has the answer, blocking ops left out (ADR 0122). The Sessions are 100 now, half of them making control calls.

## The new measure

| Measure | Budget | Run 1 | Run 2 |
|---|---|---|---|
| control_p99 | ≤ 5 ms | 0.1 ms | 0.1 ms |

Each call resolves the user's settings to read two flags (`app.experimental.tuiHarnesses` and `architectureDiagram`). At 50 calls a second that cost stays inside the 0.1 ms. ADR 0141 removed both flags, and the read with them.

## Against phase 11

Phase 11's column is its two runs in `phase-11.md`.

| Measure | Budget | Phase 11, run 1 / 2 | Phase 12, run 1 / 2 |
|---|---|---|---|
| daemon_ready | ≤ 200 ms | 19.1 / 12.7 ms | 12.9 / 7.3 ms |
| update_latency_p99 | ≤ 20 ms | 2.6 / 2.8 ms | 3.3 / 2.7 ms |
| terminal_latency_p99 | ≤ 20 ms | 1.0 / 0.9 ms | 1.5 / 1.3 ms |
| daemon_cpu_load | ≤ 50 % | 7.8 / 7.7 % | 11.3 / 11.4 % |
| daemon_rss_load | ≤ 250 MB | 123.3 / 121.5 MB | 137.9 / 138.1 MB |
| daemon_cpu_idle | ≤ 1 % | 0.0 / 0.0 % | 0.0 / 0.0 % |
| daemon_ready_loaded | ≤ 200 ms | 18.9 / 25.1 ms | 12.8 / 19.0 ms |
| gate_p99 | ≤ 1 ms | 0.0 / 0.0 ms | 0.0 / 0.0 ms |
| control_p99 | ≤ 5 ms | | 0.1 / 0.1 ms |
| app_cold_start | ≤ 500 ms | 116.9 / 124.3 ms | 115.9 / 122.2 ms |
| app_frame_p99 | ≤ 8.3 ms | 5.4 / 4.6 ms | 4.9 / 5.0 ms |
| app_frame_max | ≤ 16.7 ms | 16.6 / 7.8 ms | 9.9 / 9.3 ms |
| app_terminal_frames_hidden | 0 frames | 0 / 0 | 0 / 0 |
| app_input_p99 | ≤ 16 ms | 10.6 / 11.0 ms | 12.5 / 10.5 ms |
| app_transcript_first_paint | ≤ 150 ms | 25.7 / 25.2 ms | 24.2 / 25.2 ms |
| app_fling_frame_p99 | ≤ 8.3 ms | 4.8 / 3.9 ms | 4.4 / 5.1 ms |
| app_fling_frame_max | ≤ 16.7 ms | 7.2 / 7.0 ms | 6.6 / 8.8 ms |
| app_diff_open_first_paint | ≤ 150 ms | 48.1 / 54.1 ms | 68.6 / 47.9 ms |
| app_settings_open_p99 | ≤ 100 ms | 12.6 / 14.8 ms | 20.1 / 13.5 ms |
| app_palette_input_p99 | ≤ 16 ms | 7.1 / 6.5 ms | 11.4 / 8.0 ms |
| app_switch_p99 | ≤ 100 ms | 15.4 / 15.3 ms | 18.2 / 15.5 ms |
| app_diff_scroll_frame_p99 | ≤ 8.3 ms | 6.4 / 6.0 ms | 7.1 / 6.3 ms |
| app_diff_scroll_frame_max | ≤ 16.7 ms | 9.1 / 9.0 ms | 10.3 / 10.0 ms |
| app_composer_input_p99 | ≤ 16 ms | 10.9 / 9.9 ms | 10.7 / 10.9 ms |
| app_cpu_load | ≤ 60 % | 29.8 / 31.3 % | 32.8 / 32.1 % |
| app_rss_load | ≤ 400 MB | 358.7 / 353.7 MB | 351.7 / 375.5 MB |
| app_daemon_cpu_idle | ≤ 1 % | 0.0 / 0.0 % | 0.0 / 0.0 % |
| app_cpu_hidden_terminals | ≤ 0.3 % | 0.0 / 0.0 % | 0.1 / 0.0 % |

The daemon's CPU under load rose by about 3.5 points of a core, to 11.4 %, and its RSS by about 15 MB. Both come from the 50 control agents: twice the Sessions, half of them making a call a second through the server, the dispatcher, the ledger and the handler. The scenario's own 50 Sessions cost what they did. The app's numbers sit within phase 11's spread. The first run's cold diff open, 68.6 ms, is the slowest yet; the second run's was 47.9 ms, and phase 15's runs on a busier machine reached 56.5 ms.

## What the bench needed

The first attempt didn't finish. The load drove every idle Session it saw with `continue`, the control agents too, so after the load window interrupted them they ran their 90-second script again, and the wind-down's wait for every Session to stop gave up after 30 s. The load now drives and waits for only the Sessions it started (`ensemblr-bench/src/load.rs`), which also leaves the long transcript's Session alone, as before.

One earlier attempt ended with the app panicking about 90 s in, around the dock's close: gpui reported a read of gpui-component's `Root` while `Root` was being updated, and the app then segfaulted in teardown. The next three runs, with `RUST_BACKTRACE=1`, didn't hit it, so there is no backtrace yet. The soak, which opens and closes the dock about 36 times, is the next place to catch it.
