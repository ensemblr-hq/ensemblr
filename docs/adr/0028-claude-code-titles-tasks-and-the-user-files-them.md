# Claude Code titles Tasks, and the user renames, pins and moves them

Partly superseded by ADR 0083. Moving a working Task into a Project no longer stops its turn: the turn finishes where it began, and `claude` starts again in the Project before the next message. Moving out of a Project, or into another one, still stops the turn, and the history now says so. The text below is kept as the record of the earlier decision.

A Task used to take the first line of its first message as its title, and once it had started it couldn't be renamed, pinned, reordered or moved into a Project. The user asked for Claude to title Tasks, and for a right-click menu in the sidebar that renames, pins, reorders and moves them.

## Decision

**Claude Code makes the title.** Claude Code 2.1.292 titles its own sessions from the first prompt with a small model, and it takes a `generate_session_title` control request (`description`, `persist`) that answers with that title. Once a Task's first message is written to its `claude`, the daemon sends the request with the message as the description and `persist: true`. With `persist`, the request joins the title Claude Code is already making for the session rather than asking for a second one, and Claude Code keeps it in the session's transcript, so `claude --resume` lists the session by it too. The request goes to the Task's own `claude`, inside its sandbox, on the user's own login (ADR 0001). Waiting for the answer doesn't hold the session, so the turn streams as usual.

**The first line stands in until then.** The first message still titles the Task from its first line straight away, so the sidebar, a notification and the CLI have a name for it from the start. Claude Code's title replaces it when it arrives. When Claude Code makes none, the first line stays: for a slash command, for a `claude` too old to know the request, for one that exits first, and after 60 seconds without an answer.

**The user's title wins.** `RenameTask` records the title the user chose, on one line and at most 200 characters. A title Claude Code is still making for that Task is dropped, and a Task the user named before its first message never asks for one. A Task asks once for its title, and again only when the `claude` it asked stopped before answering, because the Task moved or changed level, say: then the next `claude` is asked. A daemon that stops in that window forgets the question, and the Task keeps its first line.

**Filing a Task isn't activity.** Renaming, pinning, moving and archiving no longer change a Task's last activity, so the most recently active Task stays the one last worked in and a rename doesn't send a Task to the top of the list. `Event::is_activity` says which events count, and both the projection and the Task's actor go by it.

**Pinned Tasks are ordered by rank.** The store records `TaskEvent::Pinned { rank }` and `TaskEvent::Unpinned`, and the lowest rank comes first. `PinTask { task, before }` puts a Task just above another pinned Task, or below all of them. The daemon gives it the rank halfway between its new neighbours. Only when two neighbours have adjacent ranks does every pinned Task get a new rank, spaced 2^16 apart again. Moving one pinned Task therefore records one event and changes one `TaskInfo`. The registry ranks pins under one lock, so two pins never read the same neighbours.

**A Task can move into a Project, to another one, or out.** `MoveTask` records `TaskEvent::Moved { project }`. Like a change of Access level, the Task's `claude` stops and the next message starts it again in the new place, resuming the same session. The Task gets the new Project's Folders, Instructions and Memory and keeps its own Folders. Claude Code 2.1.292 finds a session by its id from any working directory and keeps writing the transcript where the session started, which we checked by resuming a copied session from another directory. A Task that leaves a Project may therefore have its transcript in that Project's entry under `~/.claude/projects`. Below Full access, the sandbox shows the Task's own transcript in every other Project's entry (`Places::earlier` in `concierge-sandbox`) and nothing else of theirs. Any Task that runs in a Project can write that Project's entry, so a link it planted where another Task's transcript would be is left out rather than followed. Moving into a Project widens what the Task reaches, so it is refused while a Computer use session runs, like every other widening change (ADR 0022).

**The Linux sidebar.** Pinned Tasks get a section of their own above the Projects and show only there. Right-clicking a Task opens Rename, Pin or Unpin, and Move to Project. Rename edits the title in place, and clicking away keeps the new title. A Task row can be dragged onto a pinned Task to take its place (dragged down the list it lands below, otherwise above), onto the Pinned heading to go last, onto a Project or one of its Tasks to move into that Project and show under it unpinned, or onto the Tasks section to leave its Project and be unpinned. The first Task is pinned from its menu: a Pinned section that appeared when a drag started would push the rows under the pointer down.

## Considered options

- **An MCP tool Claude calls to set the title.** It is the most literal way for the agent to title a Task, but it needs another server from the daemon, a socket the sandbox reaches, a sentence in every system prompt and a tool call in every first turn, and Claude can forget to call it. Claude Code makes a title anyway.
- **A separate `claude -p` that makes the title.** Below Full access it would need a sandbox of its own, and it costs a second process and a second model call for something Claude Code already does.
- **No stand-in title.** The sidebar would say "New Task" until the title arrives, and keep saying it whenever Claude Code makes none.
- **One event that holds the order of every pinned Task.** Each reorder would change the `TaskInfo` of every pinned Task. A rank changes one.
- **Moving only into a Project.** The sandbox would need nothing new, but a Task moved into the wrong Project could never leave it.

## Consequences

- `PROTOCOL_VERSION` is 7: `TaskInfo` has `pinned`, and there are `RenameTask`, `PinTask`, `UnpinTask` and `MoveTask`.
- Migration 4 adds `tasks.pinned`. Fold version 5 rebuilds the projections, because a title no longer counts as activity.
- The title request's shape comes from Claude Code 2.1.292's handler. `just test-live-claude` sends it to the installed `claude`. A Claude Code that drops the request leaves Tasks with their first-line titles and nothing else breaks.
- An archived Task keeps its rank and comes back pinned.
- The Mac app (phase 15) can show the same sidebar through the same requests.

Update (ADR 0063): The Mac app is this same GPUI app, so what this ADR left for the Mac app needs no work of its own.
