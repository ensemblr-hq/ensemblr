## What a review action says once it is done, in a quiet toast; a refusal.

# The Session was busy and the Workspace holds follow-ups back.
review-said-refused-while-busy = L’agente è occupato. Lo spazio di lavoro tiene in coda i messaggi successivi fino alla fine del turno.

# Nothing was unresolved to attach.
review-said-nothing-to-attach = Non c’è nulla di irrisolto da allegare.

# Nothing conflicts, so there was nothing to resolve.
review-said-nothing-conflicts = Nessun conflitto.

# A toast: the branch was pushed and its upstream set.
review-said-pushed-with-upstream = Push del branch e impostazione dell’upstream completati.

# A toast: the branch was pushed.
review-said-pushed = Push del branch completato.

# A toast: the agent was asked to commit and push.
review-said-asked-commit-and-push = Chiesto all’agente di eseguire commit e push.

# A toast: the agent was asked to open a draft pull request.
review-said-asked-create-draft-pr = { $forge ->
    [gitlab] Hai chiesto all’agente di aprire una bozza di richiesta di merge.
   *[other] Hai chiesto all’agente di aprire una bozza di pull request.
}

# A toast: the agent was asked to open the pull request.
review-said-asked-create-pr = { $forge ->
    [gitlab] Hai chiesto all’agente di aprire la richiesta di merge.
   *[other] Hai chiesto all’agente di aprire la pull request.
}

# A toast: the agent was asked to update the pull request.
review-said-asked-update-pr = { $forge ->
    [gitlab] Hai chiesto all’agente di aggiornare la richiesta di merge.
   *[other] Hai chiesto all’agente di aggiornare la pull request.
}

# A toast: the agent was asked to resolve the conflicts.
review-said-asked-resolve-conflicts = Chiesto all’agente di risolvere i conflitti.

# A toast: the agent was asked to fix the failing checks.
review-said-asked-fix-errors = Chiesto all’agente di correggere i controlli non superati.

# A toast: a review of the changes was started.
review-said-asked-review = Revisione delle modifiche avviata.

# A toast: Add all to chat took ten threads. $of is how many were unresolved.
review-said-capped = Allegate le prime 10 di { $of } conversazioni non risolte.

# A toast: a discard found nothing to discard.
review-said-discarded-nothing = Non c’erano modifiche da scartare.

# A toast: tracked files were reverted. $count is how many.
review-said-discarded-reverted = { $count ->
    [one] Ripristinato { $count } file.
   *[other] Ripristinati { $count } file.
}

# A toast: untracked files were deleted. $count is how many.
review-said-discarded-deleted = { $count ->
    [one] Eliminato { $count } file.
   *[other] Eliminati { $count } file.
}

# A toast: some files were reverted and others deleted. $tracked and $untracked are the counts.
review-said-discarded-both = File ripristinati: { $tracked }. File eliminati: { $untracked }.
