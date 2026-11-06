# A Task is removed from the Sync server for good by replacing its events with tombstones

The log never deletes (ADR 0011), and since ADR 0065 a copy of it lives on a Sync server. Deleting a Task hides it on every Machine (ADR 0030), but its events, Scratch blobs and transcript stay on the server, readable by whoever runs it. ADR 0065 left removing a Task from the server for good to its own decision, before phase 19 ships. This is that decision. Phase 19 builds the sync that makes it necessary but not the removal itself; it is planned for phase 20, next to Published copies, which add a second reason to take a Task off the server.

## Decision

**Removing for good is its own action, on a Task already deleted.** Storage lists deleted Tasks (ADR 0051). There, a deleted Task gets "Remove from the server". The action warns that it can't be undone, and that a Machine that hasn't synced since keeps its own copy. Deleting a Task stays what it is today, so a deletion can still be undone by the Account's other Machines until someone removes it for good.

**The server replaces the Task's events with tombstones and drops its blobs.** It keeps each event's Machine, sequence number and clock reading, so ADR 0011's one number per Machine still describes what every Machine holds. The payload becomes a `tombstone` event that names the Task and nothing else. Blobs that only that Task's events named are deleted, and so are any Published copies of it. The server also records the Task as removed, refuses later events about it, and drops them from any push that carries them, so a Machine that was offline can't put the Task back.

**Machines drop what they hold the same way.** The server pushes the removal, and the daemon applies it the next time it syncs. The `events` table's triggers make the log append-only, so this is the one write that changes old events. A store migration lets the store rewrite an event's payload to a tombstone and nothing else, and only through this one function. Then the daemon deletes the Task's Scratch, its transcript and its rows in every projection.

**What stays is the fact that a Task existed.** Tombstones keep the Task's id, when its events happened and which Machine wrote them. Nothing the user wrote, Claude said or a tool returned remains.

## Considered options

- **Delete the events outright, on the server and on every Machine.** The sequence numbers would then have gaps, and "one number per Machine" would no longer describe what anyone holds, so every Machine would need a list of holes as well.
- **Encrypt each Task with its own key and forget the key.** It removes the content in one step, but the server must read Tasks in plain text to render Published copies and to pass shared Tasks to Collaborators (ADR 0065), so every event would need decrypting there.
- **Leave it to the operator's CLI.** That works for a server one person runs, but in a team the operator would read the request, and the Task, before removing it.

## Consequences

- ADR 0011's immutability gets one exception: an event's payload can turn into a tombstone, and nothing else about an event ever changes.
- A backup of the server or of a Machine taken before the removal still holds the Task.
- Until phase 20 builds this, deleting a Task leaves its content on the server, and only the operator can remove an Account, with everything in it.

Update (ADR 0095): the removal reaches the other Machines in the answer to their next pull, and the server's push only asks them to pull. Only the Account that started a Task removes it, every Account's events in a shared Task included. A Machine moves the Task's Scratch and Claude Code files to the trash as deleting does (ADR 0051), rather than unlinking them.

Update (ADR 0097, 0098): moving a Project, Task, Automation or Skill to another Account removes it from the first server the same way, by the id of the thing that the envelope names. The server can't read payloads any more, so it tombstones by the envelope.

Update (ADR 0133): a move can bring a removed thing back into its Account. The server then takes its events again, and the removal reaches only the events it held up to that moment, as each Machine's highest sequence number among them.
