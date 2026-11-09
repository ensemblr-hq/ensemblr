# Checkpoints, attachments and linked directories (phase 11, part C)

The views phase 11's part C adds to the chat tab: the attach-and-link
button and the linked directories in the quiet line under the composer,
the offer to link a folder the Workspace doesn't hold, the prompt's Restore item, the
checkpoint picker and the restore dialog. The tokens, type and component
states are in [`../design-language.md`](../design-language.md) (ADR 0119);
this note records only what these views decide and what the taste review
changed. The code is in `apps/ensemblr/crates/ensemblr-app`:
`ui/agent/files.rs` and `ui/agent/files/`, `state/agent/files.rs`,
`model/agent/files.rs`, `strings/agent/files.rs`, and the scenes in
`ui/snapshots/agent/files.rs`.

## The attach-and-link button

A quiet button (folder with a plus, "Add Folder" while nothing is linked)
sits in the quiet line under the composer, after the Connectors, as
Concierge's Add Folder sits in its Task context line. Its menu opens just
above the button, over the composer, in a raised popover frame so it
doesn't blend into the composer's surface. It has Attach Folder…, Link
Directory…, then
a Recent heading over the directories linked lately, by any chat, newest
first, ten at most. A recent directory the tab already links is ticked, and
picking it unlinks it. The plan asked for a Recent submenu; the list sits
in the menu itself instead, so a recent directory is one click away and the
whole menu shows in one picture.

The menu opens with the list as last known and asks the daemon again; if
the answer differs while the menu is still open, the menu rebuilds in
place. Nothing is asked while the composer draws.

Attach Folder… opens the folder picker for directories only. A folder of
the Workspace becomes a token in the field, as a dropped one does. The
daemon refuses a folder outside the Workspace (`folder_outside_workspace`),
and the composer then offers to link it.

## The linked row

Linked directories are not attachments: they stay from send to send. So
they sit apart from the field, in the quiet line under the composer before
the folder button, labelled "Linked", and a retained link doesn't look like
something waiting to be sent (Ensemblr 0.2 ADR 0047 §6). The offer to link
a folder outside the Workspace stays over the field. Each directory is a chip as tall as a token
(22), with a folder icon, its path in `mono.small` with the home folder as
`~`, and Unlink. While a turn runs, a change waits for the next send and
the row ends with "Applies on the next send".

The label's tooltip says plainly what a link allows: the agent can read
these folders, its file tools can't write to them, and a shell command
still can unless the permission mode asks first (ADR 0109).

A draft tab keeps its links in its draft, and its first message opens the
Session with them. A Session's tab changes them through the daemon, whose
detail brings them back.

## The offer

When a folder can't be attached because the Workspace doesn't hold it, a
row like the composer's problem strip says "~/code/ensemblr-docs is
outside this workspace." with Link directory right after the sentence and
a dismiss at the far end.

## Restoring a checkpoint

Each prompt's context menu ends with "Restore files to before this turn…".
It is live exactly when the Restore Checkpoint… command is, because it asks
the window whether that command has a handler, and the command table
attaches one only while no turn of the Workspace runs. While it is off, the
item stays in the menu, greyed, with its reason under it: a turn running,
the daemon gone, or the checkpoint pruned (only the newest 200 are kept).

The command itself opens the checkpoint picker: a 560 dialog with the
Workspace's checkpoints, newest first, each a two-line row 44 tall (the
prompt's first line, then its chat, how long ago, and how many files a
restore would change). A backup that a restore took reads "Your files
before a restore" with no chat. The list is a `uniform_list` and shows
seven rows before it scrolls. A row opens the restore dialog in the
picker's place.

The restore dialog, also 560, is titled "Restore files to before
'<prompt>'?". It lists the files that change, each with what the restore
does to it (removed, reverted, brought back), eight rows before the list
scrolls. Under the list: "Your current files are saved as a checkpoint
first, so you can undo this.", then, when commits were made since, how
many stay and that their changes will show as unstaged. The checkbox "Also
branch the conversation here" shows only for a checkpoint of the open
chat's turn when its Harness can branch. Cancel, then Restore files, the
one primary, right-aligned. Escape cancels.

Both dialogs show flat bars at the rows' height while the daemon answers,
and a failure in the block with one sentence and Retry. A restore the
daemon refuses keeps the dialog open with the reason under the notes; a
restore that worked closes it and says in a toast how many files changed.

## Taste review

The app-screens pass of `design-taste-frontend`, adapted to GPUI: the
screen questions and house rules read against the snapshots, since the
skill's inspector measures HTML. Scenes at 960×600, 1280×800, 1440×900,
1920×1080 and 2560×1440, light and dark, Linux and Mac chrome, each
rendered twice and compared.

The picker answers "which turn do I go back to?" with its list as the
largest block, and the restore dialog answers "what will this change?"
with its file list. Colour is on the one primary and on a failure's mark
only. Counts agree with the rows they count, a zero prints as "0 files",
and a restore with nothing to change says so in a sentence.

What the first round found, and the fixes:

| Finding | Fix |
| --- | --- |
| The restore dialog's file rows sized to their path, so "reverted" sat right after it and a long path pushed it past the edge | Rows take the list's full width; the path truncates and the action sits at the right edge |
| Picker rows hovered only under their text | Rows take the list's full width |
| The offer's Link directory button sat at the far right, away from the sentence it acts on | The button follows the sentence; dismiss stays at the far end |
| A failed load said what failed with no way to try again | Retry beside the sentence, in the block |
| A backup's row repeated "Before a restore" as its title and its chat | A backup has no chat in its second line |

Left as they are, with the reason:

- The inline chips and the tray are phase 8's. Their image token shows an
  icon rather than the plan's 16 px thumbnail, and the tray's diff, review
  thread and issue cards share one file icon while the timeline's prompt
  gives each its own. Both changes belong to phase 8's files.
- The dialogs don't confirm on Enter; their buttons are custom, so the
  dialog's own confirm doesn't reach them.
