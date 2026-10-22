# A Task is shared through its own events, and the server passes it on by Task

ADR 0066 decided that a Collaborator's turn runs on their own Machine with their own settings, and that the server keeps a cursor per receiving Machine because a shared Task's events reach a Collaborator with gaps in their numbering. ADR 0065 put sharing on the Sync server. Phase 21 builds it. This records how a Task becomes shared, what the server passes to whom, what a Machine takes from another Account's events, and how the people in one Task see each other at work.

## Decision

**Who shares a Task is in the Task's own events.** The Account that started a Task invites another Account with a `CollaboratorInvited` event and removes one with `CollaboratorRemoved`. Before it writes an invitation, the daemon asks the server for the Account with that address (`POST /v1/accounts/find`), so the invited Account has to exist on the same server. The server reads those events as it stores them and keeps who shares each Task. An invitation or a removal counts only when it comes from the Account the server already knows as the Task's starter or, for the first invitation, from the Account that holds the Task's `Created` event. The history, the other Machines and the server's own record all follow from the same events.

**The server passes a shared Task's events by Task, with a cursor for each receiving Machine and Task.** A pull answers with the Account's own events as before and, in `shared`, the events other Accounts' Machines wrote in the Tasks this Account shares, each with the Account that wrote it. A Collaborator gets the Task's events from the Account that started it and from the other Collaborators. The Account that started it gets its Collaborators' events. Nothing else from any Account leaves it, and the server never passes on a Task's start, an invitation or a removal written by anyone but the Account that started the Task, so a Collaborator can't start the Task over on the others' Machines. Positions come from a counter that never goes back, so deleting an Account doesn't hand its numbers to newer events behind someone's cursor. The answer says how far the cursors may move (`shared_through`), and the Machine sends that back with its next pull once it has stored the events. The server then moves its cursor for that Machine in every Task it already shared at that point. A Task shared later starts from its first event. A Machine that never sends the number back, such as a daemon that restarted, gets those events again and already holds them.

**A removed Collaborator gets the Task up to the removal and nothing after.** Their Machines receive the `CollaboratorRemoved` event itself, so they know, and the Task stays there as it was. Their daemon refuses new messages in it, and their later events in it never reach anyone else.

**A Machine takes from another Account's events only what belongs to the Task.** The store records which Machines are another Account's as their events arrive. The fold takes another Account's start of the Task, only while the Task is new here, its title, activity, Scratch and Claude Code session, and, from the Account that started the Task alone, its Folders and Collaborators. Each Machine still maps the Folders for itself (ADR 0076). It ignores what that Account sets for itself: the Access level and Grants, the Approval mode, the model, the thinking level, the Connectors, and pinning, placing, moving, archiving and deleting the Task. A Task another Account started folds as Sandboxed with Ask, outside every Project, on Claude Code's default model and thinking level. "Allow for the rest of this Task" counts only from this Account's own answers. The history leaves out the other Account's settings too, and names the Account that sent each user message that isn't this Account's.

**A shared Task's turn is one lease, kept under the Account that started it.** A claim from any Account that shares the Task uses that lease, so the Task runs one turn at a time across Accounts (ADR 0077). Every turn the server reports names the email address of its Machine's Account, and the other Machines show "Working on <address>'s message on <Machine>".

**A Collaborator reads another Account's blobs only through the Task.** `GET /v1/blobs/{hash}?task=` answers with another participant's copy of a blob when a `files` event that participant wrote in that Task names it.

**Typing goes through the server and is never stored.** While the user types in a shared Task, the composer says so at most every three seconds, and the daemon passes it on with `POST /v1/typing/{task}`. The server pushes it to the other Accounts' Machines, which show who is typing until they hear that it stopped, see that person's message, or eight seconds pass.

**Only the Account that started a Task changes its Folders and who shares it.** A Collaborator's daemon refuses to attach or detach a Folder, invite or remove anyone, and every Machine's fold ignores such events from anyone else.

**Only a Task outside every Project can be shared** (ADR 0066). The daemon refuses an invitation in a Task in a Project, and refuses moving a shared Task into one.

## Considered options

- **An invitation API whose table on the server is the truth, with an event for the history.** The two records could disagree, and a removed Collaborator would never learn of the removal: the server stops passing the Task before the event that says so reaches it.
- **Cursors kept by the receiving Machine.** They would be stored in the same transaction as the events they cover, but they count the server's own positions, which a server restored from a backup reuses.
- **One cursor per receiving Machine.** A Task shared later already has events behind that cursor, so it would arrive without its beginning.
- **The server filters out another Account's settings.** It would have to know which kinds of event are personal, and a kind added by a newer daemon would get past an older server. The server filters by Task, which is the boundary between Accounts, and each Machine's fold filters by kind.

## Consequences

- `holds` still names other Accounts' Machines with the highest number held of each, but that number no longer covers everything below it. The server ignores those Machines in `holds` and uses its cursors.
- A Machine that signs out of one Account and into another keeps the events it wrote under the first, and they read as its new Account's own.
- Everyone in a Task shares its Scratch (ADR 0066). A file one person's turn writes there reaches every Collaborator, and counts towards the limit of the Account whose Machine uploaded it.
- Finding an Account tells a signed-in Machine whether an address has an Account on the server, as asking for a code already does (ADR 0070).
- A Task's history on a Collaborator's Machine shows no Access level from the Account that started it. Their own changes read as changes from Sandboxed.

Update (ADR 0097, 0098): the server reads which event starts a Task, and whom an event invites or removes, from the envelope instead of the payload, and an invitation carries the Task's keys sealed to the invited Account. A Machine that signs out of an Account drops that Account's events instead of keeping them.
