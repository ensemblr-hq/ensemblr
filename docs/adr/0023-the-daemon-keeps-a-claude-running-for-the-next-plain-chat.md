# The daemon keeps one `claude` running for the next plain Chat

ADR 0001 planned to start a spare `claude` ahead of time and hand it to the next Task, and phase 2 built `WarmSpare` for that. ADR 0014 then put the Task's Scratch path into every `claude`'s arguments and system prompt, so a spare only fits the Task whose Scratch it was started with. Until now the daemon used no spare, and every Chat started its `claude` with its first message. On the development machine that cost about 2.1 seconds of the 5.6 seconds between sending a message and the first streamed text (see `docs/measurements/phase-08-quick-panel-latency.md`).

The daemon now keeps one reservation for the next plain Chat. A plain Chat is a Task at Full access with no Project, no Folders and no Grants, which is what the Main window's "New Chat" and the Quick panel create. The reservation is:

- a Task id, made ahead of time;
- that Task's Scratch directory, made ahead of time;
- a `claude` already running with exactly the `SpawnSettings` a plain Chat with that id and Scratch gets. `launch::plain_chat_settings` builds them with the same function `launch` uses for every Task, so the two can't drift apart.

  Update (ADR 0036): those settings include a system prompt that names the Task's Approval mode, so the spare is started for the mode a new Chat starts in and replaced when that mode changes.

Nothing is written to the event log until a Chat takes the reservation. An unused reservation never appears in the Task list or the history.

`Registry::create` offers the requested Task to the reservation first. The Chat takes it when all of these hold, and otherwise starts its own `claude` as before:

1. The requested Task is a plain Chat.
2. The settings that Task would launch with, using the reserved id and Scratch, equal the settings the spare was started with.
3. The spare is still running, is younger than its maximum age, and was started from the `claude` binary the daemon runs now.
4. The daemon isn't stopping, and the reservation isn't being replaced at that moment. A Chat never waits for a `claude` to start; it starts its own.

A Chat that takes the reservation gets the reserved Task id and Scratch, and its Claude Code session is the spare's. `claude` picks that id when it starts (`WarmSpare` has always worked that way), so the Task's `Created` event records the spare's session id. A later `--resume` after a daemon restart uses the same id, as for any Task. The Task's actor starts with the running session in place of the one its first message would start. A new reservation is prepared in the background right away.

A reservation is replaced, and its `claude` and Scratch removed, when its `claude` has exited, when it is older than 4 hours by the wall clock or the monotonic one, whichever says more, when the machine slept since it started (the wall clock moved more than a minute further than the monotonic one, which stops during a suspend), or when the `claude` binary changed on disk (the file's real path, size or modification time, as `Cli::build` reads them). The daemon checks every 10 seconds. The age is 4 hours, not less, because every replacement starts the user's MCP servers and runs their `SessionStart` hooks again, with whatever those do; at 30 minutes that was 48 times a day with nobody using Concierge. A suspend is different: the connections and MCP servers the spare held across it may be dead or stale, so the next check starts a fresh one. The login shell's environment is read once when the daemon starts (ADR 0013), so it can't change under a running spare. A daemon restart kills the spare and starts a fresh one with the new environment. When the daemon stops, it kills the spare and deletes its Scratch. A daemon that died instead leaves an empty Scratch no Task owns; the next start removes those.

A Chat that took the spare and then got no message within 5 minutes lets go of its `claude`. The first message starts another one the old way. Without that, every "New Chat" click would leave an idle process behind until the daemon stopped.

Update (ADR 0168): every Task's `claude` now stops the same way once the Task has nothing to do, at once after a Run's turn and after 10 minutes in a Chat. A Chat that took the spare keeps these 5 minutes until its first turn.

`CONCIERGE_WARM_SPARE=0` (or `off`, `false`, `no`) turns the spare off. `Config` has the same switch, off by default, so library users and tests only get a spare when they ask for one.

## Considered options

- **Make the system prompt independent of the Task, so any spare fits any Chat.** The prompt names the Scratch so that files Claude makes land where the daemon scans for Outputs (ADR 0014). Telling Claude its Scratch in the first user message instead would put daemon text into the Task's history and change the prompt of every Chat. Pointing every Chat at one shared directory would mix their Outputs.
- **Start the spare as a resumed session of a new Task.** The working directory, the added directories and the system prompt are fixed when `claude` starts, and `--resume` doesn't change them.
- **Keep a spare for other Access levels and for Cowork tasks.** Their settings depend on the Folders, the Project, the Grants and a per-Task sandbox. One idle `claude` per combination isn't worth it. A Chat at a lower level starts its own, as it did.
- **Write the Task to the log when the reservation is made.** Every start of the daemon and every replacement would then add an empty Task to the history and to the Task list of every client.

## Consequences

- One idle `claude` costs memory: about 290 MB resident on the development machine (Claude Code 2.1.292), measured 2026-10-09 a few seconds after the start. Whatever MCP servers and `SessionStart` hooks the user's Claude Code setup starts run when the spare starts, not when the Chat's first message arrives, and run again at each replacement.
- The spare uses no model tokens while it waits. Claude Code emits nothing but hook and command notices until the first message.
- The reserved Task id is a UUIDv7 made up to 4 hours before the Task exists. Nothing orders Tasks by id; the Task list sorts by the history's clock.
- Chats and Automation Runs that aren't plain start their `claude` with their first message, as before. A Run that is a plain Chat doesn't use the spare, because `Registry::create` is the only caller.
- A spare is stopped and discarded with its Scratch, so a start that fails after a hand-off (the history can't be written, say) leaves no Task and no process.
- The hand-off saves the CLI's startup, not the model's. The first token still waits for the API.
