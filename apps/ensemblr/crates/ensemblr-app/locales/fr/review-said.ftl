## What a review action says once it is done, in a quiet toast; a refusal.

# The Session was busy and the Workspace holds follow-ups back.
review-said-refused-while-busy = L'agent est occupé, et cet espace de travail retient les relances jusqu'à la fin de son tour.

# Nothing was unresolved to attach.
review-said-nothing-to-attach = Aucun fil non résolu à joindre.

# Nothing conflicts, so there was nothing to resolve.
review-said-nothing-conflicts = Aucun conflit.

# A toast: the branch was pushed and its upstream set.
review-said-pushed-with-upstream = Branche poussée et amont défini.

# A toast: the branch was pushed.
review-said-pushed = Branche poussée.

# A toast: the agent was asked to commit and push.
review-said-asked-commit-and-push = L'agent a reçu la demande de valider et de pousser les changements.

# A toast: the agent was asked to open a draft pull request.
review-said-asked-create-draft-pr = { $forge ->
    [gitlab] L'agent a reçu la demande d'ouvrir une demande de fusion brouillon.
   *[other] L'agent a reçu la demande d'ouvrir une pull request brouillon.
}

# A toast: the agent was asked to open the pull request.
review-said-asked-create-pr = { $forge ->
    [gitlab] L'agent a reçu la demande d'ouvrir la demande de fusion.
   *[other] L'agent a reçu la demande d'ouvrir la pull request.
}

# A toast: the agent was asked to update the pull request.
review-said-asked-update-pr = { $forge ->
    [gitlab] L'agent a reçu la demande de mettre à jour la demande de fusion.
   *[other] L'agent a reçu la demande de mettre à jour la pull request.
}

# A toast: the agent was asked to resolve the conflicts.
review-said-asked-resolve-conflicts = L'agent a reçu la demande de résoudre les conflits.

# A toast: the agent was asked to fix the failing checks.
review-said-asked-fix-errors = L'agent a reçu la demande de corriger les vérifications en échec.

# A toast: a review of the changes was started.
review-said-asked-review = Revue des changements lancée.

# A toast: Add all to chat took ten threads. $of is how many were unresolved.
review-said-capped = Les 10 premiers fils non résolus sur { $of } ont été joints.

# A toast: a discard found nothing to discard.
review-said-discarded-nothing = Il n'y avait rien à abandonner.

# A toast: tracked files were reverted. $count is how many.
review-said-discarded-reverted = { $count ->
    [one] { $count } fichier ramené
   *[other] { $count } fichiers ramenés
} à l'état du dernier commit.

# A toast: untracked files were deleted. $count is how many.
review-said-discarded-deleted = { $count ->
    [one] { $count } fichier supprimé
   *[other] { $count } fichiers supprimés
}.

# A toast: some files were reverted and others deleted. $tracked and $untracked are the counts.
review-said-discarded-both = { $tracked ->
    [one] { $tracked } fichier ramené
   *[other] { $tracked } fichiers ramenés
} au dernier commit et { $untracked ->
    [one] { $untracked } fichier supprimé
   *[other] { $untracked } fichiers supprimés
}.
