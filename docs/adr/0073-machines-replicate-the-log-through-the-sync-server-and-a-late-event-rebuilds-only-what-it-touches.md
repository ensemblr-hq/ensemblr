# Machines replicate the log through the Sync server, and a late event rebuilds only what it touches

ADR 0011 gave every event an id that a Machine numbers itself and an HLC that orders the log, so that sync would need no migration. ADR 0065 moved sync onto a Sync server, and ADR 0070 built the server, its Accounts and the push socket. Phase 19 makes the log actually travel. This records how events go up and come down, what the server refuses, and how a Machine folds events that arrive out of order.

## Decision

**A Machine pushes only its own events, and the server takes them only in order.** The daemon posts a batch of its own events to `/v1/events`. Each carries its Machine, its sequence number, its packed HLC, its Task if it has one, and its payload exactly as the log holds it, never re-encoded. The server takes a batch only if every event is the pushing Machine's own and the sequence numbers follow on from the highest it holds for that Machine with no gap. An event it already holds is accepted again if the payload is the same, so a retried batch is harmless. A different payload under the same id is refused as a conflict, which is what a Machine restored from an old backup looks like. The answer says how far the server now holds this Machine's events.

**The server refuses events stamped more than 60 seconds ahead of its own clock.** ADR 0011 asked for this so that one Machine with a clock far ahead can't pull every other Machine's HLC forward. The whole batch is refused and nothing is lost: the events stay in the Machine's own log, the daemon says the clock is ahead, and they go up once the clock is fixed or the server's time catches up with them.

**A Machine pulls by saying what it holds, one number per Machine.** It posts the highest sequence it holds for each Machine to `/v1/events/pull`. The server answers with the Account's events from other Machines past those numbers, in the order it received them, at most 1,000 at a time, with `more` set when there are others. The answer also says how far the server holds the asking Machine's own events, so the daemon knows what to push next without a request of its own. Because the server only takes each Machine's events in sequence and sends them in the order it took them, what a Machine holds of any other is always an unbroken run from 1, and one number describes it.

**The daemon syncs in rounds.** A round pulls until nothing is left, then pushes its own events from where the server stands. A round starts when the daemon starts signed in, when the push socket opens, when the server pushes `Events` because another Machine sent some, shortly after this Machine writes events, and every five minutes in case a push was missed. Rounds never overlap. A round that fails waits and tries again with the push socket's growing wait. Settings shows when the Machine last synced, how many of its events the server doesn't have yet, and what went wrong last.

**An event from another Machine moves the local clock past it.** The store observes each arriving event's HLC (ADR 0011), so whatever this Machine writes next sorts after everything it has seen.

**A late event rebuilds only the projections it touches.** An event that sorts after everything already applied to its Task, Project, Automation or Run is folded on top, as a local append is. One that sorts before something already applied to the same thing can't be: a rename that arrives late would win over a later one, and the first `RunEnded` would no longer be the first. Each projection row follows from its own thing's events alone. A Task's row, its Outputs and its search entries come from the Task's events. A Project's, an Automation's and a Run's row each come from their own. So the store empties the rows of each thing the late batch touches and folds that thing's events again, in log order, in the same transaction that writes the batch. Two Machines working on different Tasks at once never rebuild anything. A full rebuild stays for upgrades (ADR 0011).

**The UIs hear about what arrives.** After each batch the daemon tells subscribers what changed, as if it had happened here. New entries go to a Task's subscribers, changed Tasks and deleted ones go to the Task list, and Projects and Automations get a "changed" nudge that has the UI read them again. A Task whose rows were rebuilt is sent whole again.

## Considered options

- **Rebuild every projection whenever an event arrives late.** Simple and obviously correct, but late events are the normal case when two Machines work at the same time. Network delay alone makes the other Machine's events sort before the ones written here a moment later. Replaying the whole log on most pulls would stall every append behind it.
- **Re-apply from the late event's place in the log onward, without emptying anything.** It is the cheapest rebuild, but the fold isn't idempotent: search entries would be indexed twice, and a `RunEnded` already applied would keep winning over an earlier one.
- **Let the server re-sequence events into one Account-wide order.** Machines would then need the server's numbering to describe what they hold, and ADR 0011's identity would stop being enough. The server's arrival order is used only to batch the answer to a pull.
- **Partial batches.** The server could take the events before a refused one and drop the rest. Refusing the whole batch keeps one rule for every refusal, and a batch is resent from where the server stands anyway.

## Consequences

- A Machine whose clock runs more than a minute ahead stops sending until its clock is fixed, and Settings says why. Events it receives still arrive.
- A server restored from an older backup holds fewer events than its Machines. They push the rest again from where it stands, since the answer to a pull says.
- A Machine restored from an older backup reuses sequence numbers the server already holds with other payloads. The Machine notices when the server says it holds more of its events than it has written, and stops sending before it asks; and the server refuses any it does send as a conflict. Either way it says so. Recovering from that needs the Machine signed out and in again as a new Machine. That isn't built.
- Events a Machine can't read, from a newer Concierge, still travel and are kept, as ADR 0011 requires.
- The store reads each arriving batch's Tasks back from the log to rebuild them. A late event in a Task with a long history costs a replay of that Task alone.

Update (ADR 0097, 0098): each Account syncs in rounds of its own, pushes only its own stream, and says in `holds` what the Machine has of that Account's Machines alone. Payloads travel encrypted, and the conflict check compares ciphertext, which encrypting the same event again reproduces.
