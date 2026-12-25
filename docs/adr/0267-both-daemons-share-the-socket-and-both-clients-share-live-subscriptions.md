# Both daemons share the socket and both clients share live subscriptions

Amends ADR 0204. Both daemons had to learn separately how to refuse an answer too big for one frame. Both could silently lose an update, and a refused Task subscription could still suppress notifications.

## Decision

`ensemblr-socket` holds the instance locks, private listeners, same-user check, timed hello, request limit, outgoing queue and writer. Each daemon supplies its protocol, refusals, admission checks, request ordering and slow-client policy (ADR 0104). A store keeps its lock until it closes. A listener removes its own socket under lock. Stale removal requires both stream and datagram refusal: on macOS, a full live listener can refuse streams, while the datagram type check still identifies it as live.

An oversized answer fails under its own id after any subscription is withdrawn. An oversized subscription update ends that subscription explicitly. Both clients report the gap and reopen on demand through one shared live subscription. Each client chooses what to retry and how to apply the new state. Update watches remain long polls.

## Considered options

Closing the connection would leave unrelated callers unsure whether their commands ran. Dropping an update would leave a view showing old state as current.

## Consequences

Both protocols gain SubscriptionEnded. Their versions must match exactly as before (ADRs 0012 and 0190). An oversized snapshot still cannot be opened.
