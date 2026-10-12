# Each Task's composer draft lives in the UI process

The Main window makes a new composer each time a Task opens, so text typed in one Task was gone after the user clicked another and came back. Attachments went with it. The Quick panel lost its box the same way each time it closed. The user asked for every Task to keep its own draft, with the cursor and the Attachments, until the message goes.

## Decision

**`AppState` keeps the drafts** (`model::draft`): one per Task, plus one for the Quick panel's new Chat before its first question creates the Chat. A draft holds the text, the cursor as a byte offset, and the Attachments' paths. The composer's state saves its draft after every change to any of them and starts from it when the Task opens. A draft with nothing in it is dropped.

**A sent message leaves the draft as soon as it goes.** While the message is on its way, the draft holds only the Attachments added since it went. If the daemon accepts it, the field clears as before. If the daemon refuses it, the Task puts the text and its Attachments back into the draft, ahead of any Attachments added since. A field that is still open holds the message and saves it again over that. So switching Task right after Send can't bring a sent message back, and a refused one is still there when the user returns.

**A Share goes after the draft.** The app still keeps a Share until its Task's composer opens and takes it (ADR 0039). The composer now opens on the draft first, so the Share's text goes after it with a blank line between them, and its files join the Attachments without duplicates. A pasted file was already added to the Attachments (ADR 0035), and it is now saved with the draft.

**The Quick panel's box is a draft too.** Until the first question creates the Chat, it is the new Chat's draft, so the next panel opens with it. After that it is the Chat's draft, which the Main window's composer finds when the Chat pops out. Both run in one process (ADR 0020), so they share the same drafts.

## Considered options

- **Keeping drafts in the daemon.** Drafts would survive the app restarting, and the Mac app could share the store later. But that needs a new request and a table, a write on every keystroke, and a draft is the UI's business (ADR 0039 says the same about Shares). It can come later without changing how the composers use drafts.
- **Keeping each Task's composer alive while the Task is closed.** That keeps undo history too, but it also keeps the Task's subscriptions and the text field running for every Task the user ever opened.
- **Saving only when the composer closes.** It does less work, but each composer would need a release hook, and a Chat popped out of a Quick panel that is still open would open on a stale draft. A save is a map insert, cheap enough to do on every change.

## Consequences

- Drafts last as long as the app runs. Quitting it, or a crash, drops them.
- When the Main window and the Quick panel show the same Chat at the same time, each saves its own field, and whichever changed last wins. Neither updates the other's field while both are open.
- A refused message comes back with the cursor at its end, not where it was, since the Task keeps only what it sent.
- A Task's draft goes when the Task list says the Task was deleted, or no longer lists it after a reconnect. An archived Task keeps its draft, since it can come back.
- The daemon and its protocol don't change.

Update (ADR 0063): The macOS app is the GPUI app, so its composer drafts live in the same UI process code.
