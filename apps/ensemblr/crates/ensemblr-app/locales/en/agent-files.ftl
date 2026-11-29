## Builder C's words (phase 11): the attach-and-link button and its menu, the linked row, the offer to link a folder outside the Workspace, the prompt's Restore item, the checkpoint picker, and the restore dialog.

# The attach-and-link button's tooltip.
agent-files-menu = Attach a folder or a summary, or link a directory
# The attach-and-link button's label while no directory is linked.
agent-files-add = Add Folder
# The menu's heading over the directories linked lately.
agent-files-recent = Recent
# The menu's heading over the Workspace's saved Session summaries, shown only when there is one to attach.
agent-files-summaries = Summaries
# A summary's row: its title and when it was saved.
agent-files-summary-row = { $title } · { $ago }
# The menu's Recent heading with nothing under it.
agent-files-no-recent = No directories linked yet
# The folder picker's accept button for Attach Folder….
agent-files-pick-attach = Attach
# The folder picker's accept button for Link Directory….
agent-files-pick-link = Link
# The linked row's label.
agent-files-linked = Linked
# The linked row's tooltip: what a link lets the agent do, and what it doesn't hold back (ADR 0109).
agent-files-linked-tooltip = The agent can read these folders. Its file tools can't write to them; a shell command still can unless your permission mode asks first.
# The linked row while a turn runs and the change waits.
agent-files-pending = Applies on the next send
# A linked directory's remove button.
agent-files-unlink = Unlink
# The offer's button.
agent-files-link-it = Link directory
# The offer's dismiss button.
agent-files-dismiss = Dismiss
# The offer beside a folder the Workspace doesn't hold.
agent-files-outside = { $path } is outside this Workspace.
# A prompt's menu item.
agent-files-restore-item = Restore Files to Before This Turn…
# Why a prompt's Restore item is off. Case: turns-running.
agent-files-blocked-turns-running = Wait for this Workspace's agents to finish.
# Why a prompt's Restore item is off. Case: disconnected.
agent-files-blocked-disconnected = Ensemblr isn't connected to its daemon.
# Why a prompt's Restore item is off. Case: pruned.
agent-files-blocked-pruned = This checkpoint is gone: only the newest 200 are kept.
# The restore dialog's title once the restore failed.
agent-files-restore-failed = Couldn't restore files
# The picker's title.
agent-files-picker-title = Restore a checkpoint
# The picker's line under its title.
agent-files-picker-note = Each turn saves the Workspace's files as it starts. Pick the turn to go back to before.
# The picker with nothing to list.
agent-files-picker-empty = No checkpoints yet. One is saved as each turn starts.
# A backup's line in the picker: the files as they were before a restore.
agent-files-backup = Your files before a restore
# A checkpoint whose chat is gone.
agent-files-no-chat = A closed chat
# How long ago, in the picker's words.
agent-files-ago-just-now = just now
# How long ago, in the picker's words.
agent-files-ago-minutes = { $minutes } min ago
# How long ago, in the picker's words.
agent-files-ago-hours = { $hours } h ago
# How long ago, in the picker's words.
agent-files-ago-yesterday = yesterday
# How long ago, in the picker's words.
agent-files-ago-days = { $days } days ago
# `files` files.
agent-files-count-files = { $files ->
        [one] { $files } file
       *[other] { $files } files
    }
# The restore dialog's title.
agent-files-restore-title-some = Restore files to before ‘{ $prompt }’?
# The restore dialog's title. Case: none.
agent-files-restore-title-none = Restore files to before this turn?
# The dialog's heading over the files.
agent-files-files-change-none = No file changes: the files are as they were.
# The dialog's heading over the files.
agent-files-files-change = { $files ->
        [one] { $files } file changes
       *[other] { $files } files change
    }
# The dialog's promise.
agent-files-backup-note = Your current files are saved as a checkpoint first, so you can undo this.
# The commits since the checkpoint, which stay.
agent-files-commits-since = { $commits ->
        [one] { $commits } commit made since stays; its changes will show as unstaged.
       *[other] { $commits } commits made since stay; their changes will show as unstaged.
    }
# What a restore does to one file. Case: remove.
agent-files-undo-remove = removed
# What a restore does to one file. Case: revert.
agent-files-undo-revert = reverted
# What a restore does to one file. Case: bring-back.
agent-files-undo-bring-back = brought back
# The checkbox under the files.
agent-files-branch = Also branch the conversation here
# Asks the daemon again after a load failed.
agent-files-retry = Retry
# The dialog's Cancel.
agent-files-cancel = Cancel
# The dialog's confirm.
agent-files-restore = Restore files
# The confirm while the restore runs.
agent-files-restoring = Restoring…
# The toast once it's done.
agent-files-restored = { $files ->
        [one] Restored { $files } file. The files from before are in a checkpoint.
       *[other] Restored { $files } files. The files from before are in a checkpoint.
    }
