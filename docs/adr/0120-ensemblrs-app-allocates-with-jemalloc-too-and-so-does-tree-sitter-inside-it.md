# Ensemblr's app allocates with jemalloc too, and so does tree-sitter inside it

ADR 0108 gives Ensemblr's app 400 MB of RSS under the bench. Phase 8 took it from 141 MB to 323 MB, and about 135 MB of that, gained over the long transcript and the Workspace switches, never came back. With phases 9 and 10 the bench opens two 12,000-line diffs 60 times and scrolls through them, and the app's RSS reached 1,160 MB. Its live heap didn't: heaptrack, over the same run, counted 300 MB at the peak and 130 MB at the end. The rest was memory the app had already freed.

Two things kept it. GPUI runs its background work on a thread per core, 24 on the reference machine, and glibc's malloc gives each thread an arena of its own, the pattern ADR 0118 found in the daemon. And tree-sitter, which colours code in the timeline and the diff, is C: it allocates through C's `malloc` whatever Rust's global allocator is, and one parse of a 12,000-line file holds tens of MB while it runs. A burst of opens parsed one file per core at once, each on its own arena.

The same retention slowed the app. Opening the long transcript cold took 96 ms to its first full frame against phase 8's 25 ms, and a key in the composer took up to 41 ms to show.

## Decision

**`ensemblr-app`'s binary sets jemalloc as its global allocator,** in one arena, as the daemon's does (ADR 0118). On Linux jemalloc also runs its background thread, which hands freed pages back after its 10-second decay while the app sits idle; the daemon allocates all the time and doesn't need it. macOS has no background thread in jemalloc, so there the option is left out.

**tree-sitter allocates through jemalloc.** `main` hands tree-sitter jemalloc's `malloc`, `calloc`, `realloc` and `free` before anything parses, so no tree-sitter object is freed by an allocator other than the one that allocated it.

**One file is coloured at a time.** The code surface's highlighting waits for its turn on one semaphore. A document that goes before its turn comes drops the wait and parses nothing, so a burst of opens parses only what is still on screen.

**Caches are bounded in bytes.** The code surface's colours are kept up to 32 MiB, not 32 texts (one 12,000-line file's colours take about 7 MB), and its texts up to 32 MiB, not the plan's 128 MiB.

Measured with `ensemblr-bench` on the reference machine, the app's peak RSS over its run:

| App | Peak RSS | Transcript first paint | Composer key p99 |
| --- | --- | --- | --- |
| glibc | 1,160 MB | 96 ms | 18-41 ms |
| glibc, `MALLOC_ARENA_MAX=2` | 603 MB | 32 ms | 11 ms |
| jemalloc, one arena | 727 MB | 25 ms | 10 ms |
| and its background thread, one parse at a time | 517 MB | 27 ms | 10 ms |
| and tree-sitter in jemalloc | 359 MB | 26 ms | 11 ms |

In the last run jemalloc held 162 MB at the end and the app's RSS was 283 MB, 114 MB of it the binary, Mesa and the fonts mapped from disk: what is left is what the app uses.

## Considered options

- **glibc with fewer arenas.** `MALLOC_ARENA_MAX=2` halved the RSS, but tree-sitter's parses still left 400 MB above the live heap, and the variable has to be set by whatever starts the app: the desktop entry, the AppImage, the macOS bundle and the bench.
- **jemalloc alone.** It held 727 MB: the Rust allocations came back, tree-sitter's didn't.
- **Trimming glibc's heap now and then** (`malloc_trim`). It needs `unsafe` FFI on a timer, gives back only the top of each arena, and polls (ADR 0108).
- **A looser RSS budget.** ADR 0108 lets a budget loosen only through an ADR that says why, and the cause here was the allocator.

## Consequences

- The app's binary has two `unsafe` items, each with its reason: the exported `malloc_conf` and the one call to `tree_sitter::set_allocator`. `ensemblr-app` depends on `tree-sitter` and `tikv-jemalloc-sys` directly, at the versions gpui-component and tikv-jemallocator already use.
- The app builds the jemalloc `tikv-jemalloc-sys` vendors, as the daemon does; the AppImage build needs `make` for it (phase 17).
- Only the binary sets the allocator. The app's tests and Concierge's app keep the system's, and Concierge's tree-sitter still allocates through glibc.
- heaptrack no longer sees the app's allocations. jemalloc's own statistics need its `stats` feature, which the build leaves off; turn it on to look.
- `just bench-soak` now soaks the app too, so a cache that grows without a bound shows as RSS growth.
