# Both daemons share the socket and both clients share live subscriptions

Amends ADR 0204. Both daemons had to learn separately how to refuse an answer too big for one frame. Both could silently lose an update, and a refused Task subscription could still suppress notifications.

## Decision

`ensemblr-socket` holds the instance locks, private listeners, same-user check, timed hello, request limit, outgoing queue and writer. Each daemon supplies its protocol, refusals, admission checks, request ordering and slow-client policy (ADR 0104). A store keeps its lock until it closes. A listener removes its own socket under lock. Stale removal requires both stream and datagram refusal: on macOS, a full live listener can refuse streams, while the datagram type check still identifies it as live.

An oversized answer fails under its own id after any subscription is withdrawn. An oversized subscription update ends that subscription explicitly. Both clients report the gap and reopen on demand through one shared live subscription. Each client chooses what to retry and how to apply the new state. Update watches remain long polls. Their shared `WatchFeed` suppresses equal replies on the current connection and returns the first fresh snapshot after reopening, even when equal. Pinned watches return connection failures to their caller.

`Connection::subscribe` registers updates before dispatch and transfers the route into `Live` alongside its opening answer. Cancellation removes both response and update routes. `Live` drains buffered updates before reporting one disconnect; only the following read attempts to reopen. Dropping or explicitly ending a route withdraws it on its original connection, without echoing daemon retirement or a previous overflow unsubscribe. Reopening installs the fresh route and replaces its opening snapshot before returning `Resubscribed`.

All push subscriptions use this pull-driven path, with no forwarding task or second queue. Each client retains typed response projection, relevant-update filtering and its transient-error classification. One retry operation serves both push and long-poll feeds: immediate first attempt, then 100, 200, 400, 800, 1,600 and at most 2,000 milliseconds after transient failures. Permanent failures return immediately; initial subscription attempts are never retried. Commands retain their existing delivery and restart semantics.

## Considered options

Closing the connection would leave unrelated callers unsure whether their commands ran. Dropping an update would leave a view showing old state as current.

## Consequences

Both protocols gain SubscriptionEnded. Their versions must match exactly as before (ADRs 0012 and 0190). An oversized snapshot still cannot be opened.
