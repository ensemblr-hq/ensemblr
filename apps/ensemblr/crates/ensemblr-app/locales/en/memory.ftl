## Settings, Memory: what agents remember (ADR 0318).

# Over the list in Settings, Memory, while the Shared memory switch is off.
memory-off = Shared memory is off. Agents keep their own memory and don’t read or change what is listed here.

# Button that adds a memory.
memory-add = Add

# Title of the dialog that adds a memory.
memory-add-title = Add memory

# Title of the dialog that edits a memory.
memory-edit-title = Edit memory

# Button that saves the dialog.
memory-save = Save

# Label of the field with a short name of the memory.
memory-name = Name

# Label of the picker of the kind of memory.
memory-type = Type

# Label of the field with one line about the memory.
memory-description = Description

# Label of the field with the memory’s full text.
memory-text = Text

# Label of the picker of where a memory applies.
memory-place = Applies to

# A group title and a choice: memories that every repository gets.
memory-all = All repositories

# Shown before the list arrives.
memory-loading = Loading…

# Group title when the repository’s Project was removed.
memory-removed-project = Removed Project

# Menu item that opens the edit dialog.
memory-edit = Edit

# Menu item and button that moves memories elsewhere.
memory-move = Move to…

# Menu item and button that deletes a memory.
memory-delete = Delete

# Title of the question before a memory is deleted.
memory-delete-title = Delete this memory?

# Button that moves the memories.
memory-move-button = Move

# What a picker shows before a place is chosen.
memory-choose = Choose…

# A type of memory: about the user.
memory-kind-user = About you

# A type of memory: how to work, from a correction.
memory-kind-feedback = Feedback

# A type of memory: about the work in a repository.
memory-kind-project = Project

# A type of memory: where to look something up.
memory-kind-reference = Reference

# A row’s second line: $kind is the type, $by who saved it.
memory-row-line = { $kind } · { $by }

# What a screen reader calls a row’s menu button. $name is the memory’s name.
memory-actions-for = Actions for { $name }

# Title of the Move dialog. $count is how many memories move.
memory-move-title = { $count ->
    [one] Move memory
   *[other] Move { $count } memories
}

# Why a change failed.
memory-failure-gone = This memory was deleted or moved.

# Why a save failed.
memory-failure-name = A name is one line of up to 255 characters.

# Why a save failed.
memory-failure-description = A description is one line of up to 1,000 characters.

# Why a save failed.
memory-failure-text = The text can’t be empty or larger than 16 KB.

# Why a save failed.
memory-failure-secret = This looks like it holds a secret or a token. Remove it, then save again.

# Shown in place of the list when nothing is remembered for all repositories.
memory-empty-all = Nothing is remembered for all repositories yet. Agents save here when you correct them or state a lasting rule.

# Shown in place of the list when nothing is remembered about this repository.
memory-empty-repository = Nothing is remembered about this repository yet.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = Unsorted

# Under the Unsorted title.
memory-unsorted-line = Agents find these when they search, so sorting them is optional.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count ->
    [one] { $count } memory
   *[other] { $count } memories
}

# What follows deleting a memory.
memory-delete-line = Agents stop reading it.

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
