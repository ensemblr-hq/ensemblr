# Shared log events name an app's Subject, and each app runs the log's migrations in its own list

Phase 3 (TSC-315) moves the mechanics of Concierge's replicated log (ADR 0011, 0073) into `ensemblr-event` and `ensemblr-log`, so Ensemblr's daemon can write its synced state as events from its first commit (ADR 0113). Concierge's envelope names one thing an event belongs to, its Task, and it does so in three places: the `task` column of the store's `events` table, `Replicated::task`, and the wire's `task` field. Concierge's database is at schema version 19, and Machines running `master` builds open the same file. The shared crates can't say "Task", and they can't change a byte of any of that.

## Decision

**An event is about at most one Subject: a kind and an id.** A kind is a `&'static str` constant spelled `<app>/<thing>`, such as `concierge/task` or `ensemblr/workspace`. Each app declares its own kinds, and the shared crates know none of them. The shared envelope is `Recorded<P>`: the event's id, its HLC reading, its Subject and its payload. Until the app reads it, the payload is the JSON exactly as it was first written, `Recorded<String>`.

**An app's `events` table says where it keeps the Subject.** A new app takes `LOG_V1`, whose table has `subject_kind TEXT` and `subject BLOB`. Concierge keeps its table as it is: its one kind, `concierge/task`, lives in the `task` column. The kind's name is written nowhere in Concierge's file or on its wire, so nothing there changed.

**Each app runs the log's migrations in its own list.** `ensemblr_log::migrate` applies one ordered, append-only list per database and counts it in `PRAGMA user_version`, as Concierge's store always has. The log's schema ships as constants. A new app puts `LOG_V1` first and its own tables after it, in the same file. A later change to the log's tables ships as `LOG_V2`, which each app appends to its list when it takes the change. Concierge's 19 migrations already hold the log's tables, so it lists none of the constants, and its file stays at version 19.

**A Subject of a kind the table doesn't keep is refused.** Writing one is an error, and reading one back from `LOG_V1`'s columns counts as damage. Phase 16, which puts Subjects on the wire, decides what a Machine does with a kind from a newer app.

## Considered options

- **Two tracks of migrations, counted in a bookkeeping table.** The log could then change its own tables without each app's list. Concierge's file would gain a table it doesn't need, and adding it as migration 20 would make every `master` build refuse the file as newer.
- **The Subject inside the payload's JSON.** That changes every event's bytes, and with them its encryption and the server's check that a resent event is the same one (ADR 0073, 0098).
- **Concierge's `Recorded` and `Replicated` as aliases of the shared envelope.** About 80 call sites would change for no change in behaviour. They convert to and from it at the store's boundary instead.
- **Kinds as `Cow<'static, str>`,** so a kind from a newer app could be kept and sent on. Nothing needs that before phase 16.

## Consequences

- Concierge defines only `concierge/task`, the one kind its envelope carries. `concierge/project`, `concierge/automation` and `concierge/run` wait until phase 16 puts them on the wire.
- The log can't upgrade its own tables. Every change to them is a constant that each app appends, in step with its own migrations.
- Payloads pass through the shared crates as text, never parsed or encoded again. Tests pin Concierge's event JSON, a database written by `master` and a `master` client's exchange with the Sync server, so a change that alters a byte fails.
