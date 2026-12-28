## The merge and discard dialogs, and what a merge did.

# The summary's labels.
review-dialogs-checks = Comprobaciones

# Unresolved comments.
review-dialogs-comments = Comentarios

# Open todos.
review-dialogs-todos = Tareas pendientes

# What follows.
review-dialogs-after = Después de fusionar

# The branches.
review-dialogs-branch = Rama

# Deleting a comment.
review-dialogs-delete-comment-title = ¿Eliminar este comentario?

# What goes with it.
review-dialogs-delete-comment-body = También se eliminarán las respuestas. Esta acción es irreversible.

# How.
review-dialogs-method = Método
# The merge dialog's Method row on GitLab: the project's merge method, which no per-merge choice changes. $method is merge-commit, semi-linear (a merge commit, only after a rebase) or fast-forward.
review-dialogs-gitlab-method = { $method ->
    [merge-commit] Commit de fusión
    [semi-linear] Commit de fusión, con rebase previo
   *[fast-forward] Avance rápido
}
# The merge dialog's squash toggle (GitLab): squash the commits into one.
review-dialogs-squash = Combinar commits (squash)
# Beside the squash toggle when the project's settings make it always squash.
review-dialogs-squash-always = Este repositorio siempre combina los commits.
# Beside the squash toggle when the project's settings never allow a squash.
review-dialogs-squash-never = Este repositorio no combina los commits.

# The card's step.
review-dialogs-card-done = La tarjeta pasa a Completado.

# The override, with its warning.
review-dialogs-override = Fusionar de todos modos. GitHub aún puede rechazar la fusión.

# Merge.
review-dialogs-merge = Fusionar

# While it merges.
review-dialogs-merging = Fusionando…

# The discard confirm while the discard runs.
review-dialogs-discarding = Descartando…

# The summary is on its way.
review-dialogs-preparing = Consultando a { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la plataforma
} qué implicaría la fusión…

# The discard dialog's title once it couldn't ask: the daemon is gone.
review-dialogs-discard-failed = No se pudieron descartar los cambios

# The discard dialog's button while it asks for the counts; keep it short.
review-dialogs-discard = Descartar

# The merge dialog's title once its summary couldn't be made.
review-dialogs-merge-failed = No se pudo preparar la fusión

# The same, leading the reason under Merge… in Checks.
review-dialogs-merge-failed-line = No se pudo preparar la fusión.

# The files changed between the preview and the confirm.
review-dialogs-stale = Los archivos cambiaron desde que abriste esta ventana. Estos son los cambios que se descartarán ahora.

# The merge dialog's title. $number is the pull request's number.
review-dialogs-merge-title = { $forge ->
    [gitlab] Fusionar solicitud de fusión !{ $number }
   *[other] Fusionar pull request #{ $number }
}

# A merge method in the dialog: squash the commits into one.
# Same as English.
review-dialogs-method-squash = Squash

# A merge method in the dialog: a merge commit.
review-dialogs-method-merge = Commit de fusión

# A merge method in the dialog: rebase.
# Same as English.
review-dialogs-method-rebase = Rebase

# The merge summary's Comments row when no comment is unresolved.
review-dialogs-comments-none = Todos resueltos

# The merge summary's Comments row. $count is the number of unresolved comments.
review-dialogs-comments-count = { $count } sin resolver

# The merge summary's Todos row when every todo is done.
review-dialogs-todos-none = Todas completadas

# The merge summary's Todos row. $count is the number of open todos.
review-dialogs-todos-count = Pendientes: { $count }

# Why a pull request can't merge: it is a draft.
review-dialogs-blocker-draft = Está en borrador. Márcala como lista primero.

# Why a pull request can't merge: checks fail. $names is a comma-separated list of check names.
review-dialogs-blocker-checks-failing = Fallidas: { $names }.

# Why a pull request can't merge: checks are still running. $count is how many.
review-dialogs-blocker-checks-pending = { $count ->
    [one] Sigue en curso { $count } comprobación.
   *[other] Siguen en curso { $count } comprobaciones.
}

# Why a pull request can't merge: it conflicts with its base.
review-dialogs-blocker-conflicts = { $forge ->
    [gitlab] Hay conflictos con la rama de destino y GitLab rechazará la fusión.
    [github] Hay conflictos con la base y GitHub rechazará la fusión.
   *[other] Hay conflictos con la base y la plataforma rechazará la fusión.
}

# Why a pull request can't merge: it isn't open.
review-dialogs-blocker-not-open = La pull request no está abierta.

# A line in the merge summary: the issue the pull request closes. $url is the issue's address.
review-dialogs-closes = Cierra { $url }.

# A line in the merge summary: further issues the merge also closes. $names is a comma-separated list of issue keys.
review-dialogs-closing-closes = También cierra { $names }.

# A sentence in the post-merge toast: the further issues that were closed. $names is a comma-separated list of issue keys.
review-dialogs-closing-closed = También se cerraron: { $names }.

# The merge summary and toast: further issues that were completed or canceled already. $names is a comma-separated list.
review-dialogs-closing-already-done = Ya completadas: { $names }.

# The merge summary and toast: further issues left open because the repository's Issue links don't take them. $names is a comma-separated list.
review-dialogs-closing-out-of-scope = No están entre lo elegido en { settings-pane-issues } para este repositorio, así que siguen abiertas: { $names }.

# The merge summary and toast: further issues past the limit. $limit is the limit, $names a comma-separated list.
review-dialogs-closing-over-limit = Superan el límite de { $limit } incidencias, así que siguen abiertas: { $names }.

# The merge summary and toast: keys more than one connected account knows. $names is a comma-separated list.
review-dialogs-closing-ambiguous = Están en más de una cuenta conectada, así que siguen abiertas: { $names }.

# The merge summary and toast: keys or pages no connected account knows. $names is a comma-separated list.
review-dialogs-closing-not-found = No se encontraron en ninguna cuenta conectada: { $names }.

# The merge summary: further issues that couldn't be checked before the merge. $names is a comma-separated list, $reason says why.
review-dialogs-closing-unread = No se pudieron comprobar, así que siguen abiertas: { $names }. { $reason ->
    [not-connected] No les corresponde exactamente una cuenta conectada.
    [sign-in] Vuelve a iniciar sesión en la cuenta del gestor de incidencias.
    [refused] El gestor de incidencias rechazó el acceso.
    [rate-limited] El gestor de incidencias está limitando las solicitudes.
    [unreachable] No se pudo conectar con el gestor de incidencias.
    [rejected] El gestor de incidencias no aceptó el cambio.
    [no-done-state] No hay ningún estado de completado al que moverlas.
    [timed-out] Se agotó el tiempo.
   *[other] Consulta el registro de Ensemblr.
}

# A sentence in the post-merge toast: further issues that couldn't be closed. $names is a comma-separated list, $reason says why.
review-dialogs-closing-failed = No se pudieron cerrar: { $names }. { $reason ->
    [not-connected] No les corresponde exactamente una cuenta conectada.
    [sign-in] Vuelve a iniciar sesión en la cuenta del gestor de incidencias.
    [refused] El gestor de incidencias rechazó el acceso.
    [rate-limited] El gestor de incidencias está limitando las solicitudes.
    [unreachable] No se pudo conectar con el gestor de incidencias.
    [rejected] El gestor de incidencias no aceptó el cambio.
    [no-done-state] No hay ningún estado de completado al que moverlas.
    [timed-out] Se agotó el tiempo.
   *[other] Consulta el registro de Ensemblr.
}

# The merge summary and toast: how many further issues past the named ones stay open. $count is the number.
review-dialogs-closing-unnamed = { $count ->
    [one] { $count } incidencia más sigue abierta.
   *[other] { $count } incidencias más siguen abiertas.
}

# The merge summary on the local base branch: it will be fast-forwarded. $base is the branch name.
review-dialogs-base-fast-forward = La rama local { $base } avanzará sin crear un commit de fusión.

# The merge summary on the local base branch: already up to date. $base is the branch name.
review-dialogs-base-up-to-date = La rama local { $base } ya está al día.

# The merge summary on the local base branch: it has its own commits. $base is the branch name.
review-dialogs-base-diverged = La rama local { $base } tiene commits propios y se conserva tal cual.

# The merge summary on the local base branch: checked out in another worktree. $base is the branch name.
review-dialogs-base-checked-out-elsewhere = La rama local { $base } está activa en otro árbol de trabajo y se conserva tal cual.

# The merge summary on the local base branch: the setting is off. $base is the branch name.
review-dialogs-base-disabled = La rama local { $base } se conserva según la configuración.

# The merge summary on the local base branch: it has no upstream. $base is the branch name.
review-dialogs-base-no-upstream = La rama local { $base } no tiene rama de seguimiento.

# The merge summary on the local base branch: not known until the merge. $base is the branch name.
review-dialogs-base-unknown = Después de fusionar se verá si se puede actualizar la rama local { $base }.

# The merge dialog's line, and a toast sentence: the Workspace is archived.
review-dialogs-archive-yes = Se archiva el espacio de trabajo.

# The merge dialog's line: the Workspace stays open.
review-dialogs-archive-no = El espacio de trabajo queda abierto.

# A toast: the pull request joined the merge queue. $number is its number.
review-dialogs-merged-queued = { $forge ->
    [gitlab] La solicitud de fusión !{ $number } entró en el tren de fusión. Los demás pasos se completarán cuando se fusione.
   *[other] La pull request #{ $number } entró en la cola de fusión. Los demás pasos se completarán cuando se fusione.
}

# The first sentence of the toast after a merge. $number is the pull request's number. Later sentences are appended after a space.
review-dialogs-merged = { $forge ->
    [gitlab] Se fusionó la solicitud !{ $number }.
   *[other] Se fusionó la PR #{ $number }.
}

# A sentence in the post-merge toast: the linked issue was closed.
review-dialogs-issue-closed = Se cerró su incidencia.

# A sentence in the post-merge toast: the linked issue was already done.
review-dialogs-issue-already-done = Su incidencia ya estaba completada.

# A sentence in the post-merge toast: the issue stayed open, with no reason on record (an old merge).
review-dialogs-issue-deferred = Su incidencia se quedó abierta.

# A sentence in the post-merge toast: the Linear issue stayed open because its account isn't connected.
review-dialogs-issue-unconnected-linear = Su incidencia de Linear se quedó abierta: no hay ninguna cuenta de Linear conectada para ella.

# A sentence in the post-merge toast: the Kaneo issue stayed open because no account, or more than one, matches it.
review-dialogs-issue-unconnected-kaneo = Su incidencia de Kaneo se quedó abierta: no le corresponde exactamente una cuenta de Kaneo conectada.

# A sentence in the post-merge toast: the issue couldn't be closed.
review-dialogs-issue-failed = No se pudo cerrar su incidencia. Consulta el registro de Ensemblr.

# A sentence in the post-merge toast: the local base was fast-forwarded.
review-dialogs-local-base-fast-forwarded = La rama base local avanzó sin crear un commit de fusión.

# A sentence in the post-merge toast: the local base has its own commits.
review-dialogs-local-base-diverged = La rama base local tiene commits propios y se conservó tal cual.

# A sentence in the post-merge toast: the base's checkout has changes.
review-dialogs-local-base-blocked = La rama base local no pudo avanzar porque su árbol de trabajo tiene cambios.

# A sentence in the post-merge toast: the base is checked out elsewhere.
review-dialogs-local-base-elsewhere = La rama base local está activa en otro árbol de trabajo y se conservó tal cual.

# A sentence in the post-merge toast: the base couldn't be updated.
review-dialogs-local-base-unavailable = No se pudo actualizar la rama base local. Consulta el registro de Ensemblr.

# A sentence in the post-merge toast: the base has no upstream.
review-dialogs-local-base-no-upstream = La rama base local no tiene rama de seguimiento.

# The discard dialog's title for every uncommitted change.
review-dialogs-discard-title-all = ¿Descartar todos los cambios sin commit?

# The discard dialog's title for one file. $file is its path.
review-dialogs-discard-title-file = ¿Descartar los cambios de { $file }?

# The discard dialog's body when there is nothing to discard.
review-dialogs-discard-body-nothing = No hay nada que descartar.

# The discard dialog's body: tracked files go back to the last commit. $count is how many.
review-dialogs-discard-body-tracked = Restaura { $count ->
    [one] { $count } archivo
   *[other] { $count } archivos
} al último commit. Esta acción es irreversible.

# The discard dialog's body: untracked files are deleted. $count is how many.
review-dialogs-discard-body-untracked = Elimina { $count ->
    [one] { $count } archivo
   *[other] { $count } archivos
} sin seguimiento en Git. Esta acción es irreversible.

# The discard dialog's body: tracked files revert, untracked ones are deleted. $tracked and $untracked are the counts.
review-dialogs-discard-body-both = Restaura { $tracked ->
    [one] { $tracked } archivo
   *[other] { $tracked } archivos
} al último commit y elimina { $untracked ->
    [one] { $untracked } archivo
   *[other] { $untracked } archivos
} sin seguimiento en Git. Esta acción es irreversible.

# The agents that work in the Workspace while a discard is asked. $count is how many.
review-dialogs-running = { $count ->
    [one] Hay un agente trabajando en este espacio de trabajo y puede volver a escribir.
   *[other] Hay { $count } agentes trabajando en este espacio de trabajo y pueden volver a escribir.
}

# The discard dialog's confirm button. $count is the number of files.
review-dialogs-discard-button = Descartar { $count ->
    [one] { $count } archivo
   *[other] { $count } archivos
}
