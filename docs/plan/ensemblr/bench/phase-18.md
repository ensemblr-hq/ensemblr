# Phase 18: macOS evidence

Machine: Mac mini (Mac16,11), Apple M4 Pro with 14 cores and 64 GB RAM,
macOS 27.0.1. The host is `10.24.24.6`.

## Packaging baseline

On the Phase 17 identity and packaging tree, the arm64 release-channel build
completed in 1 minute 52 seconds. The daemon and CLI reported
`Release, Developer`. The bundle then passed ad-hoc hardened-runtime signing,
deep signature verification and a five-second hidden-app smoke with every
Ensemblr path redirected under a temporary directory.

The arm64 baseline artifacts were:

| Artifact | Size | Check |
| --- | ---: | --- |
| `Ensemblr.app` | 120 MB unpacked | bundle id, minimum system version, launch agent, architecture and linked libraries |
| `Ensemblr-0.1.0-arm64.dmg` | 43 MB | `hdiutil verify` |
| `Ensemblr-0.1.0-arm64.zip` | 38 MB | archive test and preserved app signature |

The Nix Rust toolchain now includes `x86_64-apple-darwin`. A final x64 build
after the lifecycle fixes produced thin x86_64 CLI, daemon and app binaries
with a macOS 15.0 minimum. The bundle has no Nix store dynamic-library links,
passes deep and strict ad-hoc signature verification, and starts under Rosetta
with all Places redirected to a temporary directory. Its first cold start took
9.332 seconds, inside the 10-second first-start allowance. The packaged CLI,
daemon, hidden app and clean shutdown all passed without changing the real
Release data or starting its launchd job.

| x64 artifact | Size | SHA-256 |
| --- | ---: | --- |
| `Ensemblr-0.1.0-x64.dmg` | 47 MB | `7b6c5b0ce98314b04b658e0a2a6710bf7b30bb0a2ecd713f2cd84b32f4d0971a` |
| `Ensemblr-0.1.0-x64.zip` | 41 MB | `75c4353a1c1e13d4fa45b35c88d683c4c75ba30471253dc596ca2eb77cc07db9` |

The DMG passes `hdiutil verify`, the ZIP passes its archive check, and both
contain the verified bundle. Intel-native execution and performance remain QA
checks because the available Mac is Apple silicon. Developer ID signing and
Apple notarization still need a live Infisical session for the release
credentials.

## Final integrated checks

The safe hardware and integration smokes pass on the final review-fixed tree:

- Keychain persistence survives reopening and manages a credential family;
- the IOPM assertion exists only while the daemon holds it, with `pmset`
  confirming the live assertion;
- all seven Open-in tests pass, including hostile-symlink cases;
- the three native-menu coverage tests pass, including ambiguous chords.

The remaining final checks are:

- `just mac-check` and the arm64 live bundle smoke;
- the Developer ID and notarization receipts for arm64 and x64;
- the macOS snapshot comparison, menu model test and manual menu pass;
- the traffic-light, full-screen and Stage Manager checks.

## Mac benchmark

A clean `just bench --keep` run passed all 28 budgets. Cold start was
451.5 ms. App frame p99/max were 4.0/7.5 ms, input p99 was 14.7 ms,
composer p99 was 10.8 ms, long-draft p99 was 9.3 ms and diff-scroll p99/max
were 5.4/9.9 ms. The app used 18.5% CPU and 270.5 MB RSS; combined idle CPU
was 0.4%. The retained root is `/var/tmp/ensemblr-bench-bW5nxl`.

The development `just bench-soak --keep` run passed every daemon, app,
memory and interaction budget except `app_diff_scroll_frame_p99`: one of 48
five-second windows reached 8.5 ms against 8.3 ms. App frame p99/max were
4.9/9.1 ms, composer p99 was 13.6 ms, daemon and app RSS growth were 0.8%
and -3.3%, and combined idle CPU was 0.5%. No frame exceeded 16.7 ms.

Focused telemetry reproduced the rare tail and separated Ensemblr's draw
work from platform presentation. In the two affected windows, draw p99 stayed
at 3.21–3.51 ms while macOS presentation reached 6.91–7.01 ms p99. The other
46 soak windows were at or below 5.87 ms p99, and later windows recovered to
5.53–5.64 ms. The app renderer therefore remains within its budget; the one
strict soak miss is a display-present outlier. The 8.3 ms budget is unchanged.

The retained soak root is `/var/tmp/ensemblr-bench-qJ10r7`. Future Mac soak
runs are part of user QA in
[TSC-335](https://linear.app/theswisscheese/issue/TSC-335).
