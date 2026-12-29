# The Project's remote is on neither GitHub nor GitLab: the Checks tab's first line.
review-checks-no-forge = No hay remoto de GitHub ni de GitLab: nada que seguir
## The Checks tab's words: the pull request and its pill, the sections.

# The tab is on its way.
review-checks-loading = Consultando a { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la plataforma
}…

# The title field.
review-checks-title-placeholder = Título

# The description field.
review-checks-body-placeholder = Descripción

# The buttons.
review-checks-create-pr = { $forge ->
    [gitlab] Crear solicitud de fusión
   *[other] Crear pull request
}

# The open pull request, with the editor's words.
review-checks-update-pr = { $forge ->
    [gitlab] Actualizar solicitud de fusión
   *[other] Actualizar pull request
}

# Out of draft.
review-checks-mark-ready = Marcar como lista

# The merge dialog.
review-checks-merge = Fusionar

# The failing checks, to the agent: the band says they fail beside it.
review-checks-fix = Solucionar

# The conflicts, to the agent.
review-checks-resolve = Resolver conflictos

# Ask GitHub now.
review-checks-refresh = Actualizar

# When the forge last answered; $ago is a time such as "2 min ago".
review-checks-updated = Actualizado { $ago }

# The same place while the forge is being asked.
review-checks-updating = Actualizando…

# The same place on neither GitHub nor GitLab, or when neither ever answered.
review-checks-nothing = No hay comprobaciones aquí

review-checks-edit-pr = Editar título y descripción
# The pull request on its forge, as a tooltip and as a menu row. $forge is github, gitlab or other.
review-checks-open-on-forge = Abrir en { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la plataforma
}
# The pull request's tooltip: its state, then the way to its forge. $state is the state in words, $forge is github, gitlab or other.
review-checks-state-open-on-forge = { $state } · Abrir en { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la plataforma
}

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = Más

# The band's button and its menu's row for Update pull request.
review-checks-short-update-pr = { $forge ->
    [gitlab] Actualizar MR
   *[other] Actualizar PR
}

# The spinner in the action's place while the Workspace's agents work.
review-checks-agents-working = Esperando a que los agentes terminen para fusionar

# A merged PR's first action (ADR 0156).
review-checks-continue = Continuar

# Continue, in its tooltip.
review-checks-continue-tip = Sigue trabajando aquí en una rama nueva a partir de la base actualizada

# The comments, to the chat.
review-checks-add-all = Agregar todo al chat

# Push.
review-checks-push = Enviar

# Commit and push.
review-checks-commit-push = Crear commit y enviar

# The deployment preview.
review-checks-preview = Vista previa

# The preview's link.
review-checks-open-preview = Abrir vista previa

# The new todo's field.
review-checks-todo-placeholder = Agregar tarea pendiente

# A todo's toggle, while it isn't done.
review-checks-todo-done = Marcar como completada

# A todo's toggle, once it is done.
review-checks-todo-undone = Marcar como pendiente

# A todo's remove button.
review-checks-remove-todo = Quitar

# An outdated comment's pill.
review-checks-outdated = Desactualizado

# A resolved thread's pill.
review-checks-resolved = Resuelto

# A pull request's pill: draft.
review-checks-pill-draft = Borrador

# A pull request's pill: open.
review-checks-pill-open = Abierta

# A pull request's pill: checking.
review-checks-pill-checking = Comprobaciones en curso

# A pull request's pill: failing.
review-checks-pill-failing = Comprobaciones fallidas

# A pull request's pill: conflicting.
review-checks-pill-conflicting = Conflictos

# A pull request's pill: ready.
review-checks-pill-ready = Lista para fusionar

# A pull request's pill: merged.
review-checks-pill-merged = Fusionada

# A pull request's pill: closed.
review-checks-pill-closed = Cerrada

# The band's words over what is left: uncommitted.
review-checks-band-uncommitted = Cambios sin commit

# The band's words over what is left: unpushed.
review-checks-band-unpushed = Cambios sin enviar

# The band's words over what is left: conflicts.
review-checks-band-conflicts = Conflictos

# A Checks section's heading: checks.
review-checks-section-checks = Comprobaciones

# A Checks section's heading: comments.
review-checks-section-comments = Comentarios

# A Checks section's heading: todos.
review-checks-section-todos = Tus tareas pendientes

# A Checks section's heading: branch.
review-checks-section-branch = Estado de Git

# A Checks section's heading: conflicts.
review-checks-section-conflicts = Conflictos

# What an empty Checks section says: checks.
review-checks-empty-checks = { $forge ->
    [github] GitHub no informa de comprobaciones en esta pull request.
    [gitlab] GitLab no informa de trabajos de pipeline en esta solicitud de fusión.
   *[other] La plataforma no informa de comprobaciones en esta pull request.
}

# What an empty Checks section says: comments.
review-checks-empty-comments = Aún no hay comentarios. Haz clic en un número de línea en la vista de diferencias para dejar uno.

# What an empty Checks section says: todos.
review-checks-empty-todos = Nada pendiente.

# What an empty Checks section says: conflicts.
review-checks-empty-conflicts = No hay conflictos.

# A check's state in words: pass.
review-checks-state-pass = Correcta

# A check's state in words: fail.
review-checks-state-fail = Fallida

# A check's state in words: pending.
review-checks-state-pending = En curso

# A check's state in words: skipped.
review-checks-state-skipped = Omitida
# A check's state in words: it failed but is allowed to fail (a GitLab job with allow_failure).
review-checks-state-warning = Falló, pero se permite
# A check's state in words: it waits for someone to start it (a GitLab manual job).
review-checks-state-manual = A la espera de iniciarse

# A check's state in words: cancelled.
review-checks-state-cancelled = Cancelada

# The Checks tally, one part: how many checks fail. Parts are joined with ' · '.
review-checks-tally-failing = Fallidas: { $count }

# The Checks tally, one part: how many checks are running.
review-checks-tally-running = En curso: { $count }

# The Checks tally, one part: how many checks passed.
review-checks-tally-passed = Correctas: { $count }

# The Checks tally, one part: how many checks were skipped.
review-checks-tally-skipped = Omitidas: { $count }
# The Checks tally, one part: how many checks failed but are allowed to (GitLab).
review-checks-tally-warning = { $count } con fallo permitido
# The Checks tally, one part: how many checks wait for someone to start them (GitLab manual jobs).
review-checks-tally-manual = { $count } manuales

# A check row's accessible name. $name is the check, $state its state in words.
# Same as English.
review-checks-check-label = { $name }: { $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names.
review-checks-branches = { $forge ->
    [gitlab] !{ $number } · { $head } → { $base }
   *[other] #{ $number } · { $head } → { $base }
}

# The Checks tab when GitHub couldn't be asked: gh isn't installed. $since says since when, such as '4 min ago'.
review-checks-refresh-failed-unavailable = { $forge ->
    [gitlab] No se pudo consultar GitLab porque su CLI, glab, no está instalada o no se inicia. Primer fallo { $since }. Los datos pueden estar desactualizados.
   *[other] No se pudo consultar GitHub porque su CLI, gh, no está instalada o no se inicia. Primer fallo { $since }. Los datos pueden estar desactualizados.
}

# The Checks tab when GitHub couldn't be asked: gh isn't signed in. $since says since when.
review-checks-refresh-failed-not-authenticated = { $forge ->
    [gitlab] No se pudo consultar GitLab. Inicia sesión en glab con el comando de abajo. Primer fallo { $since }. Los datos pueden estar desactualizados.
   *[other] No se pudo consultar GitHub. Inicia sesión en gh con el comando de abajo. Primer fallo { $since }. Los datos pueden estar desactualizados.
}

# The Checks tab when GitHub couldn't be asked: rate limited. $since says since when.
review-checks-refresh-failed-rate-limited = { $forge ->
    [gitlab] No se pudo consultar GitLab porque está limitando las solicitudes. Primer fallo { $since }. Los datos pueden estar desactualizados.
   *[other] No se pudo consultar GitHub porque está limitando las solicitudes. Primer fallo { $since }. Los datos pueden estar desactualizados.
}

# The Checks tab when GitHub couldn't be asked: gh failed. $since says since when.
review-checks-refresh-failed-failed = { $forge ->
    [gitlab] No se pudo consultar GitLab porque glab falló. Consulta el registro de Ensemblr. Primer fallo { $since }. Los datos pueden estar desactualizados.
   *[other] No se pudo consultar GitHub porque gh falló. Consulta el registro de Ensemblr. Primer fallo { $since }. Los datos pueden estar desactualizados.
}

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = Abrir vista previa de Vercel

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = Abrir vista previa de Netlify

# A row of the band's overflow menu: create a pull request. Keep it short.
review-checks-menu-create-pr = { $forge ->
    [gitlab] Crear MR
   *[other] Crear PR
}

# A row of the band's overflow menu: create a draft pull request. Keep it short.
review-checks-menu-create-draft-pr = { $forge ->
    [gitlab] Crear borrador de MR…
   *[other] Crear borrador de PR…
}
# A row of the band's overflow menu: create the pull request on its forge's site. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-pr-on-forge = { $forge ->
    [github] Crear PR en GitHub
    [gitlab] Crear MR en GitLab
   *[other] Crear PR en la plataforma
}

# The branch facts: nothing is uncommitted.
review-checks-uncommitted-none = Sin cambios pendientes de commit

# The branch facts: how many files are uncommitted.
review-checks-uncommitted = { $count ->
    [one] { $count } archivo sin commit
   *[other] { $count } archivos sin commit
}

# The merge summary when files conflict. $count is how many.
review-checks-merge-blocked-conflicts = Bloqueada por { $count ->
    [one] { $count } archivo en conflicto
   *[other] { $count } archivos en conflicto
}

# The merge summary when checks fail. $count is how many.
review-checks-merge-blocked-failing = Bloqueada por { $count ->
    [one] { $count } comprobación fallida
   *[other] { $count } comprobaciones fallidas
}

# The merge summary while checks run. $count is how many.
review-checks-merge-waiting = En espera de { $count ->
    [one] { $count } comprobación en curso
   *[other] { $count } comprobaciones en curso
}

# The merge summary when nothing blocks. $count is the commits ahead, $base the base branch.
# Same as English.
review-checks-merge-merges = Fusiona { $count ->
    [one] { $count } commit
   *[other] { $count } commits
} en { $base }

# One item of the merge summary's second line: open todos. The items are joined with ' · ' and the first letter of the line is capitalised.
review-checks-merge-open-todos = { $count ->
    [one] { $count } tarea pendiente
   *[other] { $count } tareas pendientes
}

# One item of the merge summary's second line: unresolved comments.
review-checks-merge-unresolved-comments = { $count ->
    [one] { $count } comentario sin resolver
   *[other] { $count } comentarios sin resolver
}

# The branch facts: the branch was never pushed.
review-checks-unpushed-never = Aún sin enviar

# The branch facts: nothing to push. $upstream is the upstream branch.
review-checks-unpushed-up-to-date = Al día con { $upstream }

# The branch facts: commits not pushed. $count is how many, $upstream the upstream branch.
review-checks-unpushed = { $count ->
    [one] { $count } commit sin enviar a { $upstream }
   *[other] { $count } commits sin enviar a { $upstream }
}

# The branch against its base. $ahead and $behind are commit counts, $base is the base branch.
review-checks-against = { $ahead } por delante y { $behind } por detrás de { $base }

# A conflict's kind after its file: a merge or rebase is in progress.
review-checks-conflict-unmerged = Sin fusionar

# A conflict's kind after its file: it conflicts with the base branch.
review-checks-conflict-with-base = Conflictos con la base

# Who wrote a comment: the user.
review-checks-author-you = Tú

# Who wrote a comment: an agent whose Session has no name.
review-checks-author-agent = Agente

# The Comments heading's count of unresolved threads.
review-checks-unresolved = { $count } sin resolver

# A fold's count row for checks that passed or were skipped.
review-checks-fold-passed = Correctas u omitidas: { $count }

# A fold's count row for resolved threads.
review-checks-fold-resolved = { $count ->
    [one] { $count } hilo resuelto
   *[other] { $count } hilos resueltos
}
# A line under the Checks heading: the forge still shows the head from before a push, so these checks are the previous run's.
review-checks-previous-run = Datos de la ejecución anterior. La nueva ejecución aún no se ha notificado.
# The merge request's approvals: it has all it needs (GitLab).
review-checks-approvals-approved = Aprobada
# The merge request's approvals: how many are missing (GitLab). $count is zero when GitLab says it isn't approved without counting.
review-checks-approvals-missing = { $count ->
    [0] Aún sin aprobar
    [one] Falta 1 aprobación
   *[other] Faltan { $count } aprobaciones
}
# The merge request's approvals: GitLab didn't say how many are missing, so it is not known.
review-checks-approvals-unknown = Aprobaciones: desconocidas
# What GitLab says of a merge request's merge: the source branch has to be rebased.
review-checks-detail-needs-rebase = GitLab: la rama necesita un rebase
# What GitLab says of a merge request's merge: it is a draft.
review-checks-detail-draft = GitLab: está en borrador
# What GitLab says of a merge request's merge: its pipeline runs.
review-checks-detail-checks-running = GitLab: el pipeline está en ejecución
# What GitLab says of a merge request's merge: the pipeline has to pass first.
review-checks-detail-checks-must-pass = GitLab: primero tiene que pasar el pipeline
# What GitLab says of a merge request's merge: it needs approvals.
review-checks-detail-not-approved = GitLab: necesita aprobaciones
# What GitLab says of a merge request's merge: a reviewer asked for changes.
review-checks-detail-changes-requested = GitLab: un revisor pidió cambios
# What GitLab says of a merge request's merge: discussions are unresolved.
review-checks-detail-discussions-unresolved = GitLab: hay debates sin resolver
# What GitLab says of a merge request's merge: a merge policy or an external check blocks it.
review-checks-detail-policy = GitLab: una política de fusión o una comprobación externa lo bloquea
# What GitLab says of a merge request's merge: it conflicts with its target.
review-checks-detail-conflict = GitLab: tiene conflictos con su rama de destino
# What GitLab says of a merge request's merge: it is still working it out.
review-checks-detail-checking = GitLab: aún está determinando si se puede fusionar
# What GitLab says of a merge request's merge: it can merge.
review-checks-detail-mergeable = GitLab: se puede fusionar
# What GitLab says of a merge request's merge, in a status this version doesn't know. $status is GitLab's own spelling.
review-checks-detail-other = GitLab indica: { $status }
