# Bench: phase 14

Phase 14 extends the real-window run with 500 cached Tracker issues: 300 from
three accounts on a local fake Linear and 200 from ten local GitHub fixture
repositories. The fixture replaces the bench's `gh` stand-in, signs in all
three Linear accounts, adds eight Projects without Workspaces, and refreshes
the Backlog. Before the 50-agent load starts, it verifies both source counts
and the 500-issue total. The fixture uses no network services and adds no
Sessions, so ADR 0108's load shape stays at 50 Sessions in ten Workspaces.

The existing 30-second Board step is the gate. It renders all 500 cached cards
through the Board's virtual lists while the fake Harness load continues. Its
frames are judged by the existing `app_frame_p99` and `app_frame_max` budgets;
the app's CPU and RSS budgets cover the cached model as well. Refresh happens
before timing and is awaited through the daemon, so no tracker request runs on
the UI thread.

## Verification run

Two runs on the isolated Linux snapshot at
`/var/tmp/tsc312-phase13-14.4o30HY` passed all 28 ADR 0108 budgets. Both used
`nix develop -c just bench --keep`. The source copy had no Git metadata, so the
reports identify the run as `unknown`; the committed tree still needs its final
benchmark before phase signoff.

| Measure | Budget | Run 1 / 2 |
|---|---|---|
| app_frame_p99 | ≤ 8.3 ms | 4.5 / 4.9 ms |
| app_frame_max | ≤ 16.7 ms | 10.0 / 7.0 ms |
| app_cpu_load | ≤ 60% | 35.6 / 37.2% |
| app_rss_load | ≤ 400 MB | 350.9 / 352.9 MB |

The Board playback itself measured 4.1 / 4.9 ms frame p99, 7.2 / 7.0 ms frame
max, and 24.8 / 36.9% app CPU. Each run verified 300 Linear issues and 200
GitHub issues before timing. A focused test fixes the fixture at three Linear
accounts × 100 issues and ten repositories × 20 issues.

The phase 14 snapshot filter rendered 240 images twice and passed. It covered
`settings-integrations`, the Linear list and editor, the account confirmation,
the linked-issue header, the Backlog and stale states, the issue picker, the
Infisical and secret-storage panes, and the Linear onboarding step at every
required size, in light and dark, with Linux and macOS chrome. The benchmark
reports, logs, snapshot log, and image hashes are in
`.context/phase-13-14/`.
