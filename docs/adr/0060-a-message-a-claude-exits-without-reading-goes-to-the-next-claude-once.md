# A message a `claude` exits without reading goes to the next `claude` once

The daemon writes the user's message to the Task's `claude` as soon as it has it. When that `claude` was already on its way out, as one that ends its turn and exits a moment later, the message sat unread on its stdin. The exit then failed the turn, and the user had to send the message again. A title test written for THE-275 reproduced it every time. Before, the daemon only noticed a `claude` that had exited already, and only at the start of a send.

## Decision

**The daemon keeps the messages `claude` hasn't taken.** ADR 0046 counts a message as taken when Claude Code replays it (`--replay-user-messages`). The actor now keeps the text of each message written since the last replay, in `Turn::unread`, where it kept only their number in `Turn::waiting`. A replay clears the message it echoes, matched by its text, and every message written before it. Messages written after it stay unread, so one written while `claude` still had an earlier one to read isn't counted as read when the earlier one's replay comes. A replay of several messages merged into one turn clears each of them. A replay whose text matches none of them clears them all, as a replay did before. A local slash command's result clears the oldest, as it took one.

**A `claude` that exits with messages unread hands them to the next one.** The daemon starts a `claude` that resumes the session, as after an Access level change, and writes them there first, in order, ahead of anything sent after them. The turn goes on and doesn't fail. It does this only when nothing says Claude started on them:

- no replay of them came, and no turn was under way: a turn's `init` can come before its replay, so a `claude` that died mid-turn fails that turn as before, with whatever was written to it;
- the user didn't interrupt the turn;
- the messages weren't handed on already. If the second `claude` exits without reading them too, the turn fails.

**Before it writes, the daemon checks that `claude` hasn't exited.** A message for a `claude` that has exited isn't written. It waits in `unread` and goes to the next `claude` once the exit is noticed.

## Considered options

- **Failing the turn, as before.** Safe, but the user loses a message they sent to a Task that looked fine.
- **Checking for an exit just before the write, and nothing else.** That narrows the window but doesn't close it: `claude` can exit between the check and its next read. The daemon does it anyway, since it's cheap.
- **Sending again whatever an exit left unanswered.** A `claude` that took the message and then crashed may have saved it to the session, and the next one would answer it twice.

## Consequences

- One case can still answer a message twice: `claude` read it and saved it to the session, then died before it wrote the replay. Claude Code writes the replay as it reads the message, so the window is small. A lost message, the case this fixes, came up far more often.
- `Turn::waiting` in ADR 0046 is now `Turn::unread`. The rule that a replay acknowledges every message written before it still holds; it no longer acknowledges the ones written after it.
- Clients see nothing new: no protocol change, and the Task stays Working while the next `claude` starts.
