# A turn a crash cuts off is recorded in the history, and the Task reads idle

The history doesn't record where a turn ends. The daemon tells subscribers with `Update::TurnFinished`, and the app drew "The turn failed: …" itself when that update said so. The phase 12 crash-recovery run (THE-247) found two cases where the history then leaves out how a turn ended (THE-290). When a Task's `claude` is killed mid-turn, the daemon marks the Task failed, but its history keeps the Bash call with no result and nothing about the failure. A reopened Task shows a call that never finished. When the daemon itself is killed mid-turn, the store holds the turn up to its last tool call, and the failed status lived only in memory. After the restart the Task reads idle and its history doesn't say the turn was cut off. Claude Code's own session is fine in both cases. The next message resumes it, and Claude reports the interrupted work as unfinished. Only Concierge's record is missing.

## Decision

**A failed turn leaves a notice in the history.** When a turn ends as `TurnOutcome::Failed`, the Task's actor records a `TaskActivity::Notice` saying "The turn failed: <reason>" before it sends `TurnFinished`. The app no longer adds its own notice when the last item in the history already says the same thing, so a live viewer sees it once, and a Task read later still has it.

**A `claude` that exits closes the calls it left open.** The actor follows the tool calls it records and their results. When `claude` exits without being asked to, every call still open gets a `ToolFinished` with `failed: true` and the exit's description as its output, such as "Claude was stopped by a signal." That includes Subagent calls and the calls Subagents made. A `claude` the daemon stops on purpose (an interrupt, an archive, a daemon shutting down cleanly) leaves its open calls as they are, and they read as stopped, as they did before.

**While a Task is at work, the store holds a mark saying so.** The actor keeps the key `at-work:<task>` in the store's meta while the Task's status is busy (working, or waiting for an approval or an answer). Its value is the history clock's reading at the last event before the work began. The actor clears it when the status leaves busy, and on a Stop it clears it before it answers, so a daemon that shuts down cleanly leaves no mark.

**A starting daemon records the turns it finds marked.** When the store opens, after the unfinished Runs are marked interrupted (ADR 0047), the daemon looks for the mark on each Task. For a marked Task it reads the history back to the mark, gives each call made since then that has no result a failed `ToolFinished` saying "The Concierge daemon stopped before this call finished.", and adds the notice "The turn was cut off: the Concierge daemon stopped while Claude worked on it." The mark is removed in the same transaction as those events, so this happens once and starting again changes nothing.

**The Task reads idle afterwards.** Its status says what runs in it now, and nothing does. The next message resumes the Claude Code session as usual. What happened to the last turn is history, and the history now says it (ADR 0007).

## Considered options

- **A new `TurnEnded { outcome }` activity kind, recorded at the end of every turn.** The app could then rebuild how each turn ended from the history, where today it only knows for turns that ended while it watched. It touches the event codec, `EntryKind` in the protocol, the app's turn counting and the CLI, and it records an event for every turn that went well. On its own it also can't tell a crash from a clean stop: a turn without a `TurnEnded` might still be running when the daemon starts. The notice and the closed calls say what happened with kinds the history already has. `TurnEnded` stays open as a later improvement.
- **Persist the Task's status, so a Task a crash cut off reads failed after the restart.** That adds a second record of the Task outside the event log, and it would say something untrue: nothing has failed now, and the next message works.
- **Find cut-off turns from the history alone, with no mark.** A turn the user stopped and a turn a crash cut off look the same in the history, and a turn cut off while Claude was still writing leaves no open call to find.

## Consequences

- The mark lives in the store's meta, which is machine-local (ADR 0011). It never syncs, so only the Machine whose daemon died records the cut-off turn. Other Machines see the events once they sync (ADR 0065).
- Finding the open calls reads at most 20 pages of 500 events back from the newest. A call older than that stays without a result, and the app draws it as stopped.
- A mark that can't be read sends the search back the full 20 pages.
- A mark left by a crash on a Task that is later deleted stays as one unused meta row. The daemon only looks at Tasks that exist.
- A turn the user interrupted still keeps no stored notice. The app says "Stopped." while it watches, and a Task read later doesn't. That can change with `TurnEnded`.
- `concierge chat` prints the stored notice and no longer prints a line of its own for the same failure.
- `PROTOCOL_VERSION` doesn't change. No event kind or wire type is new.
