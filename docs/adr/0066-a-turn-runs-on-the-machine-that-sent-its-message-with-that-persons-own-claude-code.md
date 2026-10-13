# A turn runs on the Machine that sent its message, with that person's own Claude Code

With a Sync server (ADR 0065), the user can continue a Task from any of their Machines, and a Collaborator can send messages in it from theirs. So each turn needs a rule for where Claude runs. We picked the Machine that sent the message, running the Claude Code login of whoever is at it. Nobody's turn runs on somebody else's computer or on somebody else's subscription.

## Decision

**Each turn runs on the Machine that sent its message.** If that Machine is behind, its daemon first fetches the Task's Scratch and Claude Code session from the server. Then it starts `claude` with `--resume`, inside its own sandbox (ADR 0004), and syncs both back when the turn ends. The `claude` is the one installed and signed in on that Machine. Credentials never move between Machines, so ADR 0001 holds.

**A Task runs one turn at a time, wherever it is.** The Machine about to send asks the server for the Task's turn, and the server gives it to one Machine at a time. While a turn runs, every other Machine shows the Task at work on that Machine and, for a Collaborator, who sent it. A message written meanwhile waits and goes out from the Machine where it was written once the turn ends. If the Machine holding the turn stops answering, the server lets the turn go after a timeout. The events written so far stay, and the Task shows that the turn was cut off.

**Each Account sets its own Access level, Approval mode and Grants in a Task.** A Collaborator's turn runs on the Collaborator's Machine, so what that turn may reach is the Collaborator's call. In a Task they were invited into, they start at Sandboxed with Ask. The inviter's choices never apply on a Collaborator's Machine, and the Collaborator's never apply on the inviter's. Connectors, the Model and the Thinking level come from the Machine that runs the turn as well.

**Folders follow ADR 0065's mapping.** A Collaborator maps the Task's Folders to paths on their own Machines, or sends without them. A Folder on the inviter's Machine is never reachable from a Collaborator's turn.

**For now, only a Task outside every Project can have Collaborators.** A Task in a Project gets the Project's Instructions and Memory, and a Project belongs to one Account. Sharing a Project with Collaborators needs its own decision. Until then, the user moves the Task out of its Project before inviting anyone.

## Considered options

- **The inviter's Machine runs every turn, and a Collaborator's messages are relayed to it.** The inviter's Machine has to be online, the inviter pays for everyone's turns, and a Collaborator drives the inviter's computer at the Task's Access level, which at Full access is a remote shell. It also puts one person's Claude subscription in someone else's hands.
- **Collaborators only watch.** Simple and safe, but then the user can't work on a Task with anyone else.
- **ADR 0009's "Continue here".** An explicit handover step, which the server makes unnecessary because it always has the session.

## Consequences

- A turn can't move once it has started. To send from another Machine, the user stops it first or waits for it to end.
- The first turn on a Machine that is behind waits for the Scratch to download. A large Scratch slows that first turn down.
- A Collaborator's Machines get only the shared Task's events from the inviter's Machines, so those Machines' sequence numbers reach them with gaps. ADR 0011's "one number per Machine" then can't describe what a Collaborator's Machine holds, and the server keeps a cursor per receiving Machine instead.
- Everyone in a Task shares its Scratch. Whatever one person's turn copies into it, such as a file from their home directory at Home access, reaches every Collaborator's Machines.
