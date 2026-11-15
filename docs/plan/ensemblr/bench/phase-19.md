# Phase 19 bench: Environments and the Fleet

`just bench --refresh-hz 120` on an Apple M1 Pro (16 GiB, built-in 3024×1964 display at 120 Hz), macOS 27.0.1, release build. The scenario is ADR 0108's: 50 Sessions in 10 Workspaces of 2 Projects, 10 terminals at 200 lines/s. Since phase 19 the app also stays connected to a second Environment for the whole run: a second release daemon in its own temp root with 3 Workspaces and no Sessions, saved in the app as an SSH Environment and reached through an `ssh` shim that runs the real `ensemblr daemon pipe` (d4ec023b). `--no-second-environment` leaves it out (45ee5cf9).

The display reported no refresh rate, most likely because it was asleep while the user was away, so `--refresh-hz 120` was passed. The user's own Ensemblr app ran beside the bench at 30 to 40 % CPU.

## Result: not within every budget on this machine

All nine daemon budgets pass. Six of the app's miss, and so do the same six on master (`d8dba2fe`) on this machine, run the same way:

| Measure | Budget | Master here | Phase 19 | Result |
| --- | --- | --- | --- | --- |
| daemon_ready | ≤ 200 ms | 27.7 ms | 28.4 ms | pass |
| update_latency_p99 | ≤ 20 ms | 6.9 ms | 7.3 ms | pass |
| daemon_cpu_load | ≤ 50 % | 22.5 % | 28.1 % | pass |
| daemon_rss_load | ≤ 250 MB | | 152.1 MB | pass |
| app_cold_start | ≤ 500 ms | 412.5 ms | 572.5 ms | miss, first run |
| app_frame_p99 | ≤ 8.3 ms | 13.5 ms | 12.0 ms | miss on both |
| app_frame_max | ≤ 16.7 ms | 20.9 ms | 24.8 ms | miss on both |
| app_input_p99 | ≤ 16 ms | 22.5 ms | 24.5 ms | miss on both |
| app_diff_scroll_frame_max | ≤ 16.7 ms | 20.4 ms | 19.9 ms | miss on both |
| app_composer_input_p99 | ≤ 16 ms | 19.5 ms | 19.8 ms | miss on both |
| app_cpu_hidden_terminals | ≤ 0.3 % | 20.1 % | 17.9 % | miss on both |
| app_cpu_load | ≤ 60 % | 39.4 % | 36.2 % | pass |
| app_rss_load | ≤ 600 MB | 356.2 MB | 347.3 MB | pass |

Phase 19's numbers are from the last full run with the second Environment connected, except cold start, which is from the first run. Phase 18's clean run, which passed all 28 budgets, was on a Mac mini with an M4 Pro.

- Cold start was 572.5 ms with the second Environment and 412.5 ms on master without it. The app dials the second Environment beside the first and doesn't wait for it, so the extra time is most likely the `ssh` shim and the second connection competing for the CPU at start. It wasn't measured on a quiet machine.
- `app_diff_open_first_paint` missed on the first run (472.9 ms) and on master here (390.3 ms), and passed on the last run.
- The hidden-terminals CPU comes from the Run tab's spinner, which redraws while the Dock is collapsed. It predates this phase, and master shows it too.

## What would settle it

Run `just bench` on the Mac mini that passed phase 18, with Ensemblr's own app quit and the display awake, and once with `--no-second-environment` to price the second Environment.
