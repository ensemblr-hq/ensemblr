# Bench: phase 10

From the same two `nix develop -c just bench` runs on 8f762fc0 as phase 9 (`phase-09.md` has the second run's full report), and `nix develop -c just bench-soak`. Both runs pass every budget.

Phase 10 adds review. When the app is measured, the bench seeds a diff fixture in the visible Workspace: `big.rs` and `big.ts`, 12,000 lines each with 4,800 changed in 400 hunks (14,002 rows unified), and 1,000 changed small files. The app opens the two big diffs 30 times cold, each file's last line rewritten first so that neither of its caches has it, and 30 times warm. Then it scrolls `big.rs` for 30 s unified and 15 s split at 3,000 px a second, jumping a page every second.

## The new measures

| Measure | Budget | Run 1 / 2 |
|---|---|---|
| app_diff_open_first_paint (worst cold open) | ≤ 150 ms | 34.2 / 36.4 ms |
| Worst warm open (reported, not judged) | | 26.7 / 26.4 ms |
| Unified scroll, frame p99 / max | | 3.6 / 7.3 ms, 4.5 / 8.6 ms |
| Split scroll, frame p99 / max | | 5.4 / 8.9 ms, 5.5 / 9.3 ms |
| app_diff_scroll_frame_p99 (the worse of the two) | ≤ 8.3 ms | 5.4 / 5.5 ms |
| app_diff_scroll_frame_max | ≤ 16.7 ms | 8.9 / 9.3 ms |

Split scrolling sits closest to its budget. Earlier runs on this branch put its p99 between 5.4 and 8.2 ms; the 8.2 came from a run that started while the machine was still busy with `just check`.

The plan's `changes_update_latency` and `read_file_diff_daemon` aren't measured: both need daemon-side timestamps that the protocol doesn't carry.

## Memory

With phase 10's diffs on top of phase 8's transcript, the app's RSS reached 1,160 MB under the bench. heaptrack counted 300 MB of live heap at the peak, so most of it was memory the app had already freed and glibc kept: GPUI runs its background work on a thread per core and glibc gave each one an arena, and tree-sitter, which colours the code, allocates in C, tens of MB for one parse of a 12,000-line file. ADR 0120 records the fix. The app allocates with jemalloc in one arena with its background thread, tree-sitter allocates through jemalloc too, the code surface colours one file at a time, and its two caches are bounded in bytes, 32 MiB of texts and 32 MiB of colours.

| Measure | Phase 8 | Phase 9 and 10, run 1 / 2 |
|---|---|---|
| app_rss_load | 322.9 MB | 333.6 / 331.1 MB |
| app_transcript_first_paint | 25.3 ms | 24.7 / 26.1 ms |
| app_composer_input_p99 | 12.5 ms | 10.2 / 11.6 ms |
| app_frame_p99 | 7.1 ms | 4.7 / 5.3 ms |

The app now holds 9 to 11 MB more than phase 8 did while it also opens the two big diffs 60 times and scrolls through them.

## `just bench-soak`

The soak runs the daemon's load for 30 minutes after a 5-minute warm-up. Then the app plays a cycle of about 45 s 48 times: stream, the dock, the composer, the long transcript, the big diffs, a round of switches over every Workspace, the Board, and the Workspace again. `app_soak_rss_growth` compares the app's median RSS over its last minute with the minute before its fifth, against ADR 0108's 5 %.

| Measure | Budget | First soak (8c723ccf) | Second soak (a61786a2) |
|---|---|---|---|
| soak_rss_growth (daemon) | ≤ 5 % | 0.7 % | 0.3 % |
| app_soak_rss_growth | ≤ 5 % | 32.7 % | -1.3 % |
| daemon_rss_load | ≤ 250 MB | 183.0 MB | 182.8 MB |
| app_rss_load | ≤ 400 MB | 460.3 MB | 347.3 MB |
| app_frame_p99 (worst step) | ≤ 8.3 ms | 9.3 ms | 6.7 ms |
| daemon_ready_loaded | ≤ 200 ms | 564.9 ms | 135.4 ms |
| app_cpu_hidden_terminals | ≤ 0.3 % | 1.5 % | 1.5 % |

The first soak's app grew 32.7 %: its RSS between cycles rose steadily from 213 to 340 MB. The cause was the bench's own instrumentation. To read frame times the bench turns on GPUI's tracing, which also keeps every thread's task timings, up to 16 MiB a thread. The app's bench driver now empties them before each step (a61786a2), and over the second soak the app's RSS between cycles stayed at 210 to 233 MB from its first minute to its last.

Both soaks spent 1.5 % of a core with the terminals hidden, because the soak ends on the Workspace view, where the Run tab's working arc redrew the window eight times a second; `phase-09.md` has the fix (8f762fc0). The regular bench now ends on the Workspace view too and measures 0.0 %. The first soak's one slow stream step (p99 9.3 ms over 834 frames) didn't come back in the second.

A third soak, on 8f762fc0, stopped after 17 minutes of the app's cycles: one cold open of `big.ts` never showed its rows within the driver's 10 s. The second soak made 192 cold opens on the same diff code, and every regular run makes 60 opens, without a miss. It is logged as a follow-up rather than explained.

`daemon_ready_loaded` is measured after the app's cycles too, on a store of about 330 MB. It took 135 and 565 ms there, against 19 ms after the regular run and 37 ms after a 15-minute daemon-only load. What grows with the store at startup isn't isolated yet; that is a follow-up as well.
