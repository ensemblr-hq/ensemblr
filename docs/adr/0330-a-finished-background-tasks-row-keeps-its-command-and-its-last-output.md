# A finished background task's row keeps its command and its last output

Ensemblr only. Amends [ADR 0210](0210-background-work-and-the-goal-are-live-session-state-the-daemon-holds-and-stop-ends-the-turn-only.md), which reads a task's output only while the user looks at it and keeps none of it. PS-535.

When a background task ended, the timeline got one line that couldn't be opened. It held the task's name and the Harness's report, and the report mostly repeated the name: Claude Code sends a sentence with the name in it, the Codex driver sent the command back, and the Muse Code driver sent the task's whole output. The output itself was gone soon after. Codex's driver drops it after 30 seconds, and every Harness forgets it when its process ends.

## Decision

**The Ended entry keeps what the row needs.** `BackgroundPhase::Ended` gets an optional `kept`: the command when it is known, the exit code when the Harness reports one, how long the task ran when its start is known, and the end of its output. The output is at most 8 KiB of plain text, half of what a tool call may keep, and the command is cut at 4 KiB. The name is cut there too, in the Started entry as well. The Workspace's secrets are masked in the name, the command, the report and the output, and so is the end of one that an output starts with because the Harness cut it there.

**The daemon reads the output once more when a task ends, and the entry waits for that read.** An entry is never changed once written, so the output has to be there when it is recorded. The read runs beside the Session's actor and gets 5 seconds, as any output read does. If it fails, times out or is cut short because the Session or the daemon stops, the entry is recorded without output. A stopping daemon ends each Session's actor in the actor's own code, whatever it was doing, so an end it holds is recorded first. An end that waits counts as work, so an update doesn't restart the daemon under it. Codex and Muse Code need no read: their drivers send the output along with the end.

**Each driver reports only what its Harness adds.** For a command or a Monitor, the Claude Code driver takes the exit code out of the sentence and drops the words that repeat the name and the outcome. Any other task's report is its own words, so it stays whole. The Codex driver sends the exit code and the run time Codex gives, and no report. The Muse Code driver sends the output as output and the reason Muse Code gives as the report. The daemon drops a report that only repeats the name or the command.

**The row opens like a tool call.** `BackgroundEnd` is an entry of the shared timeline and uses the tool call's frame, so it lines up with the calls around it and takes the same click, keys and focus ring. Concierge has no row for background commands and doesn't use it.

The registry of running work stays live state, as ADR 0210 has it. The strip over the composer, its list and Stop are unchanged.

## Considered options

- **Record the end at once and the output as a second entry.** The row would show sooner, but it would change height when the second entry came, and a stop between the two would leave an end that never says why it has no output.
- **Read the output when the user opens the row.** That stores nothing. A Codex row would have nothing to show after 30 seconds, and no row would after a restart.
- **Keep as much as a tool call, 16 KiB.** The Harnesses' own tails stop at 8 KiB, so Claude Code and Codex couldn't fill it.

## Consequences

- An end can show up to 5 seconds late when Claude Code doesn't answer, and what the agent says meanwhile comes before it.
- Claude Code gives output from 2.1.332 on, and only for shell commands and monitors. Older versions and other kinds of task get the row without output, and it says that none was kept.
- Claude Code reads the output of a task whose file is gone as empty. Such a row says that the task printed nothing.
- Codex lists a terminal only after the turn that started it, so the daemon doesn't know when it started. The row shows the time Codex reports, or none.
- Entries recorded before this have no `kept`. Their rows open too, and the closed line keeps its old words.
- The entry's new field is optional, so an older daemon reads the log without it after a rollback. Ensemblr's protocol version goes to 108, as ADR 0174 asks when a message carries a changed type.
