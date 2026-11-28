## Builder C's words (phase 11): the attach-and-link button and its menu, the linked row, the offer to link a folder outside the Workspace, the prompt's Restore item, the checkpoint picker, and the restore dialog.

# The attach-and-link button's tooltip.
agent-files-menu = Allega una cartella o un riepilogo, oppure collega una directory
# The attach-and-link button's label while no directory is linked.
agent-files-add = Aggiungi cartella
# The menu's heading over the directories linked lately.
agent-files-recent = Recenti
# The menu's heading over the Workspace's saved Session summaries, shown only when there is one to attach.
agent-files-summaries = Riepiloghi
# A summary's row: its title and when it was saved.
# Same as English.
agent-files-summary-row = { $title } · { $ago }
# The menu's Recent heading with nothing under it.
agent-files-no-recent = Nessuna directory collegata
# The folder picker's accept button for Attach Folder….
agent-files-pick-attach = Allega
# The folder picker's accept button for Link Directory….
agent-files-pick-link = Collega
# The linked row's label.
agent-files-linked = Collegate
# The linked row's tooltip: what a link lets the agent do, and what it doesn't hold back (ADR 0109).
agent-files-linked-tooltip = L’agente può leggere queste cartelle. Per scriverci può usare solo comandi shell, con eventuale conferma secondo la modalità di autorizzazione.
# The linked row while a turn runs and the change waits.
agent-files-pending = Si applica dal prossimo invio
# A linked directory's remove button.
agent-files-unlink = Scollega
# The offer's button.
agent-files-link-it = Collega directory
# The offer's dismiss button.
agent-files-dismiss = Ignora
# The offer beside a folder the Workspace doesn't hold.
agent-files-outside = { $path } è fuori da questo spazio di lavoro.
# A prompt's menu item.
agent-files-restore-item = Ripristina i file a prima di questo turno…
# Why a prompt's Restore item is off. Case: turns-running.
agent-files-blocked-turns-running = Attendi che gli agenti di questo spazio di lavoro finiscano.
# Why a prompt's Restore item is off. Case: disconnected.
agent-files-blocked-disconnected = Ensemblr è disconnesso dal suo demone.
# Why a prompt's Restore item is off. Case: pruned.
agent-files-blocked-pruned = Punto di ripristino eliminato. Vengono conservati solo gli ultimi 200.
# The restore dialog's title once the restore failed.
agent-files-restore-failed = Impossibile ripristinare i file
# The picker's title.
agent-files-picker-title = Scegli un punto di ripristino
# The picker's line under its title.
agent-files-picker-note = All’inizio di ogni turno vengono salvati i file dello spazio di lavoro. Scegli il turno al cui inizio tornare.
# The picker with nothing to list.
agent-files-picker-empty = Nessun punto di ripristino. Ne viene salvato uno all’inizio di ogni turno.
# A backup's line in the picker: the files as they were before a restore.
agent-files-backup = I tuoi file prima del ripristino
# A checkpoint whose chat is gone.
agent-files-no-chat = Una chat chiusa
# How long ago, in the picker's words.
agent-files-ago-just-now = poco fa
# How long ago, in the picker's words.
agent-files-ago-minutes = { $minutes } min fa
# How long ago, in the picker's words.
agent-files-ago-hours = { $hours } h fa
# How long ago, in the picker's words.
agent-files-ago-yesterday = ieri
# How long ago, in the picker's words.
agent-files-ago-days = { $days } giorni fa
# `files` files.
agent-files-count-files = { $files ->
        [one] { $files } file
       *[other] { $files } file
    }
# The restore dialog's title.
agent-files-restore-title-some = Ripristinare i file a prima di «{ $prompt }»?
# The restore dialog's title. Case: none.
agent-files-restore-title-none = Ripristinare i file a prima di questo turno?
# The dialog's heading over the files.
agent-files-files-change-none = Nessun file cambia: sono già in questo stato.
# The dialog's heading over the files.
agent-files-files-change = { $files ->
        [one] { $files } file cambia
       *[other] { $files } file cambiano
    }
# The dialog's promise.
agent-files-backup-note = Puoi annullare il ripristino. Prima verrà salvato un punto di ripristino con i file attuali.
# The commits since the checkpoint, which stay.
agent-files-commits-since = { $commits ->
        [one] { $commits } commit fatto da allora resta. Le sue modifiche risulteranno fuori dallo staging.
       *[other] I { $commits } commit fatti da allora restano. Le loro modifiche risulteranno fuori dallo staging.
    }
# What a restore does to one file. Case: remove.
agent-files-undo-remove = rimosso
# What a restore does to one file. Case: revert.
agent-files-undo-revert = ripristinato
# What a restore does to one file. Case: bring-back.
agent-files-undo-bring-back = recuperato
# The checkbox under the files.
agent-files-branch = Crea anche un ramo della conversazione da qui
# Asks the daemon again after a load failed.
agent-files-retry = Riprova
# The dialog's Cancel.
agent-files-cancel = Annulla
# The dialog's confirm.
agent-files-restore = Ripristina file
# The confirm while the restore runs.
agent-files-restoring = Ripristino in corso…
# The toast once it's done.
agent-files-restored = { $files ->
        [one] Ripristinato { $files } file. I file precedenti sono in un punto di ripristino.
       *[other] Ripristinati { $files } file. I file precedenti sono in un punto di ripristino.
    }
