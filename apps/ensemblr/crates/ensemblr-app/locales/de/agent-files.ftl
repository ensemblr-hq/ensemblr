## Builder C's words (phase 11): the attach-and-link button and its menu, the linked row, the offer to link a folder outside the Workspace, the prompt's Restore item, the checkpoint picker, and the restore dialog.

# The attach-and-link button's tooltip.
agent-files-menu = Ordner oder Zusammenfassung anhängen oder Ordner verknüpfen
# The attach-and-link button's label while no directory is linked.
agent-files-add = Ordner hinzufügen
# The menu's heading over the directories linked lately.
agent-files-recent = Zuletzt
# The menu's heading over the Workspace's saved Session summaries, shown only when there is one to attach.
agent-files-summaries = Zusammenfassungen
# A summary's row: its title and when it was saved.
agent-files-summary-row = { $title } · { $ago }
# The menu's Recent heading with nothing under it.
agent-files-no-recent = Noch keine Ordner verknüpft
# The folder picker's accept button for Attach Folder….
agent-files-pick-attach = Anhängen
# The folder picker's accept button for Link Directory….
agent-files-pick-link = Verknüpfen
# The linked row's label.
agent-files-linked = Verknüpft
# The linked row's tooltip: what a link lets the agent do, and what it doesn't hold back (ADR 0109).
agent-files-linked-tooltip = Der Agent kann diese Ordner lesen. Seine Datei-Tools haben dort nur Lesezugriff. Shell-Befehle können dort schreiben. Ob Sie vorher gefragt werden, hängt vom Berechtigungsmodus ab.
# The linked row while a turn runs and the change waits.
agent-files-pending = Gilt beim nächsten Senden
# A linked directory's remove button.
agent-files-unlink = Trennen
# The offer's button.
agent-files-link-it = Ordner verknüpfen
# The offer's dismiss button.
agent-files-dismiss = Verwerfen
# The offer beside a folder the Workspace doesn't hold.
agent-files-outside = { $path } liegt außerhalb dieses Workspace.
# A prompt's menu item.
agent-files-restore-item = Dateien auf Stand vor diesem Turn zurücksetzen…
# Why a prompt's Restore item is off. Case: turns-running.
agent-files-blocked-turns-running = Warten Sie, bis die Agenten dieses Workspace fertig sind.
# Why a prompt's Restore item is off. Case: disconnected.
agent-files-blocked-disconnected = Ensemblr ist nicht mit seinem Daemon verbunden.
# Why a prompt's Restore item is off. Case: pruned.
agent-files-blocked-pruned = Dieser Checkpoint existiert nicht mehr: Nur die neuesten 200 bleiben erhalten.
# The restore dialog's title once the restore failed.
agent-files-restore-failed = Dateien konnten nicht zurückgesetzt werden
# The picker's title.
agent-files-picker-title = Checkpoint wiederherstellen
# The picker's line under its title.
agent-files-picker-note = Jeder Turn sichert die Dateien des Workspace beim Start. Wählen Sie den Turn, vor den Sie zurückwollen.
# The picker with nothing to list.
agent-files-picker-empty = Noch keine Checkpoints. Beim Start jedes Turns wird einer gesichert.
# A backup's line in the picker: the files as they were before a restore.
agent-files-backup = Ihre Dateien vor einer Wiederherstellung
# A checkpoint whose chat is gone.
agent-files-no-chat = Ein geschlossener Chat
# How long ago, in the picker's words.
agent-files-ago-just-now = gerade eben
# How long ago, in the picker's words.
agent-files-ago-minutes = vor { $minutes } Min.
# How long ago, in the picker's words.
agent-files-ago-hours = vor { $hours } Std.
# How long ago, in the picker's words.
agent-files-ago-yesterday = gestern
# How long ago, in the picker's words.
agent-files-ago-days = vor { $days } Tagen
# `files` files.
agent-files-count-files = { $files ->
        [one] { $files } Datei
       *[other] { $files } Dateien
    }
# The restore dialog's title.
agent-files-restore-title-some = Dateien auf Stand vor „{ $prompt }“ zurücksetzen?
# The restore dialog's title. Case: none.
agent-files-restore-title-none = Dateien auf Stand vor diesem Turn zurücksetzen?
# The dialog's heading over the files.
agent-files-files-change-none = Die Dateien sind unverändert.
# The dialog's heading over the files.
agent-files-files-change = { $files ->
        [one] { $files } Datei ändert sich
       *[other] { $files } Dateien ändern sich
    }
# The dialog's promise.
agent-files-backup-note = Ihre aktuellen Dateien werden zuerst als Checkpoint gesichert, damit Sie das rückgängig machen können.
# The commits since the checkpoint, which stay.
agent-files-commits-since = { $commits ->
        [one] { $commits } seitdem erstellter Commit bleibt; seine Änderungen erscheinen als nicht gestaged.
       *[other] { $commits } seitdem erstellte Commits bleiben; ihre Änderungen erscheinen als nicht gestaged.
    }
# What a restore does to one file. Case: remove.
agent-files-undo-remove = entfernt
# What a restore does to one file. Case: revert.
agent-files-undo-revert = zurückgesetzt
# What a restore does to one file. Case: bring-back.
agent-files-undo-bring-back = wiederhergestellt
# The checkbox under the files.
agent-files-branch = Unterhaltung hier ebenfalls verzweigen
# Asks the daemon again after a load failed.
agent-files-retry = Erneut versuchen
# The dialog's Cancel.
agent-files-cancel = Abbrechen
# The dialog's confirm.
agent-files-restore = Dateien zurücksetzen
# The confirm while the restore runs.
agent-files-restoring = Setzt zurück…
# The toast once it's done.
agent-files-restored = { $files ->
        [one] { $files } Datei zurückgesetzt. Die früheren Dateien liegen in einem Checkpoint.
       *[other] { $files } Dateien zurückgesetzt. Die früheren Dateien liegen in einem Checkpoint.
    }
