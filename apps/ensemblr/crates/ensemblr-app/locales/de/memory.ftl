## Settings, Memory: what agents remember (ADR 0318).

# Over the list in Settings, Memory, while the Shared memory switch is off.
memory-off = Das gemeinsame Gedächtnis ist aus. Agenten nutzen ihr eigenes und lesen oder ändern nichts von dem, was hier steht.

# Button that adds a memory.
memory-add = Hinzufügen

# Title of the dialog that adds a memory.
memory-add-title = Erinnerung hinzufügen

# Title of the dialog that edits a memory.
memory-edit-title = Erinnerung bearbeiten

# Button that saves the dialog.
memory-save = Speichern

# Label of the field with a short name of the memory.
# Same as English.
memory-name = Name

# Label of the picker of the kind of memory.
memory-type = Art

# Label of the field with one line about the memory.
memory-description = Beschreibung

# Label of the field with the memory’s full text.
# Same as English.
memory-text = Text

# Label of the picker of where a memory applies.
memory-place = Gilt für

# A group title and a choice: memories that every repository gets.
memory-all = Alle Repositorys

# Shown before the list arrives.
memory-loading = Wird geladen…

# Group title when the repository’s Project was removed.
memory-removed-project = Entferntes Projekt

# Menu item that opens the edit dialog.
memory-edit = Bearbeiten

# Menu item and button that moves memories elsewhere.
memory-move = Verschieben nach…

# Menu item and button that deletes a memory.
memory-delete = Löschen

# Title of the question before a memory is deleted.
memory-delete-title = Diese Erinnerung löschen?

# Button that moves the memories.
memory-move-button = Verschieben

# What a picker shows before a place is chosen.
memory-choose = Auswählen…

# A type of memory: about the user.
memory-kind-user = Über dich

# A type of memory: how to work, from a correction.
# Same as English.
memory-kind-feedback = Feedback

# A type of memory: about the work in a repository.
memory-kind-project = Projekt

# A type of memory: where to look something up.
memory-kind-reference = Referenz

# A row’s second line: $kind is the type, $by who saved it.
memory-row-line = { $kind } · { $by }

# What a screen reader calls a row’s menu button. $name is the memory’s name.
memory-actions-for = Aktionen für { $name }

# Title of the Move dialog. $count is how many memories move.
memory-move-title = { $count ->
    [one] Erinnerung verschieben
   *[other] { $count } Erinnerungen verschieben
}

# Why a change failed.
memory-failure-gone = Diese Erinnerung wurde gelöscht oder verschoben.

# Why a save failed.
memory-failure-name = Ein Name ist eine Zeile mit höchstens 255 Zeichen.

# Why a save failed.
memory-failure-description = Eine Beschreibung ist eine Zeile mit höchstens 1.000 Zeichen.

# Why a save failed.
memory-failure-text = Der Text darf nicht leer und höchstens 16 KB groß sein.

# Why a save failed.
memory-failure-secret = Hier scheint ein Geheimnis oder Token drinzustehen. Entferne es und speichere erneut.

# Shown in place of the list when nothing is remembered for all repositories.
memory-empty-all = Für alle Repositorys ist noch nichts gespeichert. Agenten speichern hier, wenn du sie korrigierst oder eine dauerhafte Regel nennst.

# Shown in place of the list when nothing is remembered about this repository.
memory-empty-repository = Zu diesem Repository ist noch nichts gespeichert.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = Unsortiert

# Under the Unsorted title.
memory-unsorted-line = Agenten finden sie beim Suchen, du musst sie also nicht sortieren.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count ->
    [one] { $count } Erinnerung
   *[other] { $count } Erinnerungen
}

# What follows deleting a memory.
memory-delete-line = Agenten lesen sie dann nicht mehr.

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
