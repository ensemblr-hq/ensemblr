# Bench: phase 16

> Phase 19 removed the sync-move scenario, and the 50-agent run no longer starts a Sync server. Kept as history.

Two clean `nix develop -c just bench` runs on b3c7f22 passed all 28 budgets.
Each run used the real Sync server and a second daemon, which pulled ten
Workspaces and reached `Synced`. Both reports record the release profile,
the exact commit and `dirty: false`.

Phase 16 also adds a two-daemon loopback check for moving a Workspace with
1,000 changed files. Both runs completed in 0.22 seconds against the
10-second budget. The receiving daemon restored the branch, files and
session rather than timing only bundle creation.

## Results

| Measure | Budget | Run 1 / 2 |
|---|---|---|
| daemon_ready | <= 200 ms | 12.6 / 12.6 ms |
| update_latency_p99 | <= 20 ms | 2.7 / 2.7 ms |
| terminal_latency_p99 | <= 20 ms | 1.4 / 0.8 ms |
| daemon_cpu_load | <= 50% | 11.4 / 11.4% |
| daemon_rss_load | <= 250 MB | 145.1 / 145.4 MB |
| daemon_cpu_idle | <= 1% | 0.1 / 0.0% |
| daemon_ready_loaded | <= 200 ms | 13.1 / 18.8 ms |
| gate_p99 | <= 1 ms | 0.0008 / 0.0005 ms |
| control_p99 | <= 5 ms | 0.111 / 0.087 ms |
| app_cold_start | <= 500 ms | 129.0 / 130.0 ms |
| app_frame_p99 | <= 8.3 ms | 3.9 / 3.9 ms |
| app_frame_max | <= 16.7 ms | 7.3 / 8.2 ms |
| app_terminal_frames_hidden | 0 frames | 0 / 0 |
| app_input_p99 | <= 16 ms | 9.6 / 9.6 ms |
| app_transcript_first_paint | <= 150 ms | 14.0 / 25.7 ms |
| app_fling_frame_p99 | <= 8.3 ms | 3.7 / 4.6 ms |
| app_fling_frame_max | <= 16.7 ms | 4.3 / 6.8 ms |
| app_diff_open_first_paint | <= 150 ms | 47.2 / 46.9 ms |
| app_settings_open_p99 | <= 100 ms | 14.2 / 13.3 ms |
| app_palette_input_p99 | <= 16 ms | 6.3 / 6.5 ms |
| app_switch_p99 | <= 100 ms | 11.8 / 15.0 ms |
| app_diff_scroll_frame_p99 | <= 8.3 ms | 4.8 / 5.8 ms |
| app_diff_scroll_frame_max | <= 16.7 ms | 7.3 / 8.6 ms |
| app_composer_input_p99 | <= 16 ms | 9.0 / 9.5 ms |
| app_cpu_load | <= 60% | 33.8 / 34.5% |
| app_rss_load | <= 400 MB | 348.7 / 353.2 MB |
| app_daemon_cpu_idle | <= 1% | 0.1 / 0.1% |
| app_cpu_hidden_terminals | <= 0.3% | 0.0 / -0.1% |

The first banner implementation rebuilt its view and state observers during
each composer draw. Two quiet runs measured composer p99 at 39.7 and 44.3
ms, above the 16 ms budget. Keeping one cached `BannerView` per composer
brought the clean-run p99 to 9.0 and 9.5 ms with the sync strip visible.

## Soak

Two clean runs before the benchmark correction missed only RSS growth:
5.61% and 5.09% against the 5% limit. The daemon had stopped growing by
the second measured minute. The reports exposed a population change in the
benchmark instead: its warm-up held 50 Sessions, then the load window opened
50 control Sessions and retained their bounded timeline tails.

Soak runs now open those control Sessions before the five-minute warm-up and
send their second turn during the measured load. Every second message must
start a turn; a queued or blocked message fails the run. Regular, non-soak
benchmarks keep opening the control Sessions at load start. A daemon-only
verification with the production warm-up held the population at 100 Sessions
and measured 0.2% RSS growth.

The clean 30-minute result is recorded here after the corrected commit is
pushed.
