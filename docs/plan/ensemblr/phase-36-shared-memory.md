# Phase 36: one memory for every Harness and Machine

- Linear: [PS-519](https://linear.app/soldunov-dev/issue/PS-519)
- Depends on: [phase 12](phase-12-control-layer.md), [phase 13](phase-13-concierge-bridge.md), [phase 19](phase-19-environments-and-the-fleet.md)
- ADRs: 0318, which amends 0112, 0121 and 0124, and limits 0198; 0271
- Crates: `ensemblr-base`, `ensemblr-core`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-control`, `ensemblr-policy`, `ensemblr-daemon`, `ensemblr-app`, the Harness drivers, `ensemblr-bridge`, `concierge-daemon`
- Protocol: version 105. `EVENT_FORMAT` and the store's `user_version`: unchanged.

## Goal

What one agent learns, every agent knows: Claude Code, Codex and Pi, on every Machine of the Fleet. Harnesses stop keeping a memory of their own in Ensemblr's Sessions, the memories saved so far are copied in, and Settings gets two Memory pages to read, edit, move and delete them.

## What each part does

- **The store and the tools.** The memories, what the import has seen and the switch, each a table in the daemon's store, and `saveMemory`, `recallMemory` and `deleteMemory` on every Harness. ADR 0318 says who may call which. A search by name or words also finds Unfiled memories, marked `unsorted`; a clone that gets an `origin` takes its memories along.
- **The preamble.** The index with a process's first turn and after a compaction, and a reminder to save in every turn of a caller who may.
- **The app's requests.** A list that stays current, one memory with its text, add, edit, move, delete and the switch.
- **Native memory off.** The switches of Claude Code and Codex, the gate's refusal of the old folder, and the same for Concierge.
- **The import.** `~/.claude/projects/*/memory/` into the store, at the daemon's start and when the switch turns on. Later runs only add.
- **The Fleet.** Two requests of its own: ids with a live or deleted mark and each side's switch, then the missing rows in batches of 1 MiB.
- **The pages.** You → Memory (the switch, all repositories, one Unsorted row) and Repository → Memory (its own), with one dialog per memory (Summary, Details, Applies to), in eleven languages. No Machine is named or picked, and the switch is the whole Fleet's.
- **Concierge.** Its Tasks read the memories kept for all repositories, up to 25 KB, at every Access level.

## Where it stands

Built: everything above, and the guide page (`docs/guide/ensemblr/memory.md`). Shared memory is on by default. The switch is a row in the store, not a setting. Three rounds of review ran and the last one approved.

Checked live on 2026-12-30, on one Mac and through one daemon: a fact saved by Claude Code, Codex or Pi was known to a new Session of each, also after a restart.

Open:

- Nothing was run between two real Machines. The Fleet's exchange is tested with daemons on one computer.
- Ensemblr and Concierge were not run together as real apps.
- The pages were checked in snapshots, not by hand in a running app.
- `just check` and both signoffs.
- `just bench`.

## Test strategy

- The store: a used name, ids from another place, an edit and its tombstone, the import's pinned id, another Machine's rows in any order and twice.
- The launch: who may save, for every kind of caller.
- The turn: the index once per process and after a compaction, the reminder only where a save would pass, and a launch with the switch off unchanged.
- The Fleet: three daemons that meet in any order hold the same rows.
- The pane: snapshots with long names, in every language.

## Known limits

- A model decides whether a fact is worth saving. On their cheapest models Codex and Pi saved only now and then; on `gpt-6.1-sol` and `gpt-6.3-astra` they saved after every correction tried.
- A repository's `origin` is read after git's `insteadOf` rules, so a rewrite to a local path keeps its memories on one Machine.
- A repository's page lays out every row, on screen or not.
- A shell command or a patch the gate doesn't see can still write a Harness's old folder.
- A change made while a process runs isn't told to it.
- SQLite may keep a deleted text's bytes in free pages until it reuses them.

## Out of scope

Embeddings, a history of replaced memories, a review queue, a CLI and importing Claude's sub-agent memory.

## Done when

A memory saved from Claude Code is in Codex's and Pi's next Session, on this Machine and on another of the Fleet; the tests above pass; and then `just check` and both signoffs pass.
