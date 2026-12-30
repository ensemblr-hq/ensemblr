## Settings, Memory: what agents remember (ADR 0318).

# Over the list in Settings, Memory, while the Shared memory switch is off.
memory-off = La memoria compartida está desactivada. Cada agente usa la suya y no lee ni cambia lo que aparece aquí.

# Button that adds a memory.
memory-add = Añadir

# Title of the dialog that adds a memory.
memory-add-title = Añadir recuerdo

# Title of the dialog that edits a memory.
memory-edit-title = Editar recuerdo

# Button that saves the dialog.
memory-save = Guardar

# Label of the field with a short name of the memory.
memory-name = Nombre

# Label of the picker of the kind of memory.
memory-type = Tipo

# Label of the field with one line about the memory.
memory-description = Descripción

# Label of the field with the memory’s full text.
memory-text = Texto

# Label of the picker of where a memory applies.
memory-place = Se aplica a

# A group title and a choice: memories that every repository gets.
memory-all = Todos los repositorios

# Shown before the list arrives.
memory-loading = Cargando…

# Group title when the repository’s Project was removed.
memory-removed-project = Proyecto eliminado

# Menu item that opens the edit dialog.
memory-edit = Editar

# Menu item and button that moves memories elsewhere.
memory-move = Mover a…

# Menu item and button that deletes a memory.
memory-delete = Eliminar

# Title of the question before a memory is deleted.
memory-delete-title = ¿Eliminar este recuerdo?

# Button that moves the memories.
memory-move-button = Mover

# What a picker shows before a place is chosen.
memory-choose = Elegir…

# A type of memory: about the user.
memory-kind-user = Sobre ti

# A type of memory: how to work, from a correction.
memory-kind-feedback = Indicación

# A type of memory: about the work in a repository.
memory-kind-project = Proyecto

# A type of memory: where to look something up.
memory-kind-reference = Referencia

# A row’s second line: $kind is the type, $by who saved it.
memory-row-line = { $kind } · { $by }

# What a screen reader calls a row’s menu button. $name is the memory’s name.
memory-actions-for = Acciones de { $name }

# Title of the Move dialog. $count is how many memories move.
memory-move-title = { $count ->
    [one] Mover recuerdo
   *[other] Mover { $count } recuerdos
}

# Why a change failed.
memory-failure-gone = Este recuerdo se ha eliminado o movido.

# Why a save failed.
memory-failure-name = El nombre es una línea de 255 caracteres como máximo.

# Why a save failed.
memory-failure-description = La descripción es una línea de 1000 caracteres como máximo.

# Why a save failed.
memory-failure-text = El texto no puede estar vacío ni superar los 16 KB.

# Why a save failed.
memory-failure-secret = Parece que contiene un secreto o un token. Quítalo y vuelve a guardar.

# Shown in place of the list when nothing is remembered for all repositories.
memory-empty-all = Todavía no hay nada para todos los repositorios. Los agentes guardan aquí cuando los corriges o indicas una regla duradera.

# Shown in place of the list when nothing is remembered about this repository.
memory-empty-repository = Todavía no hay nada sobre este repositorio.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = Sin ordenar

# Under the Unsorted title.
memory-unsorted-line = Los agentes los encuentran al buscar, así que ordenarlos es opcional.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count ->
    [one] { $count } recuerdo
   *[other] { $count } recuerdos
}

# What follows deleting a memory.
memory-delete-line = Los agentes dejarán de leerlo.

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
