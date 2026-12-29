# The Sync server leases a Task's turn to one Machine, and a message written elsewhere waits

Amended by ADR 0302: messages from Ensemblr are saved before acknowledgement and survive a daemon stop; their recorded settlement and deduplication are atomic.

ADR 0066 decided that each turn runs on the Machine that sent its message, and that a Task runs one turn at a time wherever it is. The server gives the turn to one Machine at a time and lets it go after a timeout when that Machine stops answering. The other Machines show the Task at work there, and a message written meanwhile waits and goes out once the turn ends. This records the lease that does that.

## Decision

**A turn holds a lease on the server.** Before a turn starts on a signed-in Machine, the daemon claims the Task's turn at `/v1/turns/{task}`. The server grants it when nobody holds it, when the holder's lease has run out, or when this Machine already holds it, and answers with who holds it otherwise. A claim by the Machine that holds the turn already keeps the turn's start time but is a grant of its own, with a new lease number. A lease lasts 90 seconds. The daemon renews it every 30 seconds while the Task works here, waiting for an approval or an answer included. The lease follows the work, not each turn: it is released once nothing is left to do, with no message waiting for `claude`, no Subagent running and no report due, and not before the turn's files have gone up and its events have reached the server (waiting ten seconds for them at most). A turn that starts while the lease waits for that takes it back instead of claiming another. Leases live in the server's database, so a restart of the server never hands a running turn to a second Machine.

**Before it claims, the daemon catches up.** It finishes a sync round, waits for the Task's Scratch to come down, and writes the Task's transcript where `claude` will look for it (ADR 0074). Only then does it claim and start `claude`. None of that holds up the Task's other requests, such as showing it or stopping it, and a stop cancels it and drops the message. A server that doesn't answer in about twenty seconds leaves the turn to run without a lease, with a notice if its files couldn't be brought down.

**The other Machines hear when a turn starts and ends.** The server pushes `TurnStarted` to the Account's other Machines when it grants a lease, and `TurnEnded` when the lease is released or runs out. A Machine whose socket opens asks for the turns running now. While another Machine holds a Task's turn, the Task here reads "At work on <Machine>".

**A message written meanwhile waits here.** A message sent in a Task whose turn another Machine holds isn't recorded or sent. The daemon holds it in memory, the Task shows it as waiting, and once the lease is released or runs out, the daemon claims the turn and sends the held messages in the order they were written. While it holds messages the daemon asks the server again every 30 seconds whether the turn is over, in case it missed the push that said so, and sends them without a lease if the server can't be reached. Stopping the Task here drops what it held. A daemon that stops drops them too. The Task's history says which messages were dropped, quoting the start of each.

**A lease that runs out cuts the turn off.** Every grant has its own lease number, and a renewal names it, so a Machine can only renew the lease it was given. A release names it too (`DELETE /v1/turns/{task}?lease=`): the server removes the row only when its Machine and its lease number match, and answers `204 No Content` either way. One that arrives late, from a lease the Machine has since replaced, changes nothing, so it can't end the turn that replaced it. When a lease runs out, the server tells the other Machines the turn ended, cut off, and keeps a note of whose it was. The next Machine to claim the Task is told that Machine's name and records "The turn on <Machine> was cut off: it stopped answering." in the Task's history, before its own message. Only the Machine that takes over records it.

If the cut-off Machine is still running the turn, its next renewal is refused as lost. It claims the Task again at once. If nobody took the Task meanwhile, it carries on under a new lease and the others hear the turn start again. If another Machine has it, it stops `claude`. Two Machines never keep working on one Task at once while both can reach the server.

**Without the server, turns run without a lease.** A Machine that isn't signed in, or can't reach its server, runs its turns as it always has, so Concierge keeps working offline. Its events and files go up with the next sync round.

## Considered options

- **Leases in the server's memory.** Simpler, but a server restarted mid-turn would grant the Task to the next Machine that asks while the first still runs it.
- **Queue the waiting message on the server, for the holder to run.** That runs one Machine's message on another Machine, which is what ADR 0066 refuses.
- **Record the waiting message at once.** It would sync to the Machine running the turn and show up in the middle of that turn's history, though `claude` there never sees it.
- **Refuse turns while the server can't be reached.** Safe from two turns at once, but a laptop on a plane couldn't use Concierge at all.

## Consequences

- A turn can't be stopped from another Machine. The user stops it where it runs, or waits for it to end (ADR 0066).
- Two Machines that both run a turn in one Task while offline produce both turns in the history, in clock order. What `claude` remembers is decided by ADR 0074.
- A Machine that sleeps mid-turn loses its lease after 90 seconds. If another Machine took the Task over meanwhile, the sleeping Machine stops its turn when it wakes; if none did, it carries on under a new lease.
- Held messages live only in the daemon's memory and are lost if it stops before the turn ends. The Task's history says they were dropped.
