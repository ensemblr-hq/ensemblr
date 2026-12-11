## What a review action says once it is done, in a quiet toast; a refusal.

# The Session was busy and the Workspace holds follow-ups back.
review-said-refused-while-busy = El agente está ocupado. Este espacio de trabajo retiene los mensajes de seguimiento hasta que termine el turno.

# Nothing was unresolved to attach.
review-said-nothing-to-attach = No hay nada sin resolver que adjuntar.

# Nothing conflicts, so there was nothing to resolve.
review-said-nothing-conflicts = No hay conflictos.

# A toast: the branch was pushed and its upstream set.
review-said-pushed-with-upstream = Se envió la rama y se configuró su rama de seguimiento.

# A toast: the branch was pushed.
review-said-pushed = Se envió la rama.

# A toast: the agent was asked to commit and push.
review-said-asked-commit-and-push = Se pidió al agente que creara un commit y lo enviara.

# A toast: the agent was asked to open a draft pull request.
review-said-asked-create-draft-pr = { $forge ->
    [gitlab] Se pidió al agente que abriera un borrador de solicitud de fusión.
   *[other] Se pidió al agente que abriera un borrador de pull request.
}

# A toast: the agent was asked to open the pull request.
review-said-asked-create-pr = { $forge ->
    [gitlab] Se pidió al agente que abriera la solicitud de fusión.
   *[other] Se pidió al agente que abriera la pull request.
}

# A toast: the agent was asked to update the pull request.
review-said-asked-update-pr = { $forge ->
    [gitlab] Se pidió al agente que actualizara la solicitud de fusión.
   *[other] Se pidió al agente que actualizara la pull request.
}

# A toast: the agent was asked to resolve the conflicts.
review-said-asked-resolve-conflicts = Se pidió al agente que resolviera los conflictos.

# A toast: the agent was asked to fix the failing checks.
review-said-asked-fix-errors = Se pidió al agente que corrigiera las comprobaciones fallidas.

# A toast: a review of the changes was started.
review-said-asked-review = Se inició una revisión de los cambios.

# A toast: Add all to chat took ten threads. $of is how many were unresolved.
review-said-capped = Se adjuntaron los primeros 10 de { $of } hilos sin resolver.

# A toast: a discard found nothing to discard.
review-said-discarded-nothing = No había nada que descartar.

# A toast: tracked files were reverted. $count is how many.
review-said-discarded-reverted = { $count ->
    [one] Se restauró { $count } archivo.
   *[other] Se restauraron { $count } archivos.
}

# A toast: untracked files were deleted. $count is how many.
review-said-discarded-deleted = { $count ->
    [one] Se eliminó { $count } archivo.
   *[other] Se eliminaron { $count } archivos.
}

# A toast: some files were reverted and others deleted. $tracked and $untracked are the counts.
review-said-discarded-both = Se { $tracked ->
    [one] restauró { $tracked } archivo
   *[other] restauraron { $tracked } archivos
} y se { $untracked ->
    [one] eliminó { $untracked } archivo
   *[other] eliminaron { $untracked } archivos
}.
