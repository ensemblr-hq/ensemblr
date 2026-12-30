## Settings, Memory: what agents remember (ADR 0318).

# Label of the Shared memory switch.
memory-switch = Memoria condivisa

# Under that label: what the switch does.
memory-switch-line = Claude Code, Codex e Pi condividono un’unica memoria in tutta la flotta. Se la disattivi, ognuno torna a usare la propria.

# Under the switch while it is off.
memory-restart = Le chat già in corso continuano a usarla finché non vengono riavviate.

# On a repository’s page while the switch is off.
memory-off = La memoria condivisa è disattivata.

# In place of an empty list under All repositories while the switch is off.
memory-nothing = Ancora niente.

# Button that adds a memory.
memory-add = Aggiungi

# Title of the dialog that adds a memory.
memory-add-title = Aggiungi ricordo

# Title of the dialog that edits a memory.
memory-edit-title = Modifica ricordo

# Button that saves the dialog.
memory-save = Salva

# Label of the field with one line that says what to remember.
memory-summary = Riepilogo

# What the empty Summary field shows.
memory-summary-hint = Cosa devono ricordare gli agenti?

# Label of the field with the memory’s full text.
memory-details = Dettagli (facoltativo)

# What the empty Details field shows.
memory-details-hint = Cos’altro devono sapere gli agenti?

# Label of the picker of where a memory applies.
memory-place = Vale per

# A group title and a choice: memories that every repository gets.
memory-all = Tutti i repository

# The choice and the timeline word for the repository at hand.
memory-this-repository = Questo repository

# On a repository’s page while no repository is picked.
memory-no-repository = Nessun repository selezionato.

# Shown before the list arrives.
memory-loading = Caricamento…

# Menu item that opens the edit dialog.
memory-edit = Modifica

# Menu item and button that moves memories elsewhere.
memory-move = Sposta in…

# Menu item and button that deletes a memory.
memory-delete = Elimina

# Title of the question before a memory is deleted.
memory-delete-title = Eliminare questo ricordo?

# What a screen reader calls a row’s menu button. $name is the memory’s summary.
memory-actions-for = Azioni per { $name }

# Why a change failed.
memory-failure-gone = Questo ricordo è stato eliminato o spostato.

# Why a save failed.
memory-failure-description = Il riepilogo è una riga di massimo 1.000 caratteri.

# Why a save failed.
memory-failure-text = I dettagli non possono superare 16 KB.

# Why a save failed.
memory-failure-secret = Sembra contenere un segreto o un token. Rimuovilo e salva di nuovo.

# Shown in place of the list when nothing is remembered there.
memory-empty = Ancora niente. Gli agenti salvano qui quando li correggi o indichi una regola permanente.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = Da ordinare

# Under the Unsorted title: where these came from, and that sorting them is optional.
memory-unsorted-line = Da vecchie cartelle di Claude Code che non corrispondono a nessun repository. Gli agenti li trovano cercando, quindi puoi lasciarli qui.

# The same line while the Shared memory switch is off.
memory-unsorted-line-off = Da vecchie cartelle di Claude Code che non corrispondono a nessun repository.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count ->
    [one] { $count } ricordo
   *[other] { $count } ricordi
}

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
