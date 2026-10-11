# Subagents are recorded under their call and keep their Task at work

When Claude started Subagents, a Task showed one `Agent` tool call and, later, its result. Nothing from inside a Subagent reached the history, and a Subagent can work for minutes, so the Task looked stuck or idle (THE-272). The daemon was dropping what the Subagents said: a recording against Claude Code 2.1.296 (`concierge-claude/tests/fixtures/subagents.jsonl`) shows that their tool calls, results and final text arrive with `parent_tool_use_id` set to the `Agent` call even without `--forward-subagent-text`, and `events.rs` threw away every message that had one.

The same recording shows how Subagents run now. Every `Agent` call starts its Subagent in the background, so the call's result arrives at once and only says "Async agent launched", with `tool_use_result.status` set to `async_launched` and a note that it must not be shown. A `system` message with subtype `task_started` gives the Subagent an id (`task_id`) and names its call (`tool_use_id`). Claude's turn usually ends while the Subagents still run. When one ends, a `task_notification` gives its status (`completed` or `stopped`) and a `summary`, which is its final answer when it completed and only its description when it was stopped. Claude Code then starts a turn by itself, with no message from the user, to hand Claude the answer. The control request `stop_task` with a `task_id` stops one Subagent, and an interrupt stops them all.

## Decision

**`claude` starts with `--forward-subagent-text` when it has the flag.** The flag sends a Subagent's text and thinking along with its tool calls. `Cli` reads which optional flags a binary has from one `--help` and keeps the answer per build, as it did for `--chrome` (ADR 0022), so a `claude` without the flag still starts.

**Only `concierge-claude` reads the protocol.** `task_started` and `task_notification` become `Event::Background`, with the id, the call, whether the work is a Subagent (`task_type` `local_agent`) and how it ended. A message of either kind without a call stays an ordinary `System` message. `UserMessage::launched_in_background` says whether a result only reports the launch, `starts_subagent` names the tool (`Agent` in calls, `Task` in `init` and in older releases), and `Session::stop_background` sends `stop_task`.

**History keeps a Subagent's work under the call that started it.** `TaskActivity::Message`, `ToolCalled` and `ToolFinished` gain `subagent`, the `Agent` call the Subagent's message, call or result belongs to. The stored JSON leaves the field out for Claude's own events, and events written before this change read as Claude's. Clients get the link as `Entry::subagent`. A Subagent's thinking stays out of history like Claude's, and its text and tool output go into search like Claude's. A Subagent started by another Subagent has its own call as the link, and that call is linked to the outer Subagent.

**A Subagent's answer is its call's result.** The daemon doesn't record a result that only reports the launch. When the notification arrives, a completed Subagent's call gets `ToolFinished` with the summary as its output, and a failed one gets the summary, or a line saying it failed without a reason, with `failed` set. A stopped Subagent's call gets no result, which clients show as stopped, the way they show any call whose turn ended without one. A Subagent that ran in the foreground ends with its call's own result, as before.

**The daemon follows which Subagents run, and the Task works while any does.** A Subagent runs from its `Agent` call until its result or its notification, and its id comes from `task_started`. `TaskState::subagents` lists the calls running when a client subscribes, and `Update::SubagentsChanged` gives the new list whenever one starts or ends. The daemon sends it before a new call's entry and after a finished call's result, so a client never sees a running Subagent's card without its state. The Task's status stays `Working` while any Subagent runs, after Claude's turn too, so the sidebar's indicator, a restart that waits for working Tasks (ADR 0025) and every other client follow it. A `claude` that is out of date keeps running until its Subagents finish: a restart for another model waits for them, and so does a restart before the next message for changed settings, since that only happens when nothing works.

**Stop stops the Subagents.** Interrupting a Task first sends `stop_task` for every running Subagent with an id, then interrupts the turn if one runs. If any Subagent hasn't ended five seconds later (`WIND_DOWN`), the daemon terminates `claude` as ADR 0046 does for a turn that won't end, and the turn ends as interrupted. When `claude` stops or exits for any reason, its Subagents end with it, without results.

**The Linux Task view shows each Subagent as a card.** Each card shows the description, the Subagent type, a spinner while it runs, then done, failed or stopped, how long it ran and how many tools it called. It stays in view when a finished turn folds its work, and Subagents started together stack as one group. A card starts collapsed. Opening it shows the Subagent's text and tool calls indented under it as they arrive, then its answer, without the last message that repeats it. The working row and the header say how many Subagents run. Entries that belong to a Subagent never show as Claude's own, in the Main window or in the Quick panel.

**The terminal client keeps a Subagent's steps on stderr.** `concierge chat` and `attach` print them indented under the call. `concierge chat` waits past a turn that ended while Subagents run and stops after the turn that follows the last of them, so stdout holds Claude's answer to what they found.

## Considered options

- **Working out in each client which Subagents run.** A client could take any `Agent` call without a result as running while the Task works. But the end of Claude's turn marks the turn answered, a call left without a result after an interrupt or a crash would show as running again in the next turn, and both UIs would need the same rules. The daemon already knows, so it says.
- **A new `SubagentEnded` event beside `ToolFinished`.** It could tell stopped from failed in the history. Using the call's own result keeps one call and one result per Subagent, which every client already pairs, and a stopped Subagent reads correctly with no result at all.
- **Recording `task_progress`.** It carries a running count of tool uses and a line on what the Subagent does, but the Subagent's own calls are in the history now, so the count comes from them and doesn't drift from what the card shows.
- **Ending a Subagent when it drops out of `background_tasks_changed`.** That list only holds work in the background, so a Subagent in the foreground would end early. The notification has always come first in the recordings.
- **Ending an Automation's Run when its Subagents finish.** A Run still ends with its Task's first turn, as before (ADR 0047). Waiting for the turn Claude Code starts after the last Subagent would leave a Run open forever when that turn never comes, and the Automation engine follows a Run's work through its Task's status, which stays `Working` while the Subagents run.

## Consequences

- Between the last Subagent's notification and the turn Claude Code starts to report it, the Task is idle for a moment, so its indicator can blink off and on.
- A Subagent whose notification never arrives keeps its Task working until the user stops it or its `claude` exits. Stop always ends it within five seconds.
- ADR 0014 said a Subagent's messages stay out of the Task's history. They no longer do; its file tool calls still make Outputs as that ADR says.
- An older Concierge reading the log on another Machine (ADR 0011) ignores the link and shows a Subagent's steps as Claude's.
- `PROTOCOL_VERSION` is 19. A daemon and a client from either side of the change refuse each other at the handshake.
- An Automation's Run can show as completed while its Task's Subagents still work.
- The Mac app needs its own Subagent cards when it renders history (phase 15).
