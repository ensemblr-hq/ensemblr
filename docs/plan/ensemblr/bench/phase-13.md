# Bench: phase 13

Phase 13 adds the `--concierge` workload to ADR 0108's real-window benchmark.
It runs a Bridge poller beside the normal load and starts 50 additional fake
agents. Each agent calls `message_concierge` once a minute. The report records
delivery latency, `tools/list` latency for a Concierge Task token, and idle
poll wakeups. ADR 0108 does not set separate budgets for these three measures,
so every existing daemon and app budget remains the gate.

## Verification state

Two runs of the shared benchmark passed all 28 budgets on the isolated Linux
snapshot at `/var/tmp/tsc312-phase13-14.4o30HY`. They did not include
`--concierge`, so they are baseline evidence rather than phase 13 signoff.
The committed tree still needs two runs of:

```sh
nix develop -c just bench --keep --concierge
```

| Measure | Budget | Baseline run 1 / 2 |
|---|---|---|
| daemon_cpu_load | ≤ 50% | 11.8 / 11.8% |
| daemon_rss_load | ≤ 250 MB | 150.4 / 152.9 MB |
| control_p99 | ≤ 5 ms | 0.1 / 0.1 ms |
| app_frame_p99 | ≤ 8.3 ms | 4.5 / 4.9 ms |
| app_frame_max | ≤ 16.7 ms | 10.0 / 7.0 ms |
| app_cpu_load | ≤ 60% | 35.6 / 37.2% |
| app_rss_load | ≤ 400 MB | 350.9 / 352.9 MB |

The final reports must also contain nonzero Concierge deliveries, delivery p50
and p99, `tools/list` p99, and zero idle poll wakeups. The baseline reports and
logs are in `.context/phase-13-14/`.

The first targeted Bridge snapshot run stopped at
`apps/concierge/crates/concierge-app/src/ui/snapshots/connectors/ensemblr.rs:398`
because the fixture had no connectors model. The failing command and output are
preserved in `.context/phase-13-14/bridge-snapshots.log`. The corrected fixture
waits until the first frame has built the lazy Connectors pane. Its rerun
rendered all 160 images twice and passed in 565.43 seconds; the green output is
in `.context/phase-13-14/bridge-snapshots-fixed.log`.
