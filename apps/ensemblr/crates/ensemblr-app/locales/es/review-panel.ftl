## The right panel's words: its tabs, All files, Changes and Go to File.

# The source menu's first two items.
review-panel-all-changes = Todos los cambios

# The uncommitted changes, as the source menu names them.
review-panel-uncommitted = Cambios sin commit

# The source menu's group of commits.
# Same as English.
review-panel-commits = Commits

# The uncommitted changes, on the strip's chip that leaves them.
review-panel-uncommitted-short = Sin commit

# The source menu's button.
review-panel-choose-source = Elegir qué cambios mostrar

# The chip that goes back to All changes.
review-panel-show-all = Mostrar todos los cambios

# The grouping toggle, while the list is flat.
review-panel-group-by-folder = Agrupar por carpeta

# The grouping toggle, while the list is by folder.
review-panel-show-as-list = Mostrar como lista

# The Agents tab's toggle, while closed agents are hidden.
review-panel-show-closed-agents = Mostrar agentes cerrados

# The Agents tab's toggle, while closed agents show.
review-panel-hide-closed-agents = Ocultar agentes cerrados

# The same toggle beside the count of closed agents: hides them.
review-panel-hide = Ocultar

# The same toggle beside the count of closed agents: shows them.
review-panel-show = Mostrar

# How many of the Workspace's agents are closed.
review-panel-closed-agents = { $count ->
    [0] Ningún agente cerrado
    [one] { $count } agente cerrado
   *[other] { $count } agentes cerrados
}

# What the banner offers.
review-panel-operation-next = Resuelve los conflictos para continuar o pídeselo al agente.

# The list is on its way.
review-panel-loading = Leyendo los cambios…

# A large folder: it doesn't open by itself.
review-panel-large = Carpeta grande. Ábrela para ver el contenido.

# The worktree's first page is on its way.
review-panel-listing = Enumerando…

# An open folder that holds nothing.
review-panel-empty-folder = Esta carpeta está vacía.

# An empty worktree.
review-panel-empty-worktree = Este árbol de trabajo está vacío.

# Go to File's field.
review-panel-search-placeholder = Ir a archivo

# All files' tool, which opens Go to File.
review-panel-go-to-file = Ir a archivo

# Nothing matched.
review-panel-no-match = No hay archivos que coincidan.

# The index is still being built.
review-panel-indexing = El árbol de trabajo todavía se está indexando. Puede haber más coincidencias en breve.

# The panel with nothing to show: no Workspace.
review-panel-no-workspace = Selecciona un espacio de trabajo para revisar sus cambios.

# A row's Viewed toggle on a file already viewed: what clicking it does.
review-panel-mark-not-viewed = Marcar como no visto

# A row's Viewed toggle on a file not yet viewed: what clicking it does.
review-panel-mark-viewed = Marcar como visto

# The heading over the conflicted files.
review-panel-group-conflicts = Conflictos

# The heading over the changed files.
review-panel-group-changes = Cambios

# A file's status as one letter, which carries it without colour: added. Keep it to one character.
# Same as English.
review-panel-letter-added = A

# A file's status as one letter: untracked. Keep it to one character.
# Same as English.
review-panel-letter-untracked = U

# A file's status as one letter: modified. Keep it to one character.
# Same as English.
review-panel-letter-modified = M

# A file's status as one letter: deleted. Keep it to one character.
# Same as English.
review-panel-letter-deleted = D

# A file's status as one letter: renamed. Keep it to one character.
# Same as English.
review-panel-letter-renamed = R

# A file's status as one letter: conflicted. Keep it to one character.
# Same as English.
review-panel-letter-conflicted = !

# A file's status in words, the letter's tooltip and accessible name: added.
review-panel-status-added = Agregado

# A file's status in words: not tracked by git yet.
review-panel-status-untracked = Sin seguimiento

# A file's status in words: modified.
review-panel-status-modified = Modificado

# A file's status in words: deleted.
review-panel-status-deleted = Eliminado

# A file's status in words: renamed.
review-panel-status-renamed = Renombrado

# A file's status in words: in conflict.
review-panel-status-conflicted = En conflicto

# A Changes row's accessible name. $name is the file, $status its status in words.
# Same as English.
review-panel-file-label = { $name }, { $status }

# The banner shown when a merge stopped on conflicts.
review-panel-operation-merge = Una fusión se detuvo por conflictos.

# The banner shown when a rebase stopped on conflicts.
review-panel-operation-rebase = Un rebase se detuvo por conflictos.

# The banner shown when a cherry-pick stopped on conflicts.
review-panel-operation-cherry-pick = Un cherry-pick se detuvo por conflictos.

# The banner shown when a revert stopped on conflicts.
review-panel-operation-revert = Una reversión se detuvo por conflictos.

# Why the Changes list isn't the whole of what was asked: there is no base branch.
review-panel-degraded-no-base = No se conoce la rama base. Se muestran los cambios sin commit.

# Why the Changes list isn't the whole of what was asked: the repository couldn't be read.
review-panel-degraded-unreadable = Ensemblr no pudo leer el repositorio. Se muestra la última lista disponible.

# The title of the empty state when the source shown has no changes.
review-panel-no-changes-title = Aún no hay cambios

# The line under that title.
review-panel-no-changes-line = Los cambios aparecen aquí a medida que se hacen.

# The title of the empty state when there are no uncommitted changes.
review-panel-nothing-uncommitted-title = Sin cambios pendientes de commit

# The line under that title.
review-panel-nothing-uncommitted-line = Todo está guardado en commits.

# A folder's unlisted rest. $count is how many entries are not shown.
review-panel-more = { $count } más

# What Go to File's keys do. $open and $attach are key chords such as ↵ and ⌘↵.
review-panel-search-hint = { $open } abre el archivo · { $attach } lo adjunta al chat
