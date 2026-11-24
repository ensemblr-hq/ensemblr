# Phase 21 bench: child worktrees

The daemon half of the bench ran on 2026-11-24 on BigMac (Apple M4 Pro), as a release build: `ensemblr-bench --daemon target/release/ensemblr-daemon --scripts apps/ensemblr/bench/scripts`, without `--app`.

The scenario is ADR 0108's with one change: each of the 10 Workspaces has 2 child worktrees, cut before its Sessions start. The 50 Sessions take each Workspace's root worktree and its children in turn (root, `child-1`, `child-2`, root, `child-1`), so every child holds at least one streaming Session. No budget changed.

The full `just bench` didn't measure the app. BigMac's display had been off since 20:58 the evening before, so the bench window drew no frame and the app's run ended with "no frame was drawn". The app's budgets are still to be measured, with the display on.

## Result: every daemon budget passes

| Measure | Budget | Phase 19 | Phase 21 | Result |
| --- | --- | --- | --- | --- |
| daemon_ready | ≤ 200 ms | 28.4 ms | 28.2 ms | pass |
| daemon_ready_loaded | ≤ 200 ms | | 38.2 ms | pass |
| update_latency_p99 | ≤ 20 ms | 7.3 ms | 3.1 ms | pass |
| terminal_latency_p99 | ≤ 20 ms | | 1.9 ms | pass |
| daemon_cpu_load | ≤ 50 % | 28.1 % | 16.2 % | pass |
| daemon_rss_load | ≤ 250 MB | 152.1 MB | 148.7 MB | pass |
| daemon_cpu_idle | ≤ 1 % | | 0.0 % | pass |
| gate_p99 | ≤ 1 ms | | 0.0 ms | pass |
| control_p99 | ≤ 5 ms | | 0.1 ms | pass |
| app_cold_start, app_frame_p99, app_frame_max, app_input_p99, app_cpu_load, app_rss_load | as before | | not measured | open |

Other figures from the run: update latency p50 1.2 ms and max 12.0 ms over 3678 samples, Workspace switch p99 5.4 ms, 3128 events in a second, no store failures, no resyncs, no refused requests.

## What the children add

- Setup cuts 20 child worktrees with `git worktree add` before the Sessions start. That is setup time, outside the measured load.
- Each Session in a child runs in its own folder, and the daemon refreshes a child's numbers when a turn there ends. CPU and RSS under load came out at or below phase 19's, but phase 19 ran on an M1 Pro and this on an M4 Pro, so the columns don't compare. They only show the budgets still hold.
- The report's "Sessions running" reads 100 for 50 Sessions. Each Session starts once (`load.rs`), so the daemon's count likely includes the Sessions it resumes after the loaded restart. Phase 19's file doesn't record this figure, so it hasn't been compared.

## What would settle it

Run `just bench` with the display on and Ensemblr's own app quit. Run it once more with `children_per_workspace` set to 0 to price the children, and compare "Sessions running" with master's.
