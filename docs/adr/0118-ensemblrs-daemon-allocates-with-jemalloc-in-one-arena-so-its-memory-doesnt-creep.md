# Ensemblr's daemon allocates with jemalloc in one arena, so its memory doesn't creep

Phase 5 (TSC-317) runs ADR 0108's soak: the 50-agent scenario for 30 minutes after a 5-minute warm-up, during which the daemon's RSS may grow at most 5%. On the system allocator, glibc's malloc, the daemon grew 9.7%, from 36.7 MB at the end of the warm-up to 39.8 MB, and it was still rising. heaptrack showed a flat live heap: 17.37 MB at its peak after 2 minutes and 17.32 MB after 10. The growth was memory the daemon had already freed and glibc kept. tokio starts one worker thread per core, 24 on the reference machine, glibc gives each thread an arena of its own, and the chunks freed in each arena fragment and stay resident.

## Decision

**`ensemblr-daemon`'s binary sets jemalloc as its global allocator,** through `tikv-jemallocator`. No library crate sets an allocator, so their tests and every other binary keep the system's.

**jemalloc runs with one arena, `narenas:1`.** The binary exports the `malloc_conf` symbol that jemalloc reads when it starts. jemalloc's default is four arenas per core, so every worker got its own again, and the daemon held 37.4 MB under the bench's load against glibc's 32.0 MB. With one arena it holds 33.5 MB. Each thread still has its own cache in front of the arena, so the workers rarely take the arena's lock, and CPU and latency didn't change.

Measured on the reference machine, where the soak is a 10-minute load after the 5-minute warm-up (`just bench-soak --load-secs 600`) and the bench is `just bench`, whose load lasts 60 seconds:

| Allocator | Growth in the soak | RSS after the warm-up | Peak RSS in the bench | Daemon CPU in the bench | Update p99 in the bench |
| --- | --- | --- | --- | --- | --- |
| glibc | 9.4% | 36.7 MB | 32.0 MB | 4.6% | 2.2 ms |
| glibc, `MALLOC_ARENA_MAX=2` | 4.9%, still rising | – | – | – | – |
| mimalloc 3.3 (`mimalloc` 0.1.52) | 6.3% | 82.2 MB | – | – | – |
| jemalloc 5.3, default arenas | 0.3% | 40.1 MB | 37.4 MB | 4.5% | 2.1 ms |
| jemalloc 5.3, one arena | 0.6% | 35.3 MB | 33.5 MB | 4.5% | 2.1 ms |

The full 30-minute soak in one arena, on the commit that made the change, grew 0.1%: 35.0 MB after the warm-up and 35.1 MB in the last minute.

## Considered options

- **glibc with `MALLOC_ARENA_MAX=2`.** It halved the growth over 10 minutes, but the curve was still climbing, so the 30-minute soak would have missed again. The variable also has to be set by whatever starts the daemon: the client's auto-start, the systemd unit and the launchd agent. Calling `mallopt` from `main` instead needs `unsafe` and does the same thing.
- **mimalloc,** the first one tried. `mimalloc` 0.1.52 builds mimalloc 3.3. It grew 6.3% in 10 minutes, 7 MB of it in one step as it took more memory, and it held more than twice glibc's RSS.
- **jemalloc with its default arenas.** It stayed flat, but held 5 MB more than glibc in the bench.
- **Fewer tokio workers.** A daemon at 5% of one core doesn't need 24 of them, and fewer threads would mean fewer glibc arenas. But glibc with two arenas still crept, so fewer workers alone wouldn't pass the soak. It would also cap how much of the machine the daemon can use once later phases add load.
- **A looser soak budget.** ADR 0108 lets a budget loosen only through a new ADR that says why. The cause here is the allocator, and it can be replaced.

## Consequences

- The daemon builds the jemalloc that `tikv-jemalloc-sys` vendors, with its `configure` script and `make`. The dev shell and Xcode have both. The AppImage build will need them too once Ensemblr ships in it (phase 17).
- Debug builds optimise `tikv-jemalloc-sys`, as they already do SQLite. Unoptimised, its `configure` fails in the Nix shell: its probes compile with `-Werror`, and the shell's `_FORTIFY_SOURCE` warns at `-O0`.
- jemalloc's symbols are prefixed `_rjem_`, so C code in the daemon, SQLite included, still calls the system's malloc. SQLite's page cache was part of the flat live heap above.
- The `malloc_conf` symbol is the binary's one `unsafe` attribute. A misspelled name would leave jemalloc on its defaults without an error, and only the bench's RSS would show it. `_RJEM_MALLOC_CONF=stats_print:true ensemblr-daemon --version` prints the options jemalloc read.
- heaptrack and Valgrind hook the system's malloc, so they no longer see the daemon's Rust allocations. jemalloc's own statistics, through the same variable, take their place.
