# Bench: phase 15

From two `nix develop -c just bench` runs on 92c9015c, phase 15 integrated on top of phases 9 and 10. The second run passes every budget. The first missed `app_frame_max` by one frame (17.9 ms against 16.7 ms, in the stream step, whose p99 was 4.2 ms); the rerun's worst frame was 6.4 ms.

Phase 15 adds a fixture and two app steps. The bench's first repo commits 10,000 more files (`notes/n000/` to `notes/n099/`), so every Workspace of that Project holds them. The app opens Settings cold 30 times, round General, Models and Harnesses, leaving Settings between two opens so each one builds its pane again. Then it types 200 keys into the command palette at 12 a second over the visible Workspace, a file's name and back to empty.

## The new measures

| Measure | Budget | Run 1 / 2 |
|---|---|---|
| app_settings_open_p99 | ≤ 100 ms | 14.9 / 14.9 ms |
| app_palette_input_p99 | ≤ 16 ms | 3.1 / 3.8 ms |

Settings opens in 4.0 ms at p50. The palette answers a key in 2.6 ms at p50, with the 10,000 files in the Workspace it searches.

## Against phase 10

Phase 10's column is the second run in `phase-09.md`.

| Measure | Budget | Phase 10 | Phase 15, run 1 / 2 |
|---|---|---|---|
| daemon_ready | ≤ 200 ms | 11.7 ms | 13.5 / 13.1 ms |
| update_latency_p99 | ≤ 20 ms | 2.2 ms | 2.1 / 2.2 ms |
| terminal_latency_p99 | ≤ 20 ms | 0.6 ms | 0.6 / 0.8 ms |
| daemon_cpu_load | ≤ 50 % | 5.5 % | 5.3 / 5.2 % |
| daemon_rss_load | ≤ 250 MB | 114.1 MB | 120.8 / 120.6 MB |
| daemon_cpu_idle | ≤ 1 % | 0.0 % | 0.0 / 0.0 % |
| daemon_ready_loaded | ≤ 200 ms | 18.8 ms | 19.1 / 19.2 ms |
| app_cold_start | ≤ 500 ms | 119.3 ms | 125.2 / 122.2 ms |
| app_frame_p99 | ≤ 8.3 ms | 5.3 ms | 4.2 / 3.9 ms |
| app_frame_max | ≤ 16.7 ms | 8.5 ms | 17.9 / 6.4 ms |
| app_terminal_frames_hidden | 0 frames | 0 | 0 / 0 |
| app_input_p99 | ≤ 16 ms | 11.5 ms | 7.2 / 7.0 ms |
| app_transcript_first_paint | ≤ 150 ms | 26.1 ms | 13.8 / 14.1 ms |
| app_fling_frame_p99 | ≤ 8.3 ms | 4.6 ms | 3.3 / 3.3 ms |
| app_fling_frame_max | ≤ 16.7 ms | 6.3 ms | 4.0 / 3.6 ms |
| app_diff_open_first_paint | ≤ 150 ms | 36.4 ms | 41.0 / 40.7 ms |
| app_switch_p99 | ≤ 100 ms | 16.1 ms | 11.9 / 12.2 ms |
| app_diff_scroll_frame_p99 | ≤ 8.3 ms | 5.5 ms | 4.3 / 4.5 ms |
| app_diff_scroll_frame_max | ≤ 16.7 ms | 9.3 ms | 6.1 / 6.1 ms |
| app_composer_input_p99 | ≤ 16 ms | 11.6 ms | 6.8 / 7.0 ms |
| app_cpu_load | ≤ 60 % | 30.9 % | 32.9 / 32.1 % |
| app_rss_load | ≤ 400 MB | 331.1 MB | 365.3 / 366.5 MB |
| app_daemon_cpu_idle | ≤ 1 % | 0.0 % | 0.0 / 0.0 % |
| app_cpu_hidden_terminals | ≤ 0.3 % | 0.0 % | 0.0 / 0.0 % |

The machine was quieter for these two runs than for phase 10's, which is why most of the app's latencies came out lower. The 10,000 files show where they are read:

- The app's peak RSS rose 35 MB, to 366 MB. That leaves 34 MB under the budget.
- The daemon's RSS rose 6.6 MB.
- The worst cold diff open rose about 4.5 ms.

Three earlier runs on 1998d904, with other agents' jobs on the machine (load average about 2), measured the same three at up to 392 MB, 120 MB and 56.5 ms.

## The idle app

Those three runs on 1998d904 missed `app_daemon_cpu_idle`, at 2.3 and 2.4 %. Sampling the app's threads from `/proc` in the idle window put all of it on the UI thread: a text field that the palette or Settings left focused blinked its caret through the hidden and idle windows. The bench driver now blurs the window after `open_settings` and `palette_typing`, as it already did after the other typing steps (92c9015c). The idle app now measures 0.0 %.
