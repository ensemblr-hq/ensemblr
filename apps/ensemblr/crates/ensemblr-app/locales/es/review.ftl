## Phase 10's words (Builder C): its commands' labels, its submenus, why a.

# File's submenu of pull request actions.
review-menu-pull-request = Pull request o solicitud de fusión

# File's submenu of Changes actions.
review-menu-changes = Cambios

# Mark Viewed's item on a file already viewed.
review-mark-not-viewed = Marcar como no visto

# Keep Preview Tab Open's item in a row's menu, which opens that row.
review-keep-open = Mantener abierto

# The command that signs GitHub's CLI in, shown in the command chip wherever
# gh isn't signed in.
# Same as English.
review-gh-sign-in = gh auth login
# The command that signs GitLab's CLI in to a host, shown in the command chip
# wherever glab isn't signed in. $host is the GitLab host, such as gitlab.com.
# Same as English.
review-glab-sign-in = glab auth login --hostname { $host }
# The command that signs GitLab's CLI in when the host isn't known.
# Same as English.
review-glab-sign-in-any = glab auth login

# The menu item that runs the search files command.
review-label-search-files = Ir a archivo…

# The menu item that runs the keep preview tab open command.
review-label-keep-preview-tab-open = Mantener abierta la vista previa

# The menu item that runs the push branch command.
review-label-push-branch = Enviar rama

# The menu item that runs the commit and push command.
review-label-commit-and-push = Crear commit y enviar

# The menu item that runs the create or update pr command.
review-label-create-or-update-pr = Crear o actualizar pull request o solicitud de fusión…

# The menu item that runs the create draft pr command.
review-label-create-draft-pr = Crear borrador de pull request o solicitud de fusión…

# The menu item that runs the create pr manually command.
review-label-create-pr-manually = Crear pull request o solicitud de fusión en la plataforma

# The menu item that runs the mark pr ready command.
review-label-mark-pr-ready = Marcar como lista para revisión

# The menu item that runs the merge pr command.
review-label-merge-pr = Fusionar…

# The menu item that runs the resolve conflicts command.
review-label-resolve-conflicts = Resolver conflictos

# The menu item that runs the fix errors command.
review-label-fix-errors = Corregir comprobaciones fallidas

# The menu item that runs the review changes command.
review-label-review-changes = Revisar cambios

# The menu item that runs the refresh checks command.
review-label-refresh-checks = Actualizar comprobaciones

# The menu item that runs the discard all uncommitted command.
review-label-discard-all-uncommitted = Descartar todos los cambios sin commit…

# The menu item that runs the add all comments to chat command.
review-label-add-all-comments-to-chat = Agregar todos los comentarios al chat

# The menu item that runs the show agents command.
review-label-show-agents = Agentes

# The menu item that runs the show all files command.
review-label-show-all-files = Todos los archivos

# The menu item that runs the show changes command.
review-label-show-changes = Cambios

# The menu item that runs the show checks command.
review-label-show-checks = Comprobaciones

# The menu item that runs the show uncommitted command.
review-label-show-uncommitted = Cambios sin commit

# The menu item that runs the toggle split command.
review-label-toggle-split = Ver diferencias en paralelo

# The menu item that runs the toggle wrap command.
review-label-toggle-wrap = Ajustar líneas

# The menu item that runs the toggle hidden chars command.
review-label-toggle-hidden-chars = Mostrar caracteres ocultos

# The menu item that runs the toggle file mode command.
review-label-toggle-file-mode = Mostrar archivo completo

# The menu item that runs the toggle markdown source command.
review-label-toggle-markdown-source = Mostrar código Markdown

# The menu item that runs the toggle viewed command.
review-label-toggle-viewed = Marcar como visto

# The menu item that runs the next change command.
review-label-next-change = Siguiente cambio

# The menu item that runs the previous change command.
review-label-previous-change = Cambio anterior
review-label-next-file = Siguiente archivo modificado
review-label-previous-file = Archivo modificado anterior

# The menu item that runs the add comment command.
review-label-add-comment = Agregar comentario

# The menu item that runs the submit comment command.
review-label-submit-comment = Publicar comentario

# The menu item that runs the open diff command.
review-label-open-diff = Abrir diferencias

# The menu item that runs the open file command.
review-label-open-file = Abrir archivo

# The menu item that runs the attach to chat command.
review-label-attach-to-chat = Adjuntar al chat

# The menu item that runs the attach diff to chat command.
review-label-attach-diff-to-chat = Adjuntar diferencias al chat

# The menu item that runs the discard file command.
review-label-discard-file = Descartar cambios…

# The menu item that runs the copy path command.
review-label-copy-path = Copiar ruta

# The menu item that runs the add comment to chat command.
review-label-add-comment-to-chat = Agregar al chat

# The menu item that runs the resolve comment command.
review-label-resolve-comment = Resolver

# The menu item that runs the reply to comment command.
review-label-reply-to-comment = Responder

# The menu item that runs the delete comment command.
review-label-delete-comment = Eliminar comentario
# The menu item that runs the open on forge command. It is in the app's menus,
# where no Project is chosen, so it names no forge.
review-label-open-on-forge = Abrir en la plataforma

# Why a review command is disabled: the branch has no pull request.
review-reason-no-pull-request = Esta rama aún no tiene una pull request ni una solicitud de fusión.

# Why a review command is disabled: the branch already has an open pull request.
review-reason-pull-request-open = La rama ya tiene una pull request o solicitud de fusión abierta.

# Why a review command is disabled: the pull request isn't a draft.
review-reason-not-draft = La pull request o solicitud de fusión no está en borrador.

# Why a review command is disabled: the pull request is a draft.
review-reason-draft = La pull request o solicitud de fusión está en borrador. Márcala como lista primero.

# Why a review command is disabled: the pull request is merged or closed.
review-reason-not-open = La pull request o solicitud de fusión está fusionada o cerrada.

# Why a review command is disabled: no check is failing.
review-reason-no-failing-checks = No hay comprobaciones fallidas.

# Why a review command is disabled: the Workspace has no changes.
review-reason-no-changes = Este espacio de trabajo no tiene cambios.

# A file's size under 1 KB. $value is the number of bytes.
# Same as English.
review-size-bytes = { $value } B

# A file's size in kilobytes. $value is a number with one decimal.
# Same as English.
review-size-kilobytes = { $value } KB

# A file's size in megabytes. $value is a number with one decimal.
# Same as English.
review-size-megabytes = { $value } MB

# How long ago something happened: under a minute.
review-ago-just-now = ahora mismo

# How long ago something happened, in minutes. Keep it short.
review-ago-minutes = hace { $count } min

# How long ago something happened, in hours. Keep it short.
review-ago-hours = hace { $count } h

# How long ago something happened: between one and two days.
review-ago-yesterday = ayer

# How long ago something happened, in days.
review-ago-days = { $count ->
    [one] hace { $count } día
   *[other] hace { $count } días
}

# A toast: a path was refused. $why is the reason, one of the review-path-* messages.
review-failure-invalid-path = Esa ruta no es válida: { $why }.

# A toast: the path is not a file. $path is the path.
review-failure-not-a-file = { $path } no es un archivo.

# A toast: the path is not a folder. $path is the path.
review-failure-not-a-directory = { $path } no es una carpeta.

# A toast: a file couldn't be read. $path is the path.
review-failure-file-unreadable = Ensemblr no pudo leer { $path }.

# A toast: the file changed under the open view.
review-failure-text-gone = El archivo cambió. Vuelve a abrirlo.

# A toast: the commit isn't on this branch.
review-failure-unknown-commit = Ese commit no está en esta rama.

# A toast: the comment no longer exists.
review-failure-unknown-comment = Ese comentario ya no existe.

# A toast: the todo no longer exists.
review-failure-unknown-todo = Esa tarea pendiente ya no existe.

# A toast: a comment with no text was submitted.
review-failure-empty-body = Primero escribe algo.

# A toast: a comment is too long. $max is the limit in characters.
review-failure-body-too-long = Usa menos de { $max } caracteres.

# A toast: too many comments at once. $max is the limit.
review-failure-too-many-comments = Agrega como máximo { $max } comentarios a la vez.

# A toast: a comment's line is no longer in the file.
review-failure-line-out-of-range = Esa línea ya no está en el archivo.

# A toast: the files changed between the preview and the discard.
review-failure-discard-stale = Los archivos cambiaron desde la última revisión. Vuelve a comprobar qué cambios se descartarán.

# A toast: the remote isn't GitHub.
review-failure-not-github = Ensemblr no puede identificar este remoto. Usa un host reconocido o establece este repositorio como predeterminado de gh.

# A notice: GitHub's CLI isn't signed in. A command to run sits beside it.
review-failure-gh-not-authenticated = { $forge ->
    [gitlab] La CLI de GitLab no tiene una sesión iniciada en { $host }. Ejecuta esto en una terminal y vuelve a intentarlo.
   *[other] La CLI de GitHub no tiene una sesión iniciada. Ejecuta esto en una terminal y vuelve a intentarlo.
}

# A toast: GitHub is limiting requests.
review-failure-gh-rate-limited = { $forge ->
    [gitlab] GitLab está limitando las solicitudes. Ensemblr volverá a intentarlo en breve.
   *[other] GitHub está limitando las solicitudes. Ensemblr volverá a intentarlo en breve.
}

# A toast: the branch has no pull request.
review-failure-no-pull-request = { $forge ->
    [gitlab] Esta rama aún no tiene una solicitud de fusión.
   *[other] Esta rama aún no tiene una pull request.
}

# A toast: the pull request is a draft.
review-failure-pull-request-is-draft = { $forge ->
    [gitlab] La solicitud de fusión está en borrador. Márcala como lista primero.
   *[other] La pull request está en borrador. Márcala como lista primero.
}

# A toast: the pull request isn't open.
review-failure-pull-request-not-open = { $forge ->
    [gitlab] La solicitud de fusión no está abierta.
   *[other] La pull request no está abierta.
}

# A toast: new commits arrived after the merge summary was made.
review-failure-head-moved = Llegaron commits nuevos después del resumen y no se hizo la fusión. Vuelve a revisar.

# A toast: checks are failing or still running.
review-failure-checks-block-merge = { $forge ->
    [gitlab] Hay comprobaciones fallidas o en curso.
   *[other] Hay comprobaciones fallidas o en curso. Fusiona de todos modos solo si es lo que quieres.
}

# A toast: the pull request conflicts with its base.
review-failure-merge-conflicts = { $forge ->
    [gitlab] La solicitud de fusión tiene conflictos con su rama de destino. Resuélvelos primero.
   *[other] La pull request tiene conflictos con su base. Resuélvelos primero.
}

# A toast: the branch has no upstream.
review-failure-no-upstream = La rama no tiene rama de seguimiento. Activa la opción para configurarla al enviar o configúrala ahora.

# A toast: there is nothing to push.
review-failure-nothing-to-push = No hay cambios nuevos para enviar.

# A toast: a git command failed.
review-failure-git = Git falló. Consulta el registro de Ensemblr.

# A toast: GitHub's CLI failed.
review-failure-gh = La CLI de GitHub falló. Consulta el registro de Ensemblr.
# A toast: GitLab's CLI isn't installed or won't start.
review-failure-glab-unavailable = glab, la CLI de GitLab, no está instalada o no se inicia.
# A toast: GitLab's CLI failed.
review-failure-glab = La CLI de GitLab falló. El registro de Ensemblr indica el motivo.

# Why a path was refused, after "That path won't do:": it is empty.
review-path-empty = está vacía

# Why a path was refused: it starts at the root.
review-path-absolute = empieza en la raíz

# Why a path was refused: it contains . or .. segments.
review-path-relative = contiene . o ..

# Why a path was refused: it reaches into the .git folder.
review-path-git-dir = entra en .git

# Why a path was refused: a part of it starts with a dash.
review-path-dash = una parte empieza por -

# Why a path was refused: it has a backslash or a NUL character.
review-path-character = contiene una barra inversa o un carácter NUL

# Why a path was refused: it is too long.
review-path-too-long = es demasiado larga

# Why GitHub refused a merge: the branch rules.
review-merge-refused-policy = { $forge ->
    [gitlab] Las reglas de fusión de GitLab rechazaron la fusión.
   *[other] Las reglas de rama de GitHub rechazaron la fusión.
}

# Why GitHub refused a merge: the account's permissions.
review-merge-refused-permissions = { $forge ->
    [gitlab] Tu cuenta de GitLab no tiene permiso para fusionar esta solicitud de fusión.
   *[other] Tu cuenta de GitHub no tiene permiso para fusionar esta pull request.
}

# Why GitHub refused a merge: the merge queue.
review-merge-refused-queue = { $forge ->
    [gitlab] El tren de fusión rechazó la solicitud de fusión.
   *[other] La cola de fusión rechazó la pull request.
}

# Why GitHub refused a merge: no known reason.
review-merge-refused-other = { $forge ->
    [gitlab] GitLab rechazó la fusión. Consulta el registro de Ensemblr.
   *[other] GitHub rechazó la fusión. Consulta el registro de Ensemblr.
}

# Why the remote refused a push: it has commits this branch hasn't.
review-push-rejected-non-fast-forward = El remoto tiene commits que faltan en esta rama. Primero ejecuta pull o rebase.

# Why the remote refused a push: a hook.
review-push-rejected-hook = Un hook del remoto rechazó el envío.

# Why the remote refused a push: credentials.
review-push-rejected-auth = El remoto rechazó tus credenciales.

# Why the remote refused a push: the branch is protected.
review-push-rejected-protected = La rama está protegida en el remoto.

# Why the remote refused a push: no known reason.
review-push-rejected-other = El remoto rechazó el envío. Consulta el registro de Ensemblr.
