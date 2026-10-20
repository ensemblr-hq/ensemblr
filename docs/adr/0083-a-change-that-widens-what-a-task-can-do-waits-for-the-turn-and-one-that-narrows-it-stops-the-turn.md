# A change that widens what a Task can do waits for the turn, and one that narrows it stops the turn

A Task's `claude` gets its working directory, its sandbox, its flags and its MCP servers when it starts. A change to the Task's Project, Access level, Grants or Connectors therefore reaches Claude only through a new `claude`. Until now the daemon stopped a running `claude` on any of those changes, and the next message started it again, resuming the session (ADR 0022, 0028, 0056). A change made while Claude worked ended the turn there and then. Moving a working Task into a Project stopped Claude in the middle of what it was doing (THE-303).

## Decision

**A change that widens what the Task can do lets the turn finish.** These are a move into a Project from no Project, a higher Access level, a Grant switched on, and a Connector change that leaves every Connector at least as open as it was. The daemon records the change at once, so the sidebar and the header show the new Project or level. The running `claude` keeps what it started with. The turn finishes, and so do the Subagents it started and the turns that hand Claude their reports (ADR 0053). Then `claude` starts again with the change, resuming the session, before the next message. A message written while the old turn runs waits in the daemon for the new `claude`, as one does after a model change (ADR 0026), so the first message after a move already runs in the Project.

**The header says what waits.** `TaskState::waiting` lists the waiting changes when a client subscribes, and `Update::WaitingChanged` replaces the list when it changes. The list is empty whenever the Task isn't at work. The app shows a line under the title, such as "Moves into Taxes when this turn ends."

**A change that narrows it stops the turn at once.** These are a move out of a Project or into another one, a lower Access level, a Grant switched off, and a Connector change that leaves any Connector less open than it was. The user means a cut-off to take effect now. As before, the turn is interrupted, what Claude says until it ends is recorded, and then the change is. If Claude was at work, the history then gets a notice such as "Claude stopped because the Task moved out of its Project." Its remedy is the new `NoticeRemedy::Continue`, which the app shows as a Continue link that sends "Continue" to the Task. The link goes away once the user writes to the Task again.

**A `claude` that is still starting starts again at once, whichever way the change goes.** No message has reached it yet, so nothing of Claude's is lost: the start goes again with what the Task can do now, and the message waits for it.

**What counts as more open is decided in one place.** A higher Access level reaches more (ADR 0004). For Connectors, Allowed is more open than Ask first, and Ask first more than Off. `ConnectorChoices::widens` compares each Connector's effective setting through the Task's layers before and after the change (ADR 0056), including the setting the Task gives every Connector it doesn't name.

**Computer use still refuses every widening change while a session runs** (ADR 0022).

## Considered options

- **Let a message written during the old turn go to the old `claude`**, as after a Folder change (ADR 0036, 0072). A follow-up written right after moving into a Project would then run without the Project's Folders and Instructions, which are the first thing the user expects it to have.
- **Stop the turn for every change, as before, and only add the notice.** That leaves THE-303 as it is. Moving a Task into a Project is filing it, and the user doesn't mean to stop Claude by doing that.
- **Count a move into a Project as narrowing when the Project turns a Connector off.** The user filed the Task and didn't switch anything off, so Claude isn't stopped for it. The running turn keeps the Connectors it started with until it ends.
- **Work out what waits by comparing the running `claude`'s launch with the Task.** The actor would have to keep a copy of everything a launch reads, the Connector layers included. A list of the changes recorded since it started is enough.

## Consequences

- A turn that goes on after a widening change works with less than the Task now allows. A call that only the new setup permits is refused by the old sandbox, as it was before the change.
- A message written while the old turn runs waits for that turn and its Subagents. Stopping the turn ends the message with it, as it ends the messages Claude already took (ADR 0026), and so does a `claude` that exits on its own.
- A narrowing change still costs the turn in progress. The notice says why, and Continue picks the work up again in the new setup.
- The daemon and its clients move to protocol version 27.
