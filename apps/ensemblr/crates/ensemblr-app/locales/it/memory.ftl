## Settings, Memory: what agents remember (ADR 0318).

# Over the list in Settings, Memory, while the Shared memory switch is off.
memory-off = La memoria condivisa è disattivata. Gli agenti usano la propria e non leggono né modificano ciò che è elencato qui.

# Button that adds a memory.
memory-add = Aggiungi

# Title of the dialog that adds a memory.
memory-add-title = Aggiungi ricordo

# Title of the dialog that edits a memory.
memory-edit-title = Modifica ricordo

# Button that saves the dialog.
memory-save = Salva

# Label of the field with a short name of the memory.
memory-name = Nome

# Label of the picker of the kind of memory.
memory-type = Tipo

# Label of the field with one line about the memory.
memory-description = Descrizione

# Label of the field with the memory’s full text.
memory-text = Testo

# Label of the picker of where a memory applies.
memory-place = Vale per

# A group title and a choice: memories that every repository gets.
memory-all = Tutti i repository

# Shown before the list arrives.
memory-loading = Caricamento…

# Group title when the repository’s Project was removed.
memory-removed-project = Progetto rimosso

# Menu item that opens the edit dialog.
memory-edit = Modifica

# Menu item and button that moves memories elsewhere.
memory-move = Sposta in…

# Menu item and button that deletes a memory.
memory-delete = Elimina

# Title of the question before a memory is deleted.
memory-delete-title = Eliminare questo ricordo?

# Button that moves the memories.
memory-move-button = Sposta

# What a picker shows before a place is chosen.
memory-choose = Scegli…

# A type of memory: about the user.
memory-kind-user = Su di te

# A type of memory: how to work, from a correction.
memory-kind-feedback = Indicazione

# A type of memory: about the work in a repository.
memory-kind-project = Progetto

# A type of memory: where to look something up.
memory-kind-reference = Riferimento

# A row’s second line: $kind is the type, $by who saved it.
memory-row-line = { $kind } · { $by }

# What a screen reader calls a row’s menu button. $name is the memory’s name.
memory-actions-for = Azioni per { $name }

# Title of the Move dialog. $count is how many memories move.
memory-move-title = { $count ->
    [one] Sposta ricordo
   *[other] Sposta { $count } ricordi
}

# Why a change failed.
memory-failure-gone = Questo ricordo è stato eliminato o spostato.

# Why a save failed.
memory-failure-name = Un nome è una riga di massimo 255 caratteri.

# Why a save failed.
memory-failure-description = Una descrizione è una riga di massimo 1.000 caratteri.

# Why a save failed.
memory-failure-text = Il testo non può essere vuoto né superare 16 KB.

# Why a save failed.
memory-failure-secret = Sembra contenere un segreto o un token. Rimuovilo e salva di nuovo.

# Shown in place of the list when nothing is remembered for all repositories.
memory-empty-all = Ancora nessun ricordo per tutti i repository. Gli agenti salvano qui quando li correggi o indichi una regola permanente.

# Shown in place of the list when nothing is remembered about this repository.
memory-empty-repository = Ancora nessun ricordo su questo repository.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = Da ordinare

# Under the Unsorted title.
memory-unsorted-line = Gli agenti li trovano cercando, quindi ordinarli è facoltativo.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count ->
    [one] { $count } ricordo
   *[other] { $count } ricordi
}

# What follows deleting a memory.
memory-delete-line = Gli agenti non lo leggeranno più.

# Who saved a row and when: $who is a product name such as Claude Code, or memory-you; $when such as "2 days ago".
memory-by = { $who }, { $when }

# The user, as the one who saved a memory.
memory-you = Tu

# Who saved a row that was brought in from a Harness’s own memory files.
memory-imported = Importato

# Shown when the daemon that keeps the memories doesn’t answer.
memory-unanswered = Il demone di Ensemblr non risponde, quindi i ricordi non si possono leggere né modificare.

# What a screen reader calls a group’s Move to… button. $folder is its name.
memory-move-folder = Sposta tutto da { $folder }
