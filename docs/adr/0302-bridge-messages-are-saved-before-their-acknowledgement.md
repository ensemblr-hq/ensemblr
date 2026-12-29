# Bridge messages are saved before their acknowledgement

Amends ADR 0124 and ADR 0077. This changes Concierge's held messages from Ensemblr, not messages written by the user on another Machine.

## Decision

Ensemblr gives a message one UUID for its whole life, including a notification and any later offer. Concierge still accepts the older `<run>-<n>` ids. Concierge saves each accepted message in its existing machine-local `meta` table before acknowledging it. Its entry is the authority for whether an id was seen before; an endpoint generation change does not forget it.

An entry records the destination Task, arrival order, text and whether Ensemblr has confirmed its acknowledgement and the Task has been given the message. Recording the Task's message, or its dropped-message notice, and settling the entry is one store transaction. A settled entry retains no text and stays as a tombstone until Ensemblr confirms the acknowledgement. An acknowledged held entry stays until it is settled. When both facts hold, the entry is deleted.

A held message survives a crash, a clean daemon shutdown and an update. A user's Stop drops it with a notice. A Task that cannot send it records the reason with its settlement. A deleted Task settles its entries with deletion. A message recorded before a crash is not sent again; this preserves the existing rule for a user's recorded message when its Harness has not yet received it.

The inbox saves messages independently and nudges their Task actors without waiting for a turn to start. A Task's actor is nudged off the acknowledgement path and loads under a lock of its own, and routing reads never wait behind a history load, so a slow Task does not delay another Task's acknowledgement. A failed store write gives no acknowledgement, and neither does a store read that fails while a message is routed: Ensemblr offers it again.

Whether the Task still takes messages is checked, and a deleted or archived Task's entries are collected, under the lock that saves them, so no entry outlives its Task. A saved entry that can't be read is set aside: its id is refused and never overwritten. When none can be read, Concierge accepts no message until a restart, and Tasks still settle and delete. Acknowledgements survive a connection change and can clear an unread notification after the original call timed out.

While a trusted control file names Ensemblr but its daemon does not answer, the watcher reconnects after one second, doubling to thirty seconds. A missing file, an untrusted file or a different app version starts no timer.

## Compatibility

No schema or `user_version` changes. The previous release ignores the new local `meta` keys and can open the same store. Rolling back leaves held Bridge messages unread until an updated Concierge returns.

Bridge result fields are additive and defaulted. `ConciergeMessage.taskOnly` limits a later notification offer to its original Task; `automatic` identifies Ensemblr as its author. Older Concierge ignores both fields; newer Concierge treats omitted fields as false. Requests keep their existing strict argument validation. Different app versions retain the existing version mismatch check.

## Consequences

Crash safety depends on writing transcript events and settlement under the same message lock and store transaction. Neither an acknowledgement cache nor the actor's in-memory held list may decide whether to start a second turn. A store failure retains the durable entry for the next daemon start instead of retrying a turn in a loop.
