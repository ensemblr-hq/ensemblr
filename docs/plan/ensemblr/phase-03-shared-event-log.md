# Phase 3: A shared event log for both apps

- Linear: [TSC-315](https://linear.app/theswisscheese/issue/TSC-315)
- Milestone: M1 Shared core
- Depends on: [phase 2](phase-02-shared-crates.md)
- ADRs: 0102, 0104, 0113; Concierge 0007, 0011, 0073, 0074, 0079
- Crates: new `ensemblr-event`, `ensemblr-log`; `concierge-event`, `concierge-store`, `concierge-sync`, `concierge-server` (adapted, same behaviour)

## Goal

The mechanics of Concierge's replicated log become shared crates: event identity, the HLC, the envelope, the JSON form and SQLite storage. Each app keeps its own payloads. Ensemblr's daemon can then write its synced state as events from its first commit (ADR 0113). Concierge's events, its database and its wire format don't change, and a server built from this branch still serves Machines running the released Concierge.

## Work

1. Read Concierge ADRs 0007, 0011, 0073, 0074 and 0079, then `concierge-event` (`event.rs`, `hlc.rs`, `codec.rs`, `codec/`, `blob.rs`) and `concierge-store` (`schema.rs`, `replication.rs`, `store.rs`, `projection.rs`).
2. Capture fixtures before changing anything. Write a test helper that builds one of every `Event` variant Concierge has, encodes it the way the log stores it, and saves the bytes under `apps/concierge/crates/concierge-event/tests/fixtures/`. Add a few events recorded from a real `concierge` dev database made in a temp directory. Every later step must decode these to the same values and encode them back to the same bytes.
3. Create `crates/ensemblr-event` (Apache-2.0) and move in the app-neutral parts:
   - `EventId` (Machine and sequence);
   - `Hlc`, its packing and `SystemClock`;
   - blob hashing and blob references;
   - a generic envelope `Recorded<P>` carrying id, HLC, subject and payload;
   - the codec framework that keeps a payload it can't read as its original JSON (ADR 0011: events from a newer version still travel and are kept).
4. Add a `Subject` to the envelope: a namespaced kind plus an id. The kind is a `&'static str` constant that each app defines, such as `concierge/task`, `concierge/project`, `concierge/automation`, `concierge/run`, `ensemblr/project` or `ensemblr/workspace`. The shared crate knows no app's kinds. Concierge's encoded form keeps its `task` field exactly as it is today; the Concierge codec maps it to and from `concierge/task`. Nothing already on disk or on the wire changes.
5. `concierge-event` keeps `Event`, `TaskEvent`, `ProjectEvent`, `AutomationEvent`, `SkillEvent`, `FilesEvent` and their codec, now built on `ensemblr-event`. It re-exports what Concierge's other crates import, so their code changes as little as possible.
6. Create `crates/ensemblr-log` (Apache-2.0), the SQLite side, behind a small API:
   - open with migrations: an ordered list of numbered, append-only migrations that each app supplies, plus the log's own;
   - append own events in sequence;
   - insert other Machines' events, idempotent on id and refusing a different payload under the same id, as ADR 0073 says;
   - read a subject's events in HLC order;
   - high-water marks per Machine;
   - subscribe to new events.

   Move the generic code out of `concierge-store`'s `schema.rs` and `replication.rs`. The late-event rule (rebuild only the subjects a late batch touches) becomes a callback the app supplies; Concierge's projection code stays in `concierge-store`.
7. Concierge's database file keeps its schema. If the shared migration runner needs its own bookkeeping table, add it in a migration that leaves every existing table and row as it is. Test opening a database created by the current `main` branch.
8. `concierge-sync` and `concierge-server` keep their wire types and HTTP routes. Change only what's needed to compile against the moved types. Subject-wide sync for Ensemblr is phase 16's job.
9. Benchmark the log, because Ensemblr appends a lot while 50 agents stream (ADR 0108). Add a Criterion bench in `ensemblr-log` that appends 100,000 events in batches and reads one subject back. Record the numbers in the Linear comment.

## Done when

- `nix develop -c just check` is green, the boundary check included, and `just server-test` passes.
- Every fixture from step 2 decodes to the same value and re-encodes to the same bytes.
- A Concierge database created on `main` opens, replays and keeps working on this branch, with no loss.
- A server built from this branch accepts pushes and pulls from a client built from `main`, tested end to end in `concierge-server`'s test suite.
- An event whose payload kind is unknown is stored and sent on unchanged.
- `ensemblr-event` and `ensemblr-log` contain no Concierge names, and the boundary check passes.
- Tests used temp dirs only (ADR 0106).
- TSC-315 is In Review, with a comment giving the log bench numbers and any assumption logged in `docs/plan/ensemblr/ASSUMPTIONS.md`.
