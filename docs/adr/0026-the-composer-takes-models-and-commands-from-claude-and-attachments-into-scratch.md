# The composer takes its models and commands from `claude`, and Attachments go into the Scratch

The composer was a bare text field. The user asked for a model picker, slash commands that work, "@" to mention files and Outputs, Attachments and dictation. Dictation has its own ADR (0027). This one covers what the daemon does for the rest, because the UIs only present what the daemon tells them (ADR 0002, ADR 0003).

## Models and slash commands come from Claude Code's handshake

Every `claude` answers the `initialize` control request with the models it can switch to (`value`, `displayName`, `description` and more) and the slash commands and skills it runs (`name`, `description`, `argumentHint`). `concierge-claude` used to throw that answer away. Now `CliSession` keeps it as `SessionOptions`. The `init` message at the start of each turn names the slash commands again, built-ins such as `compact` and `context` among them, which the handshake leaves out; those names are added without a description. A `commands_changed` system message replaces the handshake's list; one without a list leaves the commands as they were. Entries the crate can't read are skipped, a text field that is `null` reads as empty, and nothing fails on a field it doesn't know.

The daemon turns `SessionOptions` into the protocol's `ClaudeOptions`. A Task shows what its own `claude` offers once one has run in this daemon. Until then it shows the latest any `claude` reported. The warm spare (ADR 0023) handshakes when the daemon starts, so the lists are usually known before the first message. Clients get the lists in `TaskState::options` and every later change as `Update::OptionsChanged`. With no `claude` started yet, both lists are empty.

Concierge doesn't keep its own list of models or commands. Claude Code's list changes with its releases, the user's plan and their plugins, and the handshake already has the right one.

## A model is picked per Task

A Task has an optional `Model` (`concierge-core`): empty, too long, starting with `-`, or holding whitespace or control characters are all refused. New Tasks have none and run on Claude Code's default. `Request::SetModel` changes one Task. The store records it as a `ModelChanged` event, the history shows it, and `TaskInfo::model` carries it. Picking `default`, the value Claude Code lists for its own pick, is the same as picking none.

A running `claude` gets the control request `set_model` and switches from its next turn. Claude Code 2.1.292 reads its `model` field as an optional, nullable string, where an absent value or `default` means the session's default; the TypeScript Agent SDK's `setModel(undefined)` leaves the field out too. For a `claude` started with `--model`, though, the session's default is the model it started on. So going back to the default doesn't send `set_model` to such a `claude`: it is started again, without the flag, before the next message, and the picker never says Default while another model runs. The same happens to a `claude` that refuses `set_model` or doesn't answer, and to one that finishes starting with `--model` after the user went back to the default. A message sent while a turn still runs on the old model waits in the daemon until that turn ends; then `claude` starts again and the message goes to the new one. An interrupt ends a waiting message with the turn, as it ends the messages `claude` had already taken. If a later switch succeeds, the waiting messages go to the running `claude` at once. Any `claude` started later gets `--model=<model>`, in the `--flag=value` form `command.rs` uses so a value can't turn into a flag. A Task with a model never takes the warm spare, which is started for the default.

## Attachments are copied into the Scratch

`Request::SendMessage` takes `attachments`: absolute paths to regular files, at most 20 per message and 50 MB each. The daemon opens each file once, without waiting on a FIFO, checks through that handle that it is a regular file within the limit, and copies from the same handle, never more than 50 MB. It checks all of them before copying any, then copies each into `attachments/` in the Task's Scratch under its own name, numbered (`report-2.pdf`) when the name is taken. Every Access level reaches the Scratch, so Claude can read the copies at Sandboxed too, without the user attaching a Folder or raising the level. A file that can't be copied fails the request with a message for the user, and nothing is sent; copies already made are removed, and so are the copies of a message whose Task stopped before it took the message.

Copying happens on a blocking thread, off the connection's read loop, before the message reaches the Task. Later requests on the same connection for the same Task wait until the message is queued, so a Task still gets them in the order they arrived; requests for other Tasks don't wait for the copy. Stopping or archiving the Task doesn't wait either: it stops the messages on that connection that haven't reached the Task yet, their copies are removed, and each fails saying it wasn't sent. A Project's Folder change isn't ordered with its Tasks' messages: it reaches them as soon as it arrives, so it can overtake a message whose Attachments are still being copied.

The daemon runs outside the sandbox, and the Scratch is the sandbox's to write, so the daemon never follows a link there. `Reach` protects `attachments/` like the Scratch's `.claude` and `.mcp.json` (ADR 0018): the daemon makes it before the sandbox starts, replacing a link left in its place, and the sandbox shows it read-only, so a sandbox can neither write into it nor swap it for a link. The daemon also opens the Scratch and `attachments/` without following a link and makes each copy relative to that directory, with `O_CREAT|O_EXCL|O_NOFOLLOW`. A Scratch or `attachments/` that isn't a real directory fails the request, and nothing is written. The same goes for the files the user attaches: one picked inside any Task's Scratch is opened from the Scratches directory one name at a time without following a link, so a link a Task planted there can't make the daemon copy a file the Task can't reach. Anywhere else links are followed, but a file reached through one is copied only if it isn't one Concierge keeps out of every Task's reach. A link counts only where a Task could have made it, in a directory the user can write; one elsewhere, such as macOS's `/tmp` in `/`, is the system's. Past a link that counts, the file's real path, read from the open file, must still name it, and inside the home directory, the daemon's data directory or its socket's directory it must be one Home access shows. A file the user picks by its own path attaches whatever it is. Nothing in `/proc`, or reached through it as `/dev/fd` is, is attached.

Claude gets the user's text and then a note listing where the copies are. The history keeps the user's text and the list of copies, not the note, so the UI can show the Attachments as chips.

The Outputs scan (ADR 0014) leaves `attachments/` at the top of the Scratch out. An Attachment is the user's file, not something the Task made.

## "@" searches what the Task reaches

`Request::FindFiles` lists files whose path matches what the user typed after "@". Where to look comes from `concierge-sandbox`'s `Reach`, the one description of what a level reaches:

- `Reach::roots` names the places a level reaches whole: the Scratch, the Project directory, the Folders from Folder access, and the home directory from Home access.
- `Reach::for_listing` and `Reach::shows` say which paths in them the level shows. At Full access, which has no sandbox, the list follows what Home access shows, so secrets, the daemon's own files and other Tasks' Scratch never appear in it.

The walk runs on a blocking thread, breadth first, place by place, and stops after 20,000 entries or 300 ms. It skips hidden entries, symbolic links, what a `.gitignore` on the way ignores, and `node_modules`, `__pycache__` and `target`. The places include the Scratch, which the sandbox writes, so the walk opens each directory from its place's root without following a link on the way (`openat2`, Linux 5.6 and later; older kernels check only the last name) and reads it through that handle: a directory swapped for a link while the walk runs isn't read. It opens each `.gitignore` the same way, without waiting on a FIFO, and reads at most 64 KiB of it, and it reads no more of a directory's entries than the budget has left. Matching is a fuzzy subsequence over the path relative to its place: matches in the file name come first, then tighter matches, then shorter paths. An empty query lists the Task's Outputs, newest first, then the top two levels of each place. Each match carries the text the UI inserts after "@": the path relative to the Task's working directory when it is inside it, the absolute path otherwise, in double quotes when it has whitespace. The daemon caps a request at 50 matches.

## Considered options

- **A list of models in Concierge.** It would go stale with every Claude Code release, and it can't know which models the user's plan allows.
- **Read slash commands from `~/.claude/commands` and the plugins.** That reimplements Claude Code's own lookup, which the handshake already did.
- **Attachments by reference, without a copy.** A file outside the Task's reach would need its Folder attached or a higher Access level. Copying keeps the level as the user chose it.
- **A separate Attachments directory outside the Scratch.** No level would reach it without a new sandbox rule. The Scratch already is reachable everywhere.
- **Search with `ignore`'s parallel walker.** It goes depth first, so a budget could be spent deep in one directory of the home directory before the top of the others. The walk here uses only `ignore`'s `.gitignore` matcher.

## Consequences

- `PROTOCOL_VERSION` is 6. `Response::TaskSubscribed` boxes its state, which grew past Clippy's size limit for the answer enum.
- The store has a new event, `task/model_changed`, and an optional `model` in a Task's record and `attachments` in a message's. Older records read with neither. The fold version is 4, so a database folded the old way is rebuilt on open.
- Attachments count against the Scratch's size. Nothing removes them when the message is old; they go with the Task.
- Below Full access Claude can't write into `attachments/`. At Full access it can, and a file it writes there isn't an Output either.
- A Task whose own `claude` hasn't run shows the options of whichever `claude` reported last. They can differ from what its own will offer, for example when the Task is in a Project with its own plugins.
- Going back to the default after a `claude` started with `--model` costs a restart of `claude` before the next message, with its startup time and the user's `SessionStart` hooks. Switching from the default to a model, or between two models, needs none.
