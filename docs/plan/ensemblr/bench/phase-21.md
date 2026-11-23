# Phase 21 bench: child worktrees

`just bench` on TBD (Orchestrator fills the machine from `target/bench/report.md`), release build. The scenario is ADR 0108's plus one change: each of the 10 Workspaces has 2 Child worktrees, cut before its Sessions start. The 50 Sessions spread over each Workspace's root worktree and its children in turn (root, `child-1`, `child-2`, root, `child-1`), so every child holds at least one streaming Session. No budget changed.

## Result: TBD (Orchestrator fills from `target/bench/report.md`)

| Measure | Budget | Phase 19 | Phase 21 | Result |
| --- | --- | --- | --- | --- |
| daemon_ready | ≤ 200 ms | 28.4 ms | TBD | TBD |
| update_latency_p99 | ≤ 20 ms | 7.3 ms | TBD | TBD |
| daemon_cpu_load | ≤ 50 % | 28.1 % | TBD | TBD |
| daemon_rss_load | ≤ 250 MB | 152.1 MB | TBD | TBD |
| app_cold_start | ≤ 500 ms | 572.5 ms | TBD | TBD |
| app_frame_p99 | ≤ 8.3 ms | 12.0 ms | TBD | TBD |
| app_frame_max | ≤ 16.7 ms | 24.8 ms | TBD | TBD |
| app_input_p99 | ≤ 16 ms | 24.5 ms | TBD | TBD |
| app_cpu_load | ≤ 60 % | 36.2 % | TBD | TBD |
| app_rss_load | ≤ 600 MB | 347.3 MB | TBD | TBD |

The Orchestrator adds the report's other rows the same way.

## What the children add

- Setup cuts 20 child worktrees with `git worktree add` before the Sessions start. That is setup time, outside the measured load.
- A Session in a child runs in its own folder, so the daemon follows up to 3 worktrees per Workspace instead of 1. Watch the daemon's CPU and RSS for that.
- TBD (Orchestrator fills what the run showed).

## What would settle it

Run `just bench` on the machine of the previous phase's file with Ensemblr's own app quit, and once more with `children_per_workspace` set to 0 to price the children.
