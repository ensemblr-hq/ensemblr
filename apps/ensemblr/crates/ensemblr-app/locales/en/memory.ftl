## Settings, Memory: what agents remember (ADR 0318).

# Label of the Shared memory switch.
memory-switch = Shared memory

# Under that label: what the switch does.
memory-switch-line = Claude Code, Codex and Pi share one memory across your Fleet. When this is off, each uses its own again.

# Under the switch while it is off.
memory-restart = Chats that are already running keep using it until they restart.

# On a repository’s page while the switch is off.
memory-off = Shared memory is off.

# In place of an empty list under All repositories while the switch is off.
memory-nothing = Nothing yet.

# Button that adds a memory.
memory-add = Add

# Title of the dialog that adds a memory.
memory-add-title = Add memory

# Title of the dialog that edits a memory.
memory-edit-title = Edit memory

# Button that saves the dialog.
memory-save = Save

# Label of the field with one line that says what to remember.
memory-summary = Summary

# What the empty Summary field shows.
memory-summary-hint = What should agents remember?

# Label of the field with the memory’s full text.
memory-details = Details (optional)

# What the empty Details field shows.
memory-details-hint = What else should agents know?

# Label of the picker of where a memory applies.
memory-place = Applies to

# A group title and a choice: memories that every repository gets.
memory-all = All repositories

# The choice and the timeline word for the repository at hand.
memory-this-repository = This repository

# On a repository’s page while no repository is picked.
memory-no-repository = No repository is picked.

# Shown before the list arrives.
memory-loading = Loading…

# Menu item that opens the edit dialog.
memory-edit = Edit

# Menu item and button that moves memories elsewhere.
memory-move = Move to…

# Menu item and button that deletes a memory.
memory-delete = Delete

# Title of the question before a memory is deleted.
memory-delete-title = Delete this memory?

# What a screen reader calls a row’s menu button. $name is the memory’s summary.
memory-actions-for = Actions for { $name }

# Why a change failed.
memory-failure-gone = This memory was deleted or moved.

# Why a save failed.
memory-failure-description = The summary is one line of up to 1,000 characters.

# Why a save failed.
memory-failure-text = Details can’t be larger than 16 KB.

# Why a save failed.
memory-failure-secret = This looks like it holds a secret or a token. Remove it, then save again.

# Shown in place of the list when nothing is remembered there.
memory-empty = Nothing yet. Agents save here when you correct them or state a lasting rule.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = Unsorted

# Under the Unsorted title: where these came from, and that sorting them is optional.
memory-unsorted-line = From old Claude Code folders that match no repository. Agents find these when they search, so you can leave them here.

# The same line while the Shared memory switch is off.
memory-unsorted-line-off = From old Claude Code folders that match no repository.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count ->
    [one] { $count } memory
   *[other] { $count } memories
}

# Who saved a row and when: $who is a product name such as Claude Code, or memory-you; $when such as "2 days ago".
memory-by = { $who }, { $when }

# The user, as the one who saved a memory.
memory-you = You

# Who saved a row that was brought in from a Harness’s own memory files.
memory-imported = Imported

# Shown when the daemon that keeps the memories doesn’t answer.
memory-unanswered = Ensemblr’s daemon doesn’t answer, so memories can’t be read or changed.

# What a screen reader calls a group’s Move to… button. $folder is its name.
memory-move-folder = Move all of { $folder }
