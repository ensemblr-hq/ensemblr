# The daemon keeps its own copy of every Task's history

As the stream-json events for a Task come in, the daemon writes each one to its own SQLite database, which has full-text search. The UIs read history, scrollback and search results from there and nowhere else. Claude Code still writes its own transcript JSONL under `~/.claude/projects/`, but the only thing we use it for is `--resume`.

The obvious alternative was to treat Claude Code's JSONL as the record and keep only metadata ourselves. We didn't, because that format isn't documented and it changes between CLI releases, and we'd have needed our own search index anyway. Storing history twice costs disk space. In return, the UI depends on a format we control, and opening or searching a Task never involves parsing files that belong to someone else.
