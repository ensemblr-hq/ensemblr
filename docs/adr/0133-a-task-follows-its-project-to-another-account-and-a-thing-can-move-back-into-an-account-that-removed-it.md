# A Task follows its Project to another Account, and a thing can move back into an Account that removed it

Partly supersedes ADR 0097. Two of its refusals got in the way of ordinary moves. Moving a Task into a Project of another Account, or of This Machine only, was refused until the user had moved the Task there first. And a thing that had moved out of an Account could never move back. The first move had that Account's server remove it for good (ADR 0079), the server turns every later event about a removed thing into a tombstone, and so ADR 0097 refused the move rather than lose the copy.

## Decision

**Moving a Task into a Project moves it to wherever the Project lives.** When a Task whose conversation has started moves into a Project of another Account, or of This Machine only, the store carries the Task there and writes its `Moved` event in one transaction, as any move between Accounts carries a Task (ADR 0097). Its events are copied into the Project's stream with their clocks and payloads, the originals become tombstones, and the daemon notes the work left on the servers. If any part fails, nothing changes. A Task with no message yet still stays on This Machine only and follows its Project with its first message.

**A copy a move writes goes to the new server marked as moved in.** The store lists the copies that a move, or a Task settling with its first message, writes into an Account's stream, and the envelope carries the mark. The mark sits outside the bytes the payload's encryption authenticates (ADR 0098), so a Machine from before reads the event as it always did. Other copies, such as the ones that keep this Machine's own writes when a removal takes the originals, carry no mark.

**A server takes a thing back when a copy marked as moved in arrives about it.** If the Account removed that Task or scope for good, the server lifts the removal before it stores the event, and from then on takes the thing's events as they come. The removal stays listed for the Account's Machines, now with how far it reached: for each Machine, the highest sequence number among the events about the thing that the server held at that moment. The server had already turned all of those into tombstones. A later move out of the Account removes the thing again, all of it, as a new removal.

**A Machine applies a removal only as far as it reaches.** A pull lists each removal with its reach. A removal without one takes every event of its scope, as before. One with a reach turns only the events up to each Machine's number into tombstones, leaves the thing and its files, and isn't recorded as a removal. A Machine whose stream of the Account holds copies a move wrote, which the server doesn't hold yet, waits to apply removals until the server has them, because the server sets a removal's reach when the copies arrive.

**A move out doesn't remove a thing that came back.** Before the daemon asks the first server to remove what moved, it checks whether a move has brought the thing back into that Account, on this Machine or on another, and leaves those things on the server. A move and the worker's removals on a server hold one lock, so a move back can't cross a removal in flight.

**A move back waits for a server that can take it.** A server says in `GET /v1/server` that it takes things back. Before the daemon moves a thing back into an Account it knows removed it, it asks that server. An older server, or one it can't reach, refuses the move with a sentence that says what to do, and nothing moves. Moves that don't go back into such an Account need no network, as before.

**Refusals name an Account the way the user does.** They use its Alias on this Machine, or its email address, and never its id, as in "it lives in Personal already".

## Considered options

- **A new identity for the returning thing.** It would come back under new ids, a new Subject on the server. Every event's payload names its Task or Project, the Scratch and the Claude Code, Codex and Pi transcripts sit in directories named after the Task, and Runs, Published copies and turn leases name it too. All of that would have to be rewritten, on every Machine that holds it.
- **Lifting the removal outright.** The server would forget it removed the thing. A Machine that applied the removal late would turn the returned copy into tombstones along with the originals, and one that never got the removal would keep the originals beside the copy and show the history twice.
- **A separate request that takes the thing back before the copies go up.** A round sends whatever the store holds, so the copies could reach the server first and become tombstones there. Marking the copies themselves puts the lift in the same transaction as the events it is for.
- **Keeping the refusals with clearer words.** The user would still move a Task in two steps, and a Project that left an Account could never go back.

## Consequences

- A thing that never comes back is removed for good as ADR 0079 and 0097 describe.
- The server's `removals` table gets a `through` column, so an older server can't open its database again. The store keeps which of its events moved in under one meta key per stream, and its schema stays as it was, so an older Concierge still opens the Machine's database.
- The wire gets `WireEvent::moved_in`, `Pulled::removals` and `ServerInfo::takes_back`, each optional, so older Machines and servers still talk to newer ones.
- A Machine from before this change applies a removal that a thing came back from to every event of the thing, so the thing disappears there until that Machine updates.
- Moving a thing back into an Account that removed it needs that Account's server to answer at that moment. Other moves still work offline.
- A Machine that hasn't yet heard of a return can still ask the first server to remove the thing late, after another Machine brought it back, and the thing is then removed again. The check before each removal keeps that window narrow.
- Two Machines that move the same thing at the same moment, one of them into an Account the other just moved it out of, can leave it in both Accounts. Crossing moves under ADR 0097 could already do this, and the mark doesn't make it more likely.
