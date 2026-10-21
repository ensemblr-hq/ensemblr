# An Automation runs on every Machine or on the Machines picked, and each of them fires its Trigger

Partly supersedes ADR 0078, which gave each Automation one Home machine: the Machine it was made on, and the only one that fired its Trigger. Someone with several Machines wants some Automations on each of them, such as clearing out each Machine's Downloads folder, and others on two Machines out of three. An Automation now has Run machines instead of a Home machine.

## Decision

**An Automation runs on every Machine of the Account, or only on the Machines the user picked.** Every Machine includes the ones that sign in later. A pick names at least one Machine. A new Automation runs on the Machine it was made on, as before, and an edit on another Machine keeps the Run machines unless it picks others. Any Machine can change them, in the editor's Settings tab or with `concierge automation edit --machine` and `--every-machine`.

**Each Run machine fires the Trigger on its own.** A schedule on two Machines starts two Runs, and each Machine keeps its own checkpoint. A schedule that another Machine turns on, picks this Machine for, or rewrites counts from then on this Machine too, as a save here does, so it doesn't catch up on what it matched meanwhile (ADR 0034). A Machine forgets the checkpoint of a schedule it stops following, and at start reads its Automations before it syncs anything, so that holds when the change arrives while it is stopped. A Trigger that fires while this Machine's own previous Run is at work starts nothing; another Machine's Run doesn't hold it. A watched Folder is a path, so a Run machine that doesn't have that path shows it as the Trigger's problem. An edit keeps the Folders it doesn't change as they are, so a Machine without them can still rename the Automation or pick its Machines. Each Run machine serves the webhook on its own loopback, with the same secret. `concierge run` starts a Run on a Run machine and is refused on any other.

**"Run now" on a Run machine starts the Run there. On any other Machine it asks each Run machine through `/v1/runs`, one request per Machine.** The server's API is unchanged: a request still names one Machine. Before it asks, the daemon catches its log up with the server, so an Automation saved a moment ago reaches the server before the requests do. A Run machine that gets a request for an Automation it doesn't have, or doesn't run, catches its log up before it tries, and drops the request only when the Automation still isn't its to run; if the log couldn't catch up, the request waits for the next delivery. It tries once, so a request never records two Runs. That covers "Run now" straight after picking another Machine. The server takes a Machine's push socket in before it answers the upgrade, so a Machine that asks for its waiting requests once the socket opens can't miss one made in between; before, a request in that gap waited for the next reconnect.

**The log writes `home_machine` beside the new `machines`.** A Concierge from before this ADR reads `home_machine` alone, so it is still written: the first Machine picked, or the nil id for every Machine. An event without `machines`, saved before this ADR, runs on its `home_machine` alone.

## Considered options

- **Keep the Home machine and add a switch for every Machine.** It can't say "these two Machines".
- **"Run now" from another Machine asks only the first Run machine.** A Trigger fires on each Run machine, and "Run now" should start what the Trigger would.
- **Let the server pick the Machine for each Run.** ADR 0078 turned this down because it needs a liveness rule and moves Runs between Machines without the user choosing. That still holds.

## Consequences

- An Automation on two Machines does its work twice. That is what the user asked for, but an Automation that writes to one shared place, such as a Project's Memory, belongs on one Machine.
- A Machine still on an older Concierge runs an Automation only when it is the first Machine picked, and never one on every Machine, until it is updated. When it saves the Automation again, it drops `machines`: a pick of several Machines shrinks to the first, and an Automation on every Machine stays on every Machine, as the nil id says.
- A Machine that signs out of the Account stays among the Machines picked, and the editor lists it so the user can switch it off.
- The daemon and its clients speak protocol 35.
