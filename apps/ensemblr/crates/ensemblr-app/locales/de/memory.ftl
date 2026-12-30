## Settings, Memory: what agents remember (ADR 0318).

# Label of the Shared memory switch.
memory-switch = Gemeinsames Gedächtnis

# Under that label: what the switch does.
memory-switch-line = Claude Code, Codex und Pi teilen sich in Ihrer Flotte ein Gedächtnis. Ist dies aus, nutzt jedes wieder sein eigenes.

# Under the switch while it is off.
memory-restart = Bereits laufende Chats nutzen es bis zu ihrem Neustart weiter.

# On a repository’s page while the switch is off.
memory-off = Das gemeinsame Gedächtnis ist aus.

# In place of an empty list under All repositories while the switch is off.
memory-nothing = Noch nichts.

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
memory-details = Details (optional)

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
memory-failure-description = Die Zusammenfassung ist eine Zeile mit höchstens 1.000 Zeichen.

# Why a save failed.
memory-failure-text = Die Details dürfen höchstens 16 KB groß sein.

# Why a save failed.
memory-failure-secret = Hier scheint ein Geheimnis oder Token drinzustehen. Entfernen Sie es und speichern Sie erneut.

# Shown in place of the list when nothing is remembered there.
memory-empty = Noch nichts. Agenten speichern hier, wenn Sie sie korrigieren oder eine dauerhafte Regel nennen.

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
memory-you = Sie

# Who saved a row that was brought in from a Harness’s own memory files.
memory-imported = Importiert

# Shown when the daemon that keeps the memories doesn’t answer.
memory-unanswered = Ensemblrs Daemon antwortet nicht, daher lassen sich Erinnerungen weder lesen noch ändern.

# What a screen reader calls a group’s Move to… button. $folder is its name.
memory-move-folder = Alle aus { $folder } verschieben
