# Ensemblr stays smooth with 50 agents, and every phase is measured

Speed is why Ensemblr is being rewritten. Once several agents run at once, Ensemblr 0.2 stutters while they stream, keeps the CPU and fans busy, grows its memory over a long session, and is slow to start and to switch workspaces. The user named all four. Speed added at the end doesn't happen, so this ADR sets the target and the measurement from the start.

## Decision

**The target is 50 agents.** The scenario is 50 sessions across 10 Workspaces, run by a fake Harness so no tokens are spent. Each session streams text at about 60 tokens a second, makes a tool call about every 5 seconds, and includes thinking blocks and sub-agent cards. One Workspace is on screen with 5 of its sessions streaming. From phase 9, 10 terminals also print about 200 lines a second between them.

**The budgets, on the reference machine.** The reference is a MacBook Pro with an M1 Pro ([ADR 0322](0322-the-m1-pro-macbook-is-the-reference-machine-and-every-run-names-its-commit.md)); until 2026-12-30 it was the user's Linux desktop. Each report records its CPU, GPU, display refresh rate and kernel.

| Measure | Budget |
| --- | --- |
| Frame time while streaming | p99 at most 8.3 ms, and no frame over 16.7 ms in a 60-second run |
| Composer input latency while streaming | p99 at most 16 ms |
| Switching Workspace | p99 at most 100 ms |
| Opening a 10,000-entry transcript | first paint within 150 ms |
| Cold start | window interactive within 500 ms with the daemon running; daemon ready within 200 ms |
| Idle, window visible, nothing streaming | at most 1% of one core, app and daemon together |
| CPU during the scenario | daemon at most 50%, app at most 60% of one core |
| Memory with 50 sessions loaded | daemon at most 250 MB, app at most 600 MB resident (raised by ADR 0151) |
| Memory over a 30-minute soak after warm-up | grows at most 5% |
| Daemon to app update latency | p99 at most 20 ms |

The Harness CLIs' own processes are excluded. They are reported separately, because Ensemblr doesn't control them.

**These rules hold everywhere, because the budgets aren't reachable without them.**

- Nothing renders that isn't visible. The timeline, sidebar, board, diff and file tree are virtualized, and a terminal is drawn only while it's on screen.
- The daemon coalesces deltas to at most one update per frame for each visible view. A session that isn't on screen gets status only: state, unread count and the last line.
- Every subscriber has its own bounded queue. A slow client drops to status for what it can't keep up with and never stalls the daemon.
- Nothing polls, with two exceptions: Linear, in [ADR 0238](0238-refresh-linear-while-it-is-visible.md), and the models of Claude Code, Codex and Muse Code every four hours, in [ADR 0327](0327-pis-models-follow-its-sign-ins-and-the-other-harnesses-are-listed-every-few-hours.md). File watching is bounded: never one watch per file, and never inside `node_modules` or `.git`. Timers are coalesced.
- Markdown parsing, syntax highlighting and diffing run off the UI thread, incrementally, cached by content hash.
- Transcripts are paged from disk, not held whole in memory.
- Measure before optimizing. A report that misses a budget includes a flamegraph of the miss.

**`just bench` runs the scenario and fails on any miss.** It prints a table of each measure against its budget and writes a summary to `docs/plan/ensemblr/bench/phase-NN.md` at the end of each phase. Phase 5 builds the fake Harness and the daemon and client measures. Phase 7 adds frame timing and input latency inside the app. Phases that add a surface add it to the scenario.

**A phase that misses a budget isn't done.** Budgets may be tightened. Loosening one needs a new ADR that says why.

## Considered options

- **Optimize after the features are in.** That is how Ensemblr 0.2 got slow. Structures that render everything or hold everything in memory are expensive to undo later.
- **A smaller target, such as 10 agents.** It's easier to meet, but it wouldn't force virtualization and back-pressure everywhere, which are what fix the four complaints.
- **Measure with real agents.** It costs tokens, isn't repeatable, and mixes the Harnesses' own cost into Ensemblr's.

## Consequences

- The fake Harness is a real Harness implementation, so the benchmark exercises the same daemon paths as Claude Code, Codex and Pi.
- Every phase from 5 on ends with a bench summary, and a regression shows up in the phase that caused it.
- The app and daemon need instrumentation built in, compiled out of release builds where it costs anything.
- Budgets are tied to one machine. On slower hardware, the bench reports the gap rather than failing CI, which doesn't run it (ADR 0019).
