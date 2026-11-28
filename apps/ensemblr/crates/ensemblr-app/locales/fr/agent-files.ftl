## Builder C's words (phase 11): the attach-and-link button and its menu, the linked row, the offer to link a folder outside the Workspace, the prompt's Restore item, the checkpoint picker, and the restore dialog.

# The attach-and-link button's tooltip.
agent-files-menu = Joindre un dossier ou un résumé, ou lier un répertoire
# The attach-and-link button's label while no directory is linked.
agent-files-add = Ajouter un dossier
# The menu's heading over the directories linked lately.
agent-files-recent = Récents
# The menu's heading over the Workspace's saved Session summaries, shown only when there is one to attach.
agent-files-summaries = Résumés
# A summary's row: its title and when it was saved.
# Same as English.
agent-files-summary-row = { $title } · { $ago }
# The menu's Recent heading with nothing under it.
agent-files-no-recent = Aucun répertoire lié pour l'instant
# The folder picker's accept button for Attach Folder….
agent-files-pick-attach = Joindre
# The folder picker's accept button for Link Directory….
agent-files-pick-link = Lier
# The linked row's label.
agent-files-linked = Liés
# The linked row's tooltip: what a link lets the agent do, and what it doesn't hold back (ADR 0109).
agent-files-linked-tooltip = L'agent peut lire ces dossiers. Ses outils de fichiers ne peuvent pas y écrire ; une commande shell le peut encore, sauf si le mode d'autorisation exige votre accord préalable.
# The linked row while a turn runs and the change waits.
agent-files-pending = S'applique au prochain envoi
# A linked directory's remove button.
agent-files-unlink = Délier
# The offer's button.
agent-files-link-it = Lier le répertoire
# The offer's dismiss button.
agent-files-dismiss = Ignorer
# The offer beside a folder the Workspace doesn't hold.
agent-files-outside = { $path } est en dehors de cet espace de travail.
# A prompt's menu item.
agent-files-restore-item = Restaurer les fichiers avant ce tour…
# Why a prompt's Restore item is off. Case: turns-running.
agent-files-blocked-turns-running = Attendez que les agents de cet espace de travail aient terminé.
# Why a prompt's Restore item is off. Case: disconnected.
agent-files-blocked-disconnected = Ensemblr n'est pas connecté à son daemon.
# Why a prompt's Restore item is off. Case: pruned.
agent-files-blocked-pruned = Ce point de contrôle n'existe plus : seuls les 200 plus récents sont conservés.
# The restore dialog's title once the restore failed.
agent-files-restore-failed = Impossible de restaurer les fichiers
# The picker's title.
agent-files-picker-title = Restaurer un point de contrôle
# The picker's line under its title.
agent-files-picker-note = Chaque tour enregistre les fichiers de l'espace de travail à son début. Choisissez le tour avant lequel revenir.
# The picker with nothing to list.
agent-files-picker-empty = Aucun point de contrôle pour l'instant. Ensemblr en enregistre un au début de chaque tour.
# A backup's line in the picker: the files as they were before a restore.
agent-files-backup = Vos fichiers avant une restauration
# A checkpoint whose chat is gone.
agent-files-no-chat = Une discussion fermée
# How long ago, in the picker's words.
agent-files-ago-just-now = à l'instant
# How long ago, in the picker's words.
agent-files-ago-minutes = il y a { $minutes } min
# How long ago, in the picker's words.
agent-files-ago-hours = il y a { $hours } h
# How long ago, in the picker's words.
agent-files-ago-yesterday = hier
# How long ago, in the picker's words.
agent-files-ago-days = il y a { $days } jours
# `files` files.
agent-files-count-files = { $files ->
        [one] { $files } fichier
       *[other] { $files } fichiers
    }
# The restore dialog's title.
agent-files-restore-title-some = Restaurer les fichiers avant « { $prompt } » ?
# The restore dialog's title. Case: none.
agent-files-restore-title-none = Restaurer les fichiers avant ce tour ?
# The dialog's heading over the files.
agent-files-files-change-none = Aucune modification de fichier : les fichiers sont inchangés.
# The dialog's heading over the files.
agent-files-files-change = { $files ->
        [one] { $files } fichier change
       *[other] { $files } fichiers changent
    }
# The dialog's promise.
agent-files-backup-note = Vos fichiers actuels sont d'abord enregistrés comme point de contrôle, vous pourrez donc annuler.
# The commits since the checkpoint, which stay.
agent-files-commits-since = { $commits ->
        [one] { $commits } commit fait depuis est conservé ; ses modifications apparaîtront comme non indexées.
       *[other] { $commits } commits faits depuis sont conservés ; leurs modifications apparaîtront comme non indexées.
    }
# What a restore does to one file. Case: remove.
agent-files-undo-remove = supprimé
# What a restore does to one file. Case: revert.
agent-files-undo-revert = rétabli
# What a restore does to one file. Case: bring-back.
agent-files-undo-bring-back = récupéré
# The checkbox under the files.
agent-files-branch = Créer aussi une branche de la conversation ici
# Asks the daemon again after a load failed.
agent-files-retry = Réessayer
# The dialog's Cancel.
agent-files-cancel = Annuler
# The dialog's confirm.
agent-files-restore = Restaurer les fichiers
# The confirm while the restore runs.
agent-files-restoring = Restauration…
# The toast once it's done.
agent-files-restored = { $files ->
        [one] { $files } fichier restauré. Les fichiers d'avant sont dans un point de contrôle.
       *[other] { $files } fichiers restaurés. Les fichiers d'avant sont dans un point de contrôle.
    }
