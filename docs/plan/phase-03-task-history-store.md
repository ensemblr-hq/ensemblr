# Phase 3: Task history store

- Linear: [THE-238](https://linear.app/theswisscheese/issue/THE-238)
- Milestone: M1 Daemon core
- Depends on: [phase 1](phase-01-domain-model-and-ci.md)
- ADRs: 0007, 0009, 0011
- Crate: `concierge-store`

## Goal

Every stream-json event of every Task lands in the daemon's own SQLite
database. The UIs page through history and search it without ever touching
Claude Code's JSONL.

## Work

- SQLite through `rusqlite` with the bundled build, so FTS5 is always
  available. WAL mode, one writer, schema migrations tracked in
  `user_version`.
- An append-only events table. Give each event an identity that survives
  replication now, so ADR 0009 needs no migration later: the Machine id, a
  per-Machine sequence number and a hybrid logical clock timestamp. Record the
  scheme in a new ADR, since sync depends on it.
- Projections rebuilt from the log: Tasks, Projects, Automations, Runs and
  Outputs. Replaying the log from empty gives the same projections.
- FTS5 over message text and tool output, with snippets for search results.
- A cursor-based paging API for scrollback, newest first.
- The database lives at `$XDG_DATA_HOME/concierge/concierge.db` on Linux. The
  caller passes the path, so macOS can choose its own in
  [phase 13](phase-13-macos-daemon.md).
- Claude Code's transcript is only for `--resume`. Nothing in this crate reads
  it.

## Done when

- A property test shows that replaying the log reproduces every projection
  exactly.
- A search over 100,000 events returns in under 100 ms on a laptop.
- The API the daemon uses exposes neither SQL nor Claude Code's formats.
