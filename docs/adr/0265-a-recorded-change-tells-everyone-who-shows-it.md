# A recorded change tells everyone who shows it

Builds on ADR 0105 and ADR 0108.

A Session's facts were kept in the records, in its feed and in the gate's
snapshot, and a Workspace's in the records, the hub and the Backlog. Each
writer recorded an event and then told the others by hand, and some forgot. A
Session that moved away and back showed its old name and model, and deleting a
live Workspace left the Backlog wrong. Two writers at once could also leave
memory in another order than the log. These faults were found by reading the
code. Only the Backlog one was reproduced, by a test.

## Decision

**One module writes the Workspaces' records and tells what changed.**
`workspaces::record` commits, folds, compares the record before with the record
after, and tells the Sessions' feeds, the gate's facts, the sleep inhibitor,
the hub and the Backlog. An arrival by a Move, a creation and a deletion
replace the record through the same module. `State::records()` can only be
read.

**A change is committed, folded and told before the next one starts.** One
lock, `State::recording`, covers the three steps, so memory and feeds end as
the log ends. The records' lock is never held while anything is told.

**A record decides only what it holds.** A Session's actor keeps its state
while it runs, its activity, context, last line and queue. The writers of the
timeline keep the unread count. A record sets the state only of a Session that
is closed or at rest.

**The Backlog is recomputed in the background.** A change marks it stale, and
one task recomputes it, once for a burst.

## Considered options

- **Tell by event.** A table from each event to what it touches is as easy to
  forget as the calls were, and an arrival or a creation has no event in hand.
- **Subscribers to a stream of changes.** Every listener is known and in this
  daemon. A channel would lose the order and the guarantee that an answer
  follows its own change.
- **Serialise by Workspace.** The store already takes one write at a time, so
  more locks buy nothing.

## Consequences

- A new field of a Session's record is mapped once, in
  `hub::sessions::take_record`.
- Showing a Workspace can wait for one commit in progress. Streaming never
  does.
- Promoting a sub-agent shows it as an Orchestrator at once, and its next
  message waits until its Harness has let go.
- Clients can see a Workspace archived or restored one frame before its work
  state settles.
