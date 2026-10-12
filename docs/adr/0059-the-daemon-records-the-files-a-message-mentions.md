# The daemon records the files a message mentions

THE-277 asks for the file menu (Open, Show in folder, Open with…, Copy path) on every file a Task shows, including files the user mentioned with "@". The composer inserts a mention as plain text (ADR 0026): the path relative to the Task's working directory when it is inside it, the absolute path otherwise, in double quotes when it has whitespace. The message reaches the daemon and its history as that text, so the Task view had nothing to right-click.

## Decision

**The daemon reads the mentions back when the user's message arrives.** `concierge-daemon`'s `files::mentions` is the inverse of `files::search::mention`. A mention starts at the start of the text or after whitespace with "@". It is the quoted text whole, or the word up to the next whitespace. A word that names no file is tried again without the punctuation that ends it, so "@notes.md," finds `notes.md`. An "@" inside a word, as in an email address, mentions nothing. One message keeps at most 32 mentions.

**It keeps only what "@" could have offered.** Each mention is resolved against the Task's working directory as `task::launch` would set it at the Task's current Access level, then its links are resolved. It is kept when it is a regular file that is either one of the Task's Outputs or inside a place the level reaches whole, and `Reach::for_listing` shows it. That is the same test the "@" search applies, so a link in the Scratch that leads to `~/.ssh` is dropped, and so is a file in the home directory mentioned from a Sandboxed Task. Each file is kept once, in the order mentioned, by its absolute path.

**The user's Message records them.** `TaskActivity::Message` in the store and `EntryKind::Message` on the wire get `mentions: Vec<PathBuf>` next to `attachments`. Both leave it out when it is empty and read a record or a daemon without it as none, so the protocol version stays as it is. Claude's messages never have any.

**The Linux UI shows them as file chips.** `Item::Message` carries them, and the user's message shows them after its Attachments that aren't pictures, with the same chip and the same file menu. A mentioned picture is a chip too: the message points at it rather than showing it. A chip whose file is gone since keeps its place and its menu says so.

## Considered options

- **Parsing mentions in the UI.** The UI doesn't know the Task's working directory, which changes with the Access level, and both UIs would need the same parser (ADR 0002, 0003).
- **Having the composer send the files it inserted.** Exact, but a mention typed or pasted by hand, or edited after it was inserted, would be missed or wrong, and the request would carry paths the daemon must check anyway.
- **Resolving mentions when the history is read.** The working directory, the Access level and the files can all change after the message is sent. Recording them once keeps what the user meant at the time.

## Consequences

- A message the daemon hasn't taken yet shows its Attachments but no mention chips. They appear when the daemon's copy replaces it, under the bubble, so the bubble itself doesn't move (ADR 0052).
- A mention of a file the Task couldn't reach when it was sent shows no chip, even if the Task reaches it later.
- A path in quotes that itself contains a double quote can't be read back. The composer writes such a path the same way, so it was never a reliable mention.
- `concierge` on the terminal prints the message text as before and ignores `mentions`.
