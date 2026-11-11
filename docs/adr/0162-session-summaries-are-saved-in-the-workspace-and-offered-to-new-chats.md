# Session summaries are saved in the Workspace and offered to new chats

An agent records what its Session covered with the control tool `set_summary`. Until now the daemon kept that summary in memory for the conversation, and nothing else could read it. A new chat in the same Workspace started without it, so the user had to explain again what an earlier chat did, though that chat's agent had already written it down.

## Decision

**The daemon saves each Session summary as a file in its Workspace.** On every `set_summary` it also writes `.context/summaries/<session id>.md` in the Workspace's worktree, one file per Session, replacing the last. The file starts with the title as a `# ` heading, then the chat tab's name, the Session's id and when it was captured, then the summary. It is written to a temporary name and renamed into place, so a reader sees the old summary or the new one. Saving is best effort: when the Workspace has no live worktree or the write fails, the summary is still kept for the conversation, the daemon logs why, and the tool's answer says it couldn't be saved. When it is saved, the answer carries the file's `path`. `.context/` is git-ignored by the `.gitignore` the daemon writes there when it creates the Workspace.

**The composer offers them to the Workspace's other chats.** `ChatTabRequest::ListSummaries` reads the folder off the async runtime's threads and answers `SavedSummary`s, newest first. A Markdown file someone wrote there by hand is listed too, under its file name. The composer asks when it opens and again when its attach menu opens. The attach menu lists up to eight under Summaries, and an empty chat suggests up to three above its composer under Earlier chats. Neither shows the chat's own Session's summary or one already attached. Attaching one attaches the file as a Workspace path, like any file of the worktree. The protocol is at 18.

## Considered options

- **Keep summaries in the daemon and send their text over the wire.** No file would land in the worktree, but an attachment would need a new kind, and neither the user nor an agent could open the summary as a file. A Workspace path is what attachments, agents and handover already understand.
- **Name the file after the summary's title or the tab's name.** Easier to read in a file list, but both change, and each change would leave the old file behind. The Session's id doesn't change.

## Consequences

- An attached summary is referenced where it is, never copied, so the receiving agent reads the file as it is when it opens it. A later `set_summary` from the summarized Session replaces what it reads.
- `.context/` travels with a handover to another Machine, and archiving keeps it, so the summaries go along. Nothing deletes them while the Workspace lives.
- The list isn't pushed. An empty chat that is already open doesn't see a summary saved after it opened until the user opens its attach menu.
- A `git clean -fdx` deletes `.context/`, and the next save creates `.context/summaries/` again without the `.gitignore`. Plans and attachments have the same gap.
- The daemon's side is `ensemblr-daemon`'s `summaries.rs` and `control/ops/conversation/record.rs`, with tests in `summaries.rs` and `tests/control_conversations.rs`. The app's is `model/chat/summaries.rs`, `state/chat/composer/summaries.rs` and the attach menu in `ui/agent/files/linked.rs`.
