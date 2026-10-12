# A turn's work row shows a failure only when it changed the turn

ADR 0031 has the work row count the tool calls that failed: "Worked for 1m 23s · 6 tool calls · 1 failed", with the count in red. Claude often calls a tool that fails, then retries or takes another way, and the turn still does what the user asked. THE-278 found the count in red after a turn that opened example.com in a Guest window exactly as asked, which made it look as if something went wrong. A call the user refused counted as failed too, since Claude Code reports both with `is_error`.

## Decision

**A tool result says whether the call was refused.** `EntryKind::ToolResult`, and `TaskActivity::ToolFinished` in the store, get `refused` next to `failed`. A refused call is still `failed`, so a client that doesn't read `refused` shows it as before, and a record or a daemon from before the field reads as not refused. A call is refused when it never ran:

- The user refused it in answer to its permission request, or the daemon did because its Connector is Off (ADR 0056). The Task's actor remembers the call each refusal named, from the request's `tool_use_id`, and marks that call's result refused when it comes. Claude Code tells Claude whatever the refusal said, so nothing in the result itself says who refused it.
- Claude Code refused it under a permission rule, such as the deny rules a Task's Access level sets from `Reach`, or because nobody granted it. `concierge-claude` recognises these by the words Claude Code 2.1.296 writes: "Permission to use <tool> has been denied", or "Permission to use <tool> with … has been denied", and "Claude requested permissions to use <tool>, but you haven't granted it yet." The tool must be named the way Claude Code names its own tools (`Bash`) or an MCP server's (`mcp__server__tool`), so an MCP tool's own error, such as "Permission to use this API was denied", still reads as a failure.

A command the OS sandbox stopped partway, such as a write to a read-only path, ran and failed. It reads as a failure.

**The work row shows a failure only when it changed the turn.** It shows one in red, with a one-line reason, when the turn ended in an error (`TurnOutcome::Failed`, which the daemon sends for `is_error` and the error subtypes), or when Claude's last tool call failed and Claude said nothing after it. The reason is the turn's error message, or "Bash failed: " and the first line of the call's output, cut at 120 characters. Otherwise the row reads "Worked for 47s · 18 tool calls" and nothing more: Claude's answer explains any failure that mattered. A turn the user stopped shows no failure, and a refused call is never one. When the row shows why the turn failed, the "The turn failed: …" notice after it goes, so the reason shows once. A turn that failed without calling a tool has no work row and keeps its notice.

**Failed calls stay in the opened work, marked quietly.** A failed call's mark is the cross in the muted text color, and a refused one's is the ban sign, also muted. Each still opens to show its input and its error. Red is for the work row's failure and for a Subagent that failed.

**A Subagent card follows its own result.** A Subagent that got past a failed call of its own is done. One whose call was refused shows as stopped, and its opened card labels the refusal "Refused".

**The daemon names the limits it hit.** A turn that ends in `error_max_turns` or `error_max_budget_usd` with no text of its own fails with "Claude took as many steps as it may." or "Claude reached its spending limit." instead of "Claude's turn ended in an error."

## Considered options

- **Keeping the count, in the muted color.** Quieter, but the number still says something went wrong after most turns that went fine, and it counts refusals the user chose.
- **Telling refusals from failures by text alone.** The refusal the user writes in a client can say anything, and the standard one is Concierge's own words. The daemon answered the request, so it knows.
- **Recording how each turn ended in the store.** The work row could then show an old turn's failure after the history is read again. It needs a new kind of event in the replicated log and a new kind of entry, for something the Task view shows as the turn ends. After a reread, a turn's failure is gone, as its "The turn failed" notice was before.

## Consequences

- ADR 0031's "· 1 failed" is gone from the work row. The rest of ADR 0031 holds.
- A turn that failed shows its failure only until the history is read again, as after a reconnect or on opening the Task anew. After that only the history itself can show one: Claude's last tool call failed and Claude said nothing after it. A Task that is Failed doesn't mark its last turn failed, because the daemon also fails a Task whose `claude` ended between turns, after a turn that went fine.
- A refusal from Claude Code in other words than 2.1.296's reads as a failure until `concierge-claude` learns them. It can show in red only when it was Claude's last call and Claude said nothing after.
- `concierge` on the terminal prints a refused call with its own quiet mark and the word "refused", not as failed.
