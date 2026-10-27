# Phase 5: Fake harness and the 50-agent benchmark

- Linear: [TSC-317](https://linear.app/theswisscheese/issue/TSC-317)
- Milestone: M2 Daemon core
- Depends on: [phase 4](phase-04-daemon-workspaces.md)
- ADRs: 0108, 0110, 0105
- Crates: new `ensemblr-fake-harness` under `crates/`, new `ensemblr-bench` under `apps/ensemblr/crates/`; `ensemblr-daemon`

## Goal

Speed is why the new Ensemblr exists, so it gets measured before there's much to measure. A fake Harness streams realistic sessions without spending tokens, and `just bench` runs ADR 0108's scenario against the real daemon, failing when a budget is missed. Every later phase has to pass it, and phase 7 adds the app's own numbers to it.

## Work

1. Read ADR 0108. Its scenario and budgets are the authority: if this file and the ADR disagree, the ADR wins.
2. Write `crates/ensemblr-fake-harness` (Apache-2.0). It implements `ensemblr_harness`'s `Backend` and `Session` traits (`backend.rs`), so everything from the driver's output onward is the real daemon code.
   - Sessions play scripts: JSON Lines files in `apps/ensemblr/bench/scripts/` covering text deltas, thinking, tool calls (start, streamed arguments, result), sub-agent cards, task lists, permission requests, a rate-limit failure and a crash.
   - A rate multiplier and a seeded RNG make runs reproducible.
   - Write the scripts by hand from the event shapes the real drivers emit, not from recorded user sessions, so no private transcript ends up in the repo.
   - Concierge's tests may use the crate too.
3. Let the daemon pick a Harness by id, and accept `fake` when `ENSEMBLR_NEXT_FAKE_HARNESS=1`, never in a release build's default config.
4. `ensemblr-bench`, a binary behind `just bench` (`[linux]` only for now):
   - **Setup:** in a temp root under `ENSEMBLR_NEXT_DIRS`, build release binaries, start the daemon, and create the scenario's Projects and Workspaces in temp git repos.
   - **Load:** start the scenario's fake sessions.
   - **Client:** a bench client subscribes the way the app does: full detail for the visible workspace, summaries for the rest.
   - **Measures:** daemon CPU and RSS (from `/proc/<pid>/stat` and `/proc/<pid>/status`, sampled at 10 Hz); latency from an event created by the fake to its arrival at the client, p50, p95 and p99; events per second; the store's write rate; idle CPU for a window after the streams stop.
   - **Report:** `target/bench/report.json` and `target/bench/report.md`, with the machine's CPU, RAM, GPU, kernel and display refresh rate.
   - **Verdict:** a nonzero exit on any budget miss, naming the budget, the measured value and the limit.
5. `just bench-soak` runs the same scenario for 30 minutes and fails if RSS grows beyond ADR 0108's soak limit. `just bench-profile` records a flamegraph of the daemon under load: add `cargo-flamegraph` or `perf` to `nix/devshell.nix`.
6. Add a deliberately slow mode to the fake (a 5 ms sleep per event in the daemon's hot path, behind a bench-only flag) and a test that runs a short scenario with it and expects `just bench` to fail. That proves the gate can fail.
7. Fix whatever the first run misses. The likely places are:
   - coalescing per-token deltas before they reach subscribers;
   - batching store writes per tick rather than per event;
   - a bounded channel per subscriber with back-pressure, where a slow client drops to a snapshot instead of growing a queue;
   - no per-event allocation of whole transcripts.

   Every fix is the daemon's real code; the bench itself never special-cases the fake.
8. Commit the baseline as `docs/plan/ensemblr/bench/phase-05.md`, from `report.md`. Later phases add `bench/phase-NN.md` and compare against the last one.
9. Document the recipes in `AGENTS.md`'s command table. CI never runs them, like `ui-snapshots`, because they need a quiet machine.

## Done when

- `nix develop -c just check` is green for both apps, and Concierge is unchanged.
- `nix develop -c just bench` passes every daemon-side budget in ADR 0108 on this machine. The report is committed as `docs/plan/ensemblr/bench/phase-05.md`.
- `just bench-soak` passes once, and its RSS curve is summarized in the same file.
- The slow-mode test proves the gate fails on a miss.
- The fake harness drives the same daemon code paths a real Harness does, checked by a test that runs one scripted session through the daemon and reads it back through the client.
- Tests and the bench used temp dirs only (ADR 0106).
- TSC-317 is In Review, with a comment giving the headline numbers (p99 latency, daemon CPU and RSS at full load, idle CPU) and any assumption logged in `docs/plan/ensemblr/ASSUMPTIONS.md`.
