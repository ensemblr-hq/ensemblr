# Ensemblr writes down its process groups, and every stop ends in SIGKILL

The whole-repo audit of November 2026 found three ways a process Ensemblr's daemon starts can outlive what owns it. A cancelled compute-queue job gives up its slot while its process still runs, and gets one `SIGTERM` and nothing more, so a job that ignores it keeps running unseen and survives the daemon. When a Harness's process is reaped, whatever it left in its group (a dev server, a watcher, an MCP server) gets one `SIGTERM`, and what ignores it survives the Session. And Ensemblr's daemon gives its Harnesses no ledger, so after a crash nothing stops the groups of its Sessions and jobs: ADR 0080 does that for Concierge only.

## Decision

**Ensemblr records each group in its store.** The daemon's `leftovers` module implements `GroupLedger` over a `process_groups` table in its store. Each row holds what Concierge's records hold: the group, its leader's start time and the boot it started in. The Claude Code, Codex and Pi backends get the ledger with `with_ledger`, and the compute queue puts each job's leader on it while the job runs. A row goes when its group is gone.

**The sweep runs first at start.** `ops::started` calls it before it publishes anything or resumes a Session, so none of the new daemon's groups is on the list yet, and the socket's lock, taken before the store opens, makes it the only daemon. Each row is judged as ADR 0080 sets out. A row from another boot, or of a pid another process has taken since, is removed with no signal. The dead daemon's groups get `SIGTERM`, then `SIGKILL` after three seconds. A row the system won't say enough about is kept for the next start, and every other row is removed.

**Concierge's identity check moves into the shared crate.** It has no Concierge types, so the platform readings of start time and boot, `Record` and its verdict, and the stop itself moved from `concierge-daemon`'s `leftovers` into `ensemblr_harness::leftovers`, and both daemons use them. Each daemon keeps only its own storage: Concierge its files, Ensemblr its table. Nothing in `apps/ensemblr/` depends on a `concierge-*` crate.

**A cancelled job keeps its slot until its process is gone.** Cancelling a running job only marks it. The task that owns the job's child sends its group `SIGTERM`, waits five seconds, sends `SIGKILL` if the child hasn't exited, and reaps the child. A member of the group that outlives the leader gets what is left of the five seconds, looked at every 25 ms, then `SIGKILL` right after a look that found it: while the group has a member its id can't be reused. The job is recorded `Cancelled` once the group is empty or the kill is sent. A waiter learns it then, and the queue starts the next job then. Only that task signals the group, and only it reaps the child. The daemon's stop cancels every job the same way and waits on its blocking thread, up to six seconds, for them to go, inside the ten seconds the stop gives what the daemon started.

**What a Harness leaves in its group is killed after a grace.** When `HarnessProcess` reaps its child it sends the group `SIGTERM`, as before. A group that is empty by then costs the stop nothing more. Otherwise a task looks at the group every 25 ms, sends `SIGKILL` if it is still there after two seconds, and drops the ledger's entry once the group is empty or the kill's grace is over too. A stop waits for that task. The group's id stays the Harness's while anything is in it, and each signal follows a look that found the group, so no signal reaches an id that emptied long enough ago to be reused.

## Considered options

- **Records as files beside the socket, as Concierge keeps them.** Ensemblr's daemon would need a private directory and atomic writes of its own for data its store already writes in one transaction.
- **A second copy of the identity check in Ensemblr's daemon.** The code splits off cleanly, and two copies would drift apart.
- **Signal a cancelled job's group from the cancel, with its pid kept in the job.** The pid stays in the job until the watcher has reaped the child and taken the queue's lock, so a cancel in that window would signal a group id that may be another process's.

## Consequences

- Every Harness process and every job writes and deletes one row. On macOS the row costs a `ps` and a `sysctl`, run off the async threads.
- A daemon start that finds leftovers waits up to about four seconds, as Concierge's does.
- Stopping a Session whose Harness left something that ignores `SIGTERM` takes up to two seconds longer. Concierge's stop of an empty group is as fast as before.
- A job that exits on its own leaves its group alone: a build may start a helper meant to stay. Its row goes when the leader is reaped.
- On a current-thread runtime, which only tests run, the daemon's stop doesn't wait for its jobs: their watchers signal them once the runtime runs again.
