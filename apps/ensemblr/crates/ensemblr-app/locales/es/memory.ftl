## Settings, Memory: what agents remember (ADR 0318).

# Label of the Shared memory switch.
memory-switch = Memoria compartida

# Under that label: what the switch does.
memory-switch-line = Claude Code, Codex y Pi comparten una sola memoria en toda tu flota. Si la desactivas, cada uno vuelve a usar la suya.

# Under the switch while it is off.
memory-restart = Los chats que ya están en marcha la siguen usando hasta que se reinician.

# On a repository’s page while the switch is off.
memory-off = La memoria compartida está desactivada.

# In place of an empty list under All repositories while the switch is off.
memory-nothing = Todavía no hay nada.

# Button that adds a memory.
memory-add = Añadir

# Title of the dialog that adds a memory.
memory-add-title = Añadir recuerdo

# Title of the dialog that edits a memory.
memory-edit-title = Editar recuerdo

# Button that saves the dialog.
memory-save = Guardar

# Label of the field with one line that says what to remember.
memory-summary = Resumen

# What the empty Summary field shows.
memory-summary-hint = ¿Qué deben recordar los agentes?

# Label of the field with the memory’s full text.
memory-details = Detalles (opcional)

# What the empty Details field shows.
memory-details-hint = ¿Qué más deben saber los agentes?

# Label of the picker of where a memory applies.
memory-place = Se aplica a

# A group title and a choice: memories that every repository gets.
memory-all = Todos los repositorios

# The choice and the timeline word for the repository at hand.
memory-this-repository = Este repositorio

# On a repository’s page while no repository is picked.
memory-no-repository = No hay ningún repositorio elegido.

# Shown before the list arrives.
memory-loading = Cargando…

# Menu item that opens the edit dialog.
memory-edit = Editar

# Menu item and button that moves memories elsewhere.
memory-move = Mover a…

# Menu item and button that deletes a memory.
memory-delete = Eliminar

# Title of the question before a memory is deleted.
memory-delete-title = ¿Eliminar este recuerdo?

# What a screen reader calls a row’s menu button. $name is the memory’s summary.
memory-actions-for = Acciones de { $name }

# Why a change failed.
memory-failure-gone = Este recuerdo se ha eliminado o movido.

# Why a save failed.
memory-failure-description = El resumen es una línea de 1000 caracteres como máximo.

# Why a save failed.
memory-failure-text = Los detalles no pueden superar los 16 KB.

# Why a save failed.
memory-failure-secret = Parece que contiene un secreto o un token. Quítalo y vuelve a guardar.

# Shown in place of the list when nothing is remembered there.
memory-empty = Todavía no hay nada. Los agentes guardan aquí cuando los corriges o indicas una regla duradera.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = Sin ordenar

# Under the Unsorted title: where these came from, and that sorting them is optional.
memory-unsorted-line = De carpetas antiguas de Claude Code que no corresponden a ningún repositorio. Los agentes los encuentran al buscar, así que puedes dejarlos aquí.

# The same line while the Shared memory switch is off.
memory-unsorted-line-off = De carpetas antiguas de Claude Code que no corresponden a ningún repositorio.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count ->
    [one] { $count } recuerdo
   *[other] { $count } recuerdos
}

# Who saved a row and when: $who is a product name such as Claude Code, or memory-you; $when such as "2 days ago".
memory-by = { $who }, { $when }

# The user, as the one who saved a memory.
memory-you = Tú

# Who saved a row that was brought in from a Harness’s own memory files.
memory-imported = Importado

# Shown when the daemon that keeps the memories doesn’t answer.
memory-unanswered = El daemon de Ensemblr no responde, así que no se pueden leer ni cambiar los recuerdos.

# What a screen reader calls a group’s Move to… button. $folder is its name.
memory-move-folder = Mover todo lo de { $folder }
