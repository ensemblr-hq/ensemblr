# A Folder can be read only, and the stricter of its Project's and its Task's setting wins

Every attached Folder was writable: Folder access and the levels above it read and write a Task's Folders (ADR 0004). Sometimes the user wants Claude to look at a Folder and never change it, such as reference material, a photo library or a repository to read (THE-309).

## Decision

**A Folder is Read and write or Read only.** `FolderMode` in `concierge-core` says which. Every Folder starts read and write, and so does every Folder recorded before this change. A Folder is still only a path. The mode belongs to whatever names it: the Project, the Task and an Automation's definition each keep a list of their read-only Folders beside their Folders.

**The stricter setting wins.** A Project sets the mode of each of its Folders for all its Tasks. A Task sets it for its own Folders and for its Project's, for itself alone. So a Task can make a Project Folder read only, but it can't make one the Project keeps read only writable, and the daemon refuses that request. An Automation's definition does the same for each Run's Task. A Task's mark stays when its Folder is detached, so detaching a Folder the Project also has never makes it writable. Attaching the Folder again sets its mode afresh.

**The log carries the mode.** `FolderAttached` has a `mode`, left out for read and write, and the new `FolderModeChanged` changes it, for a Project and for a Task. The records of Projects, Tasks and Automations list their read-only Folders beside `folders` rather than inside it, so a Concierge from before reads the Folders as it always did. A mode this version doesn't know reads as read only.

**Three layers enforce it, at every Access level.**

- The OS sandbox shows a read-only Folder read-only at Folder access and Home access, even inside a writable home directory or Folder: bubblewrap binds it with `--ro-bind`, and Seatbelt denies `file-write*` under it. Each directory above the Folder is also kept from being renamed, removed or made again, as for protected entries (ADR 0018), so a Task can't move the Folder aside and leave a writable directory at its path. On macOS that also matters because Seatbelt goes by path. An MCP server's exception that would write inside a read-only Folder only reads there: the Folder wins.
- Claude Code's generated settings deny `Edit` on the Folder, which covers each of its file tools that writes.
- At Full access, a Task with a read-only Folder runs in a sandbox anyway. That sandbox shows the whole file system as it is, writable, with the network open and no proxy, and only the read-only Folders read-only. Without it a shell command could still write to them. On a Machine that can't run a sandbox, such a Task doesn't start, and the error says why.

**Claude is told.** The context prompt lists the read-only Folders and says that every write to them fails, so Claude puts what it makes in the Scratch or a writable Folder.

**Read only takes effect at once, and read and write waits for the turn.** Making a Folder read only narrows what the Task can do (ADR 0083): a turn in progress stops, and the history says why and offers Continue. Making it read and write again widens it: the turn finishes first, and the header says so through `WaitingChange::Writable`. A change on a Project does the same for each of its Tasks.

**The UIs show it.** Attaching a Folder offers both settings. A Folder chip shows a lock when the Folder is read only for the Task, and its menu switches between the two; "Read and write" is unavailable for a Folder the Project keeps read only. The Project's settings show the mode of each of its Folders. The CLI's `folder`, `project` and `automation` commands take and show it. The daemon and its clients move to protocol version 36.

## Considered options

- **A mode inside `Folder`.** A Folder is known by its path, and the mapping events name it that way (ADR 0076). If the mode were part of the Folder, the same directory could be two different Folders.
- **Running Full access as Home access without the read-only Folders.** It would hide secrets and the daemon's files from a Task the user gave Full access, which changes what Full access means.
- **Attaching first and setting the mode with a second event.** The two events can reach another Machine apart, and a turn there could start in between with the Folder writable.
- **Letting a Task lift a Project's read only.** The Project's setting is how the user keeps reference material read only for every Task in it.

## Consequences

- At Full access with a read-only Folder, a Task on Linux runs in a user namespace: setuid programs such as `sudo` don't work, and files of other users show as owned by `nobody`. A Task with no read-only Folder runs as before.
- At Full access the sandbox stops Claude's own writes, from its file tools and its shell. It is not a boundary against a Task set on getting around it. Full access still reaches the user's session and processes: the session bus, `systemd-run --user`, launchd, another process's root through `/proc` on Linux, Computer use, and Concierge's own terminal client, which can make the Folder read and write again like any other setting. Such a change waits for the turn and shows in the history. Below Full access none of those are in reach (ADR 0017).
- On Linux, a read-only Folder with something writable inside it, such as another Folder or the harness's state, is built entry by entry rather than bound whole. The directories the sandbox makes for it are then made read-only, so a write at its top level fails as it does anywhere else in the Folder.
- At Full access, what the Task has to write stays writable inside a read-only Folder: the harness's state, the Scratch, the Project directory, the Memory and the Task's writable Folders. A read-only Folder that is one of those, or is inside one, stays read only. Caches are not kept writable.
- A Machine on a Concierge from before this change treats every Folder as read and write, in Tasks it runs from the Account's log too. Only Machines that know the mode keep a Folder read only.
- A hard link made before, outside the Folder, to a file inside it is still writable through that link, on both platforms: the sandbox protects the Folder's paths, not the files' contents wherever else they appear.
