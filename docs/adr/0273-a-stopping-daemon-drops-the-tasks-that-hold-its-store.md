# A stopping daemon drops the tasks that still hold its store

A daemon's locks go with its store, so that nothing writes the store beside a new daemon. Both daemons also started tasks they kept no handle of, and each held the daemon's state. Shutdown waited a while for them and then returned with the locks still held, so a daemon started next in the same process found them taken. In Ensemblr a Fleet member that never answered was enough. In Concierge it was a `claude auth status` that never answered. Ensemblr could also fail with no task involved, because it gave its store one second to close and a busy disk can take longer.

## Decision

**Spawn a task through the daemon's `Tasks` (`ensemblr_socket::tasks`) when nothing keeps its handle and it can hold the daemon's state across an `await`.** A task that something else aborts, or that holds only a `Weak` between waits, stays on `tokio::spawn`.

**Shutdown drops those tasks only when they are in the way.** Work that is winding down keeps the time it already had: 1 s in Ensemblr, and the store thread's 10 s in Concierge. After that `Tasks::end` cancels what is left, and the daemon waits for the store again.

**Ensemblr waits for the store to close until the closing grace ends.** The shutdown is still budgeted for 29 s.

## Considered options

- **Only wait longer.** A task waiting on the network can outlast any wait the service manager allows.
- **Track every task and wait for all of them.** The daemons already know when the store is free, so a second count would repeat it.
- **Cancel when shutdown begins.** That would cut off a write that today finishes while the daemon closes.

## Consequences

- A dropped task stops at its next `await`. A blocking call it started keeps running, and keeps the locks until it returns.
- Installed daemons were unaffected: the process exits after shutdown and the kernel releases the locks. The fault showed in tests that restart a daemon in one process.
