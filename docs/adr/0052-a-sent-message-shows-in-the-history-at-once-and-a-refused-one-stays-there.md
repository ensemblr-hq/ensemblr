# A sent message shows in the history at once, and a refused one stays there

The Linux UI showed the user's message only when the daemon sent back its stored copy, one round trip after Send, and longer when Attachments had to be copied first. The row that says Claude is at work appeared as soon as Send was pressed, so for that moment "Sending" or "Thinking" sat under the previous turn and the message popped in above it (THE-271). The Composer held the text until the daemon accepted it, and a refused message went back into the Task's draft (ADR 0043).

**The Task view adds the message to the end of the history the moment it goes.** The timeline keeps it as a pending message: its text, its Attachments and when it went. Its row is drawn as the daemon's copy will be and sits where the copy will be, right after the history and ahead of any refused messages, so when the copy arrives it takes the row's place and nothing on screen moves. The answer Claude is writing streams in under a message on its way, which is where it lands once the copy is in. The row that says Claude is at work comes after the pending message, from Send until Claude starts on it, and reads "Sending" until the daemon has the message.

**A copy is recognised by what it says.** The daemon's copy has the same text, trimmed, and the same number of Attachments (its files are copies in the Scratch), and it is written no earlier than the message first went. Retry keeps that time, since the copy may be one the daemon wrote for an earlier try whose answer the connection lost. A Task view sends one message at a time, so that is enough. A copy that arrives after a refusal takes the refused message away too, since a broken connection can report a failure for a message the daemon already wrote. When the history is read again after a reconnect, pending messages stay unless the fresh read has their copy.

**The Composer clears at Send.** The message is in the history already, and leaving it in the field would show it twice. The draft keeps whatever the user types next, also while the message is on its way.

**A refused message stays at the end of the history.** It says why, with Retry and Edit under it. Retry sends it again. Edit takes it out of the history and back into the Composer, after what the field holds, the way a Share goes in (ADR 0039). When the Task view closes, a refused message goes back into the Task's draft, so switching Task doesn't lose it, and so does one whose refusal arrives after the view closed.

**Whichever way a refused message comes back, it goes through the Task's draft.** It lands after what the draft holds, with its Attachments, and the app tells any Composer open on the Task, which takes the draft up again. So a Composer opened again before a late refusal arrived shows the message, and its next save keeps it. Edit refuses, saying why, when the Composer couldn't hold the message's Attachments along with its own, rather than drop some.

**The Quick panel keeps ADR 0043's behaviour.** It shows the question on its own, above the answer, and has no history to put a pending row in. Its box holds the question until the daemon accepts it, and a refused question goes back into the Chat's draft at once.

## Considered options

- **Holding the working row back until the copy arrives.** The rows would stop jumping, but the user would see nothing for the whole round trip, and the message would still pop in late.
- **A token on `send_message` that the daemon echoes on the stored entry.** It would match a copy exactly, but it changes the protocol, the store and the FFI for something only the UI needs. With one message on its way per Task view, the text, the number of Attachments and the time are enough.
- **Keeping refused messages in `AppState` beside the drafts**, so they stay in the history across Task switches. That is a second store per Task. Putting a refused message back into the draft when its Task closes keeps ADR 0043's promise with what is there already.

## Consequences

- ADR 0043's rule that the field clears once the daemon accepts the message, and that a refused one goes back into the draft, now holds for the Quick panel only. In the Main window the field clears at Send and a refused message waits in the history.
- A refused message that goes back into the draft lands after what the user typed since, with the cursor at its end. Before, a draft that held text kept it and dropped the refused message.
- A refused message stays below the messages sent after it, at the end of the history, since nothing has answered it yet. Retry sends it after them, and its row moves up to where its copy will be.
- A message that comes back into a draft by itself, when its Task closes or its refusal comes late, can bring more Attachments than the 20 a message takes. The Composer keeps the first 20 and says it turned the rest away, as it does for a Share. Only Edit, which the user chooses, refuses instead.
- If another client sends the same words just after the user, its copy can take the user's pending row. The user's own copy then arrives as an ordinary entry, so both messages show, each once.
- The daemon and the wire protocol don't change.
