# Detaching a Folder stops a turn that loses it

Applies to Concierge. Amends [ADR 0072](0072-a-project-has-a-screen-and-the-daemon-lists-its-outputs-memory-and-instructions.md) and extends [ADR 0083](0083-a-change-that-widens-what-a-task-can-do-waits-for-the-turn-and-one-that-narrows-it-stops-the-turn.md).

ADR 0072 lets a working Task keep a Project's Folder until its next message, because every other change of Folders worked that way then. ADR 0083 came later and stops the turn for a change that takes something away, and a Folder made Read only does the same ([ADR 0093](0093-a-folder-can-be-read-only-and-the-stricter-of-its-projects-and-its-tasks-setting-wins.md)). Detaching a Folder takes away the most and still waited.

## Decision

**Detaching a Folder stops the agent at once if the Task loses something by it.** That covers the Task's own Folder and its Project's, whether the detach is made on this Machine or arrives from another. The history then says, for example, "Claude stopped because /home/ada/Photos was detached." and offers Continue, after which the agent starts without the Folder.

**The places the running agent was given decide.** The daemon keeps the Folders it gave the agent, each with where this Machine had it and its mode. After every detach it works out what a start would give now. If a place the agent was given isn't in that start with at least the same mode, the turn stops. The deepest Folder that holds a place decides, as in the sandbox. Which Folder a place came from doesn't matter, and neither does whether the Task still has that Folder. So a Task whose other Folders still hold the place keeps working, and so does one whose agent never had it: attached during the turn, or with no place on this Machine. It stops later if what covered the place is detached too. The places are this Machine's, since two Folders that nest where they were attached can be mapped to unrelated directories here ([ADR 0076](0076-each-machine-maps-a-folder-to-its-own-path-and-an-unmapped-folder-is-left-out-of-the-turn.md)).

Mapping a Folder elsewhere, or off this Machine, is no detach and waits for the next message. A detach made while that waits takes the moved place along and stops the turn, even if the detach itself took nothing: that errs on the safe side. The history names a Folder that was detached, not the one that was moved.

The Project dialog counts by where this Machine has the Folders now, which the app gets with each Project and Task. It doesn't know what a running agent was started with, so its count can differ from the turns that stop.

**Changes of mode and level still compare records.** A Folder made read only, or a lower Access level, stops the turn as ADR 0083 and ADR 0093 say. Judging them by what the agent was started with would need its level and Grants kept too, which is a second comparison for no case anyone has hit.

**A Task at Sandboxed keeps working too**, since that level reaches no Folder. At Home access and Full access the turn stops, although the agent can still reach the path through the level: the user took the Folder away.

A Project's dialog says that working Tasks stop at once.

## Consequences

- A detach costs the turn in progress, as making the Folder Read only does.
- Taking a Folder off one Machine only, by mapping it away, still waits for the next message.
