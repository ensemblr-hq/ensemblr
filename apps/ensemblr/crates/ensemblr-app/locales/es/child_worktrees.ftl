## Child worktrees' words (phase 21, ADR 0205, 0206, 0208): what the mark in.

# A button's label: throws the child away, keeping a snapshot.
child-worktrees-discard = Descartar

# A row menu's item: merges the row's worktree back into the root.
child-worktrees-row-merge = Fusionar con la raíz

# A row menu's item: throws the row's worktree away, after asking.
child-worktrees-row-discard = Descartar árbol de trabajo…

# A row menu's item: a terminal in the row's worktree.
child-worktrees-row-terminal = Abrir terminal aquí

# A row menu's item: shows the row's worktree folder.
child-worktrees-row-reveal = Mostrar carpeta

# Why a row menu's terminal can't open: the daemon hasn't said where the
# worktree is.
child-worktrees-no-folder = Aún no se conoce la carpeta de este árbol de trabajo

# Why a row menu's Reveal can't run: the folder is on another computer.
child-worktrees-folder-elsewhere = La carpeta de este árbol de trabajo está en otro equipo

# A mark's tooltip, its state line: the child that is cut and idle.
child-worktrees-mark-idle = Sin actividad ni commits por delante de la raíz

# A mark's state line: a Session works in the child.
child-worktrees-mark-working = Hay un agente trabajando aquí

# A mark's state line: commits wait to merge, nothing runs.
child-worktrees-mark-ready = Listo para fusionar

# A mark's state line: the last merge back was refused for conflicts.
child-worktrees-mark-conflicts = La última fusión con la raíz tuvo conflictos

# A mark's state line: merged back into the root.
child-worktrees-mark-merged = Fusionado con la raíz

# A mark's state line: discarded.
child-worktrees-mark-discarded = Descartado

# The confirm before a discard: what happens to the work.
child-worktrees-discard-body = Se cierran sus sesiones y se elimina su árbol de trabajo. Git conserva el trabajo en una referencia. Los archivos que git ignora no van en ella y se eliminan.

# The new chat's dialog: its title.
child-worktrees-new-chat-title = Nuevo chat en un árbol de trabajo secundario

# The new chat's dialog: its name field's note.
child-worktrees-new-chat-note = Nombre del árbol de trabajo. La rama se crea desde el commit actual de la raíz.

# The new chat's dialog: its button.
child-worktrees-new-chat-ok = Crear y abrir chat

# The merge picker's title.
child-worktrees-merge-title = Fusionar un árbol de trabajo

# The discard picker's title.
child-worktrees-discard-pick-title = Descartar un árbol de trabajo

# The terminal picker's title.
child-worktrees-terminal-pick-title = Abrir una terminal en un árbol de trabajo

# The reveal picker's title.
child-worktrees-reveal-pick-title = Mostrar la carpeta de un árbol de trabajo

# The pickers' note when the Workspace has no live child.
child-worktrees-no-children = Este espacio de trabajo no tiene árboles de trabajo secundarios.

# The worktree picker's tooltip, on All files and Changes.
child-worktrees-picker-tip = Elige el árbol de trabajo cuyos archivos y cambios quieres ver

# The worktree picker's entry and label for the root worktree.
child-worktrees-picker-root = Raíz

# The confirm before a discard: its title. $name is the Child worktree's name.
child-worktrees-discard-title = ¿Descartar { $name }?

# The confirm before a Merge Back: its title. $name is the Child worktree's name.
child-worktrees-merge-confirm-title = ¿Fusionar { $name } con la raíz?

# The confirm before a Merge Back: what is deleted and what stays.
child-worktrees-merge-confirm-body = Ensemblr quita el árbol de trabajo hijo después de fusionarlo. Los archivos que git ignora en él, como .env, se eliminan. El espacio de trabajo conserva .context.

# A mark's drift, one part: commits the child is ahead of the root. Parts are joined with ' · '.
child-worktrees-drift-ahead = { $count } por delante

# A mark's drift, one part: commits the child is behind the root.
child-worktrees-drift-behind = { $count } por detrás

# A mark's drift when the child and the root are level.
child-worktrees-drift-level = Al día con la raíz

# A mark's uncommitted files. $count is how many.
child-worktrees-uncommitted = { $count ->
    [one] { $count } archivo sin commit
   *[other] { $count } archivos sin commit
}

# The line after a refusal's file list when it was cut. $count is how many files the list leaves out.
child-worktrees-more-line = y { $count } más

# Why merging back was refused: git is too old.
child-worktrees-refusal-git-too-old = La fusión con la raíz requiere Git 2.38 o posterior. Este equipo tiene una versión anterior.

# Why merging back was refused: the root worktree has no branch checked out.
child-worktrees-refusal-root-detached = El árbol de trabajo raíz no está en una rama. Cambia a una rama en él y luego fusiona.

# Why merging back was refused: agents still work in the child. $count is how many.
child-worktrees-refusal-child-busy = { $count ->
    [one] Todavía hay un agente trabajando en este árbol de trabajo. Detenlo antes de fusionar.
   *[other] Todavía hay { $count } agentes trabajando en este árbol de trabajo. Detenlos antes de fusionar.
}

# Why merging back was refused: the child has uncommitted changes. A file list follows.
child-worktrees-refusal-child-dirty = Este árbol de trabajo tiene cambios sin commit. Crea un commit con ellos o descártalos y luego fusiona.

# Why merging back was refused: the child has no new commits.
child-worktrees-refusal-nothing-to-merge = No hay nada que fusionar. Todos los commits de este árbol ya están en la raíz.

# Why merging back was refused: it would conflict. A file list follows.
child-worktrees-refusal-conflicts = La fusión provocaría conflictos. No se aplicaron cambios. Estos archivos difieren en ambos árboles.

# Why merging back was refused: the root worktree has uncommitted changes. A file list follows.
child-worktrees-refusal-root-dirty = El árbol de trabajo raíz tiene cambios sin commit. Crea un commit con ellos o descártalos y luego fusiona.

# Why merging back was refused: the child is already merged or discarded.
child-worktrees-refusal-not-live = Este árbol de trabajo ya se fusionó o se descartó.

# What a cut says when the root's uncommitted files stayed behind. $count is how many.
child-worktrees-cut-without = { $count ->
    [one] Creado desde el último commit. Quedó { $count } archivo sin commit en la raíz.
   *[other] Creado desde el último commit. Quedaron { $count } archivos sin commit en la raíz.
}

# A toast: the worktree couldn't be cut. $message is the daemon's reason.
child-worktrees-failure-cut-refused = No se pudo crear el árbol de trabajo: { $message }

# A toast: the worktree no longer exists.
child-worktrees-failure-not-found = El árbol de trabajo ya no está disponible.
