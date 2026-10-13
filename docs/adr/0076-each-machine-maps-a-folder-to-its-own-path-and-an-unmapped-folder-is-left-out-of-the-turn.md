# Each Machine maps a Folder to its own path, and an unmapped Folder is left out of the turn

ADR 0065 decided that a Folder's contents never leave their Machine. A Project, or a Task that attached a Folder itself, maps each Folder to a path per Machine. An Output in a Folder this Machine hasn't mapped shows which Machine it is on, and the Composer warns about an unmapped Folder before a message goes. This records how the mapping is kept and what each part of the daemon does with it.

## Decision

**A Folder is known by the path it was attached with.** `FolderAttached`, and the Folders a Project or Task starts with, record a path on the Machine that recorded the event. That Machine has the Folder there. Any other Machine of the Account maps it with a `FolderMapped` event it records itself. The event names the Project or Task, the Folder as attached, and where the Folder is on the recording Machine, or nothing, to forget the mapping. A Machine only ever maps Folders for itself, so the event's own Machine is the Machine it is about. Detaching a Folder detaches it on every Machine.

**The store keeps each Folder's place on each Machine.** It is a projection like any other, rebuilt from those events. The daemon answers with every Folder of a Project or Task, its path here if it has one, and the Machine it was attached on.

**A turn runs only with the Folders this Machine has.** Launch passes each mapped Folder's path here with `--add-dir`, and the sandbox shows that path (ADR 0004). An unmapped Folder is left out of the turn altogether. The daemon refuses a message in a Task with an unmapped Folder, naming the Folders, unless the client says to send it without them. The Composer reads the same list beforehand and warns before the message goes. The user maps the Folder to a path here, or sends without it, which counts for that message only.

**An Output says where its file is.** Output paths are absolute on the Machine that recorded them. On another Machine:

- A path inside the recording Machine's Scratch for the Task is this Machine's Scratch, which syncs (ADR 0074). The daemon recognises it by the `scratch/<task id>` part of the path.
- A path inside the Project's directory, recognised by its `projects/<project id>` part, is this Machine's Project directory.
- A path inside a Folder is that Folder's path here, when this Machine has mapped it.
- Anything else is on the recording Machine only. The Outputs list shows that Machine's name, with no preview.

A path that climbs out of the place it is in, with `..`, is anything else. A file in the Project's directory or a mapped Folder that isn't here, other than the Project's `CLAUDE.md`, which syncs, isn't taken for one that was deleted: nothing syncs it, so the Outputs list shows the Machine that recorded it.

## Considered options

- **Ask for a path on every Machine when a Folder is attached.** The other Machines may be off, and the user may never continue the Task anywhere else.
- **Find the Folder by its name on each Machine.** Home directories differ between Linux and macOS, and two folders called `Documents` aren't the same Folder. A guess that picks the wrong one would give Claude a folder the user never meant.
- **Hold the message until the user maps every Folder.** Mapping isn't always possible, since the files may only exist on the other Machine. Sending without the Folder is the choice ADR 0065 offers.

## Consequences

- Watched Folders trigger Automations only on their Home machine (ADR 0078), where the Folder was attached, so Triggers never need a mapping.
- Each Machine's mapping travels to the others in the log, so each could show where a Folder is everywhere. The UIs show only whether it is here.
- An Output a file tool wrote outside the Scratch, the Project directory and the Folders, such as one in the home directory, is never previewable on another Machine.
