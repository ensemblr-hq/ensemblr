## Settings, Memory: what agents remember (ADR 0318).

# Under the list’s title, or in place of an empty list, while the Shared memory switch is off.
memory-off = Bereits laufende Chats nutzen es bis zu ihrem Neustart weiter.

# Button that adds a memory.
memory-add = Hinzufügen

# Title of the dialog that adds a memory.
memory-add-title = Erinnerung hinzufügen

# Title of the dialog that edits a memory.
memory-edit-title = Erinnerung bearbeiten

# Button that saves the dialog.
memory-save = Speichern

# Label of the field with one line that says what to remember.
memory-summary = Zusammenfassung

# What the empty Summary field shows.
memory-summary-hint = Was sollen sich Agenten merken?

# Label of the field with the memory’s full text.
# Same as English.
memory-details = Details

# The same label while adding a memory, where the field may stay empty.
# Same as English.
memory-details-optional = Details (optional)

# What the empty Details field shows.
memory-details-hint = Was sollten Agenten noch wissen?

# Label of the picker of where a memory applies.
memory-place = Gilt für

# A group title and a choice: memories that every repository gets.
memory-all = Alle Repositorys

# The choice and the timeline word for the repository at hand.
memory-this-repository = Dieses Repository

# On a repository’s page while no repository is picked.
memory-no-repository = Es ist kein Repository ausgewählt.

# Shown before the list arrives.
memory-loading = Wird geladen…

# Menu item that opens the edit dialog.
memory-edit = Bearbeiten

# Menu item and button that moves memories elsewhere.
memory-move = Verschieben nach…

# Menu item and button that deletes a memory.
memory-delete = Löschen

# Title of the question before a memory is deleted.
memory-delete-title = Diese Erinnerung löschen?

# What a screen reader calls a row’s menu button. $name is the memory’s summary.
memory-actions-for = Aktionen für { $name }

# Why a change failed.
memory-failure-gone = Diese Erinnerung wurde gelöscht oder verschoben.

# Why a save failed.
memory-failure-description = Eine Beschreibung ist eine Zeile mit höchstens 1.000 Zeichen.

# Why a save failed.
memory-failure-text = Der Text darf nicht leer und höchstens 16 KB groß sein.

# Why a save failed.
memory-failure-secret = Hier scheint ein Geheimnis oder Token drinzustehen. Entferne es und speichere erneut.

# Shown in place of the list when nothing is remembered there.
memory-empty = Noch nichts. Agenten speichern hier, wenn du sie korrigierst oder eine dauerhafte Regel nennst.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = Unsortiert

# Under the Unsorted title: where these came from, and that sorting them is optional.
memory-unsorted-line = Aus alten Claude-Code-Ordnern, die zu keinem Repository passen. Agenten finden sie beim Suchen, Sie können sie also hier lassen.

# The same line while the Shared memory switch is off.
memory-unsorted-line-off = Aus alten Claude-Code-Ordnern, die zu keinem Repository passen.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count ->
    [one] { $count } Erinnerung
   *[other] { $count } Erinnerungen
}

# Who saved a row and when: $who is a product name such as Claude Code, or memory-you; $when such as "2 days ago".
memory-by = { $who }, { $when }

# The user, as the one who saved a memory.
memory-you = Du

# Who saved a row that was brought in from a Harness’s own memory files.
memory-imported = Importiert

# Shown when the daemon that keeps the memories doesn’t answer.
memory-unanswered = Ensemblrs Daemon antwortet nicht, daher lassen sich Erinnerungen weder lesen noch ändern.

# What a screen reader calls a group’s Move to… button. $folder is its name.
memory-move-folder = Alle aus { $folder } verschieben
