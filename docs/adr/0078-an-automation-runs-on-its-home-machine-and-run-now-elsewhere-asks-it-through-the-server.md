# An Automation runs on its Home machine, and "Run now" elsewhere asks it through the server

Partly superseded by ADR 0092. An Automation now runs on every Machine of the Account or on the Machines the user picked, each firing its Trigger, instead of on one Home machine. "Run now" on another Machine still goes through `/v1/runs`, now to each of those Machines. The text below is kept as the record of the earlier decision.

Automations sync with everything else (ADR 0065), so every Machine of an Account knows every Automation. Each must still start a Run only once: a schedule firing on two Machines would do the work twice, and a watched Folder is a path on one Machine (ADR 0076). ADR 0065 decided that Automations keep a Home machine, and that "Run now" from another Machine goes through the server, with the Home machine starting the Run when it next hears from the server.

## Decision

**An Automation's Home machine is the Machine it was made on, and editing it elsewhere keeps it.** Every Automation already records its Home machine in its `Saved` events, since phase 9. A new version saved on another Machine carries the same Home machine forward, so editing an Automation never moves it.

**Only the Home machine fires its Triggers.** The trigger engine already starts Runs only for the Automations whose Home machine it runs on: schedules, watched Folders, the webhook, login and wake (ADR 0021). Phase 19 makes the engine read the Automations again when another Machine's events change them. A schedule's checkpoint is machine-local meta, so it is the Home machine's own.

**"Run now" on another Machine is a request to the Home machine.** The daemon posts the Automation and its Home machine to `/v1/runs`. The server keeps the request until the Home machine takes it and pushes `RunRequested` to it if it is connected. A Home machine also asks for waiting requests whenever its push socket opens. It starts the Run as it would for its own "Run now", then acknowledges the request, which the server forgets. A request that can't start a Run for now, as the daemon is stopping, isn't acknowledged, and the server delivers it again. The Run's Task and history reach the asking Machine like any other Task. "Run now" while not signed in, or when the server can't be reached, is refused with that reason.

**Editing an Automation works on any Machine.** A new version syncs to the Home machine, whose engine picks it up as it does a local edit.

## Considered options

- **Every Machine fires every Trigger, and the first Run to sync wins.** Machines would race, the losers would have done the work anyway, and Folders aren't on every Machine.
- **Elect a Home machine on the server.** It would survive the Home machine going away for good. It also needs a liveness rule and moves Runs between Machines without the user choosing. Moving the Home machine by hand can come later, as a new version of the Automation with another Home machine.
- **Start the Run on the asking Machine.** The Automation's Connectors, Folders and Grants were chosen on its Home machine, and ADR 0066 keeps a turn on the Machine that sent its message: the Home machine sends a Run's first message.

## Consequences

- An Automation whose Home machine is gone for good never runs again. The UI shows its Home machine, so the user can see why. Changing it is left for later.
- A "Run now" sent while the Home machine is off starts the Run when that Machine next connects, which may be hours later.
- The server holds a run request only for Machines of the same Account.
