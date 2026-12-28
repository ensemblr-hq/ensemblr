# Detaching a Folder stops a turn that loses it

Applies to Concierge. Amends [ADR 0072](0072-a-project-has-a-screen-and-the-daemon-lists-its-outputs-memory-and-instructions.md) and extends [ADR 0083](0083-a-change-that-widens-what-a-task-can-do-waits-for-the-turn-and-one-that-narrows-it-stops-the-turn.md).

ADR 0072 lets a working Task keep a Project's Folder until its next message, because every other change of Folders worked that way then. ADR 0083 came later and stops the turn for a change that takes something away, and a Folder made Read only does the same ([ADR 0093](0093-a-folder-can-be-read-only-and-the-stricter-of-its-projects-and-its-tasks-setting-wins.md)). Detaching a Folder takes away the most and still waited.

## Decision

**Detaching a Folder stops the agent at once if the Task loses something by it.** That covers the Task's own Folder and its Project's, whether the detach is made on this Machine or arrives from another. The history then says, for example, "Claude stopped because /home/ada/Photos was detached." and offers Continue, after which the agent starts without the Folder.

**A Task that still has the Folder another way keeps working.** Its own Folder or its Project's may be the same one, or hold it, with at least the same mode. The deepest one that holds it decides, as in the sandbox.

**A Task at Sandboxed keeps working too**, since that level reaches no Folder. At Home access and Full access the turn stops, although the agent can still reach the path through the level: the user took the Folder away.

A Project's dialog says that working Tasks stop at once.

## Consequences

- A detach costs the turn in progress, as making the Folder Read only does.
- Taking a Folder off one Machine only, by mapping it away, still waits for the next message.
