## Builder C's words (phase 11): the attach-and-link button and its menu, the linked row, the offer to link a folder outside the Workspace, the prompt's Restore item, the checkpoint picker, and the restore dialog.

# The attach-and-link button's tooltip.
agent-files-menu = Adjuntar una carpeta o un resumen, o vincular un directorio
# The attach-and-link button's label while no directory is linked.
agent-files-add = Agregar carpeta
# The menu's heading over the directories linked lately.
agent-files-recent = Recientes
# The menu's heading over the Workspace's saved Session summaries, shown only when there is one to attach.
agent-files-summaries = Resúmenes
# A summary's row: its title and when it was saved.
# Same as English.
agent-files-summary-row = { $title } · { $ago }
# The menu's Recent heading with nothing under it.
agent-files-no-recent = Aún no hay directorios vinculados
# The folder picker's accept button for Attach Folder….
agent-files-pick-attach = Adjuntar
# The folder picker's accept button for Link Directory….
agent-files-pick-link = Vincular
# The linked row's label.
agent-files-linked = Vinculados
# The linked row's tooltip: what a link lets the agent do, and what it doesn't hold back (ADR 0109).
agent-files-linked-tooltip = El agente puede leer estas carpetas. Sus herramientas de archivos no pueden escribir en ellas, pero los comandos de terminal sí pueden hacerlo, salvo que el modo de permisos requiera aprobación.
# The linked row while a turn runs and the change waits.
agent-files-pending = Se aplica al enviar el próximo mensaje
# A linked directory's remove button.
agent-files-unlink = Desvincular
# The offer's button.
agent-files-link-it = Vincular directorio
# The offer's dismiss button.
agent-files-dismiss = Descartar
# The offer beside a folder the Workspace doesn't hold.
agent-files-outside = { $path } está fuera de este espacio de trabajo.
# A prompt's menu item.
agent-files-restore-item = Restaurar archivos al estado anterior a este turno…
# Why a prompt's Restore item is off. Case: turns-running.
agent-files-blocked-turns-running = Espera a que terminen los agentes de este espacio de trabajo.
# Why a prompt's Restore item is off. Case: disconnected.
agent-files-blocked-disconnected = Ensemblr no está conectado a su servicio en segundo plano.
# Why a prompt's Restore item is off. Case: pruned.
agent-files-blocked-pruned = Este punto de control ya no está disponible. Solo se conservan los 200 más recientes.
# The restore dialog's title once the restore failed.
agent-files-restore-failed = No se pudieron restaurar los archivos
# The picker's title.
agent-files-picker-title = Restaurar un punto de control
# The picker's line under its title.
agent-files-picker-note = Al empezar cada turno se guardan los archivos del espacio de trabajo. Elige el turno a cuyo estado inicial quieres volver.
# The picker with nothing to list.
agent-files-picker-empty = Aún no hay puntos de control. Se guarda uno al iniciar cada turno.
# A backup's line in the picker: the files as they were before a restore.
agent-files-backup = Tus archivos antes de una restauración
# A checkpoint whose chat is gone.
agent-files-no-chat = Un chat cerrado
# How long ago, in the picker's words.
agent-files-ago-just-now = ahora mismo
# How long ago, in the picker's words.
agent-files-ago-minutes = hace { $minutes } min
# How long ago, in the picker's words.
agent-files-ago-hours = hace { $hours } h
# How long ago, in the picker's words.
agent-files-ago-yesterday = ayer
# How long ago, in the picker's words.
agent-files-ago-days = hace { $days } días
# `files` files.
agent-files-count-files = { $files ->
        [one] { $files } archivo
       *[other] { $files } archivos
    }
# The restore dialog's title.
agent-files-restore-title-some = ¿Restaurar los archivos al estado anterior a «{ $prompt }»?
# The restore dialog's title. Case: none.
agent-files-restore-title-none = ¿Restaurar los archivos al estado anterior a este turno?
# The dialog's heading over the files.
agent-files-files-change-none = Los archivos siguen igual.
# The dialog's heading over the files.
agent-files-files-change = { $files ->
        [one] Cambiará { $files } archivo
       *[other] Cambiarán { $files } archivos
    }
# The dialog's promise.
agent-files-backup-note = Primero se guardan los archivos actuales en un punto de control para que puedas deshacer la restauración.
# The commits since the checkpoint, which stay.
agent-files-commits-since = { $commits ->
        [one] Se conserva { $commits } commit posterior. Sus cambios aparecerán sin preparar.
       *[other] Se conservan { $commits } commits posteriores. Sus cambios aparecerán sin preparar.
    }
# What a restore does to one file. Case: remove.
agent-files-undo-remove = eliminado
# What a restore does to one file. Case: revert.
agent-files-undo-revert = revertido
# What a restore does to one file. Case: bring-back.
agent-files-undo-bring-back = recuperado
# The checkbox under the files.
agent-files-branch = Crear también una rama de sesión desde aquí
# Asks the daemon again after a load failed.
agent-files-retry = Reintentar
# The dialog's Cancel.
agent-files-cancel = Cancelar
# The dialog's confirm.
agent-files-restore = Restaurar archivos
# The confirm while the restore runs.
agent-files-restoring = Restaurando…
# The toast once it's done.
agent-files-restored = { $files ->
        [one] Se restauró { $files } archivo. Los archivos anteriores están en un punto de control.
       *[other] Se restauraron { $files } archivos. Los archivos anteriores están en un punto de control.
    }
