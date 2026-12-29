## The merge and discard dialogs, and what a merge did.

# The summary's labels.
review-dialogs-checks = Vérifications

# Unresolved comments.
review-dialogs-comments = Commentaires

# Open todos.
review-dialogs-todos = Tâches

# What follows.
review-dialogs-after = Après la fusion

# The branches.
review-dialogs-branch = Branche

# Deleting a comment.
review-dialogs-delete-comment-title = Supprimer ce commentaire ?

# What goes with it.
review-dialogs-delete-comment-body = Ses réponses disparaissent avec lui. Cette action est irréversible.

# How.
review-dialogs-method = Méthode
# The merge dialog's Method row on GitLab: the project's merge method, which no per-merge choice changes. $method is merge-commit, semi-linear (a merge commit, only after a rebase) or fast-forward.
review-dialogs-gitlab-method = { $method ->
    [merge-commit] Commit de fusion
    [semi-linear] Commit de fusion, après rebase
   *[fast-forward] Avance rapide
}
# The merge dialog's squash toggle (GitLab): squash the commits into one.
review-dialogs-squash = Regrouper les commits (squash)
# Beside the squash toggle when the project's settings make it always squash.
review-dialogs-squash-always = Ce dépôt regroupe toujours les commits.
# Beside the squash toggle when the project's settings never allow a squash.
review-dialogs-squash-never = Ce dépôt ne regroupe pas les commits.

# The card's step.
review-dialogs-card-done = La carte passe à Terminé.

# The override, with its warning.
review-dialogs-override = Fusionner quand même ; GitHub peut encore refuser

# Merge.
review-dialogs-merge = Fusionner

# While it merges.
review-dialogs-merging = Fusion…

# The discard confirm while the discard runs.
review-dialogs-discarding = Abandon…

# The summary is on its way.
review-dialogs-preparing = Demande à { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la forge
} ce que ferait une fusion…

# The discard dialog's title once it couldn't ask: the daemon is gone.
review-dialogs-discard-failed = Impossible d'abandonner les changements

# The discard dialog's button while it asks for the counts; keep it short.
review-dialogs-discard = Abandonner

# The merge dialog's title once its summary couldn't be made.
review-dialogs-merge-failed = Impossible de préparer la fusion

# The same, leading the reason under Merge… in Checks.
review-dialogs-merge-failed-line = Impossible de préparer la fusion.

# The files changed between the preview and the confirm.
review-dialogs-stale = Les fichiers ont changé depuis l'ouverture. Voici ce que fait maintenant un abandon.

# The merge dialog's title. $number is the pull request's number.
review-dialogs-merge-title = { $forge ->
    [gitlab] Fusionner la MR !{ $number }
   *[other] Fusionner la pull request #{ $number }
}

# A merge method in the dialog: squash the commits into one.
# Same as English.
review-dialogs-method-squash = Squash

# A merge method in the dialog: a merge commit.
review-dialogs-method-merge = Commit de fusion

# A merge method in the dialog: rebase.
# Same as English.
review-dialogs-method-rebase = Rebase

# The merge summary's Comments row when no comment is unresolved.
review-dialogs-comments-none = Aucun non résolu

# The merge summary's Comments row. $count is the number of unresolved comments.
review-dialogs-comments-count = { $count } non résolus

# The merge summary's Todos row when every todo is done.
review-dialogs-todos-none = Tout est fait

# The merge summary's Todos row. $count is the number of open todos.
review-dialogs-todos-count = { $count } ouvertes

# Why a pull request can't merge: it is a draft.
review-dialogs-blocker-draft = C'est un brouillon. Marquez-la d'abord comme prête.

# Why a pull request can't merge: checks fail. $names is a comma-separated list of check names.
review-dialogs-blocker-checks-failing = En échec : { $names }.

# Why a pull request can't merge: checks are still running. $count is how many.
review-dialogs-blocker-checks-pending = { $count ->
    [one] { $count } vérification est encore en cours.
   *[other] { $count } vérifications sont encore en cours.
}

# Why a pull request can't merge: it conflicts with its base.
review-dialogs-blocker-conflicts = { $forge ->
    [gitlab] Elle est en conflit avec sa cible ; GitLab ne la fusionnera pas.
    [github] Elle est en conflit avec sa base ; GitHub ne la fusionnera pas.
   *[other] Elle est en conflit avec sa base ; la forge ne la fusionnera pas.
}

# Why a pull request can't merge: it isn't open.
review-dialogs-blocker-not-open = Elle n'est pas ouverte.

# A line in the merge summary: the issue the pull request closes. $url is the issue's address.
review-dialogs-closes = Ferme { $url }.

# A line in the merge summary: further issues the merge also closes. $names is a comma-separated list of issue keys.
review-dialogs-closing-closes = Ferme aussi { $names }.

# A sentence in the post-merge toast: the further issues that were closed. $names is a comma-separated list of issue keys.
review-dialogs-closing-closed = Également fermés : { $names }.

# The merge summary and toast: further issues that were completed or canceled already. $names is a comma-separated list.
review-dialogs-closing-already-done = Déjà terminés : { $names }.

# The merge summary and toast: further issues left open because the repository's Issue links don't take them. $names is a comma-separated list.
review-dialogs-closing-out-of-scope = Hors du choix fait dans { settings-pane-issues } pour ce dépôt, donc laissés ouverts : { $names }.

# The merge summary and toast: further issues past the limit. $limit is the limit, $names a comma-separated list.
review-dialogs-closing-over-limit = Au-delà de la limite de { $limit } tickets, donc laissés ouverts : { $names }.

# The merge summary and toast: keys more than one connected account knows. $names is a comma-separated list.
review-dialogs-closing-ambiguous = Présents dans plusieurs comptes connectés, donc laissés ouverts : { $names }.

# The merge summary and toast: keys or pages no connected account knows. $names is a comma-separated list.
review-dialogs-closing-not-found = Introuvables dans les comptes connectés : { $names }.

# The merge summary: further issues that couldn't be checked before the merge. $names is a comma-separated list, $reason says why.
review-dialogs-closing-unread = Impossibles à vérifier, donc laissés ouverts : { $names }. { $reason ->
    [not-connected] Ils ne correspondent pas à un seul compte connecté.
    [sign-in] Reconnectez-vous au compte du tracker.
    [refused] Le tracker a refusé l'accès.
    [rate-limited] Le tracker limite les requêtes.
    [unreachable] Le tracker est injoignable.
    [rejected] Le tracker n'a pas accepté la modification.
    [no-done-state] Aucun état terminé où les déplacer.
    [timed-out] Le temps imparti est écoulé.
   *[other] Le journal d'Ensemblr en donne la raison.
}

# A sentence in the post-merge toast: further issues that couldn't be closed. $names is a comma-separated list, $reason says why.
review-dialogs-closing-failed = N'ont pas pu être fermés : { $names }. { $reason ->
    [not-connected] Ils ne correspondent pas à un seul compte connecté.
    [sign-in] Reconnectez-vous au compte du tracker.
    [refused] Le tracker a refusé l'accès.
    [rate-limited] Le tracker limite les requêtes.
    [unreachable] Le tracker est injoignable.
    [rejected] Le tracker n'a pas accepté la modification.
    [no-done-state] Aucun état terminé où les déplacer.
    [timed-out] Le temps imparti est écoulé.
   *[other] Le journal d'Ensemblr en donne la raison.
}

# The merge summary and toast: how many further issues past the named ones stay open. $count is the number.
review-dialogs-closing-unnamed = { $count ->
    [one] { $count } autre ticket reste ouvert.
   *[other] { $count } autres tickets restent ouverts.
}

# The merge summary on the local base branch: it will be fast-forwarded. $base is the branch name.
review-dialogs-base-fast-forward = { $base } en local avancera en avance rapide.

# The merge summary on the local base branch: already up to date. $base is the branch name.
review-dialogs-base-up-to-date = { $base } en local est déjà à jour.

# The merge summary on the local base branch: it has its own commits. $base is the branch name.
review-dialogs-base-diverged = { $base } en local a ses propres commits ; il est laissé tel quel.

# The merge summary on the local base branch: checked out in another worktree. $base is the branch name.
review-dialogs-base-checked-out-elsewhere = { $base } en local est extrait dans un autre worktree ; il est laissé tel quel.

# The merge summary on the local base branch: the setting is off. $base is the branch name.
review-dialogs-base-disabled = { $base } en local est laissé tel quel (réglages).

# The merge summary on the local base branch: it has no upstream. $base is the branch name.
review-dialogs-base-no-upstream = { $base } en local n'a pas d'amont à suivre.

# The merge summary on the local base branch: not known until the merge. $base is the branch name.
review-dialogs-base-unknown = On saura après la fusion si { $base } en local peut suivre.

# The merge dialog's line, and a toast sentence: the Workspace is archived.
review-dialogs-archive-yes = L'espace de travail est archivé.

# The merge dialog's line: the Workspace stays open.
review-dialogs-archive-no = L'espace de travail reste ouvert.

# A toast: the pull request joined the merge queue. $number is its number.
review-dialogs-merged-queued = { $forge ->
    [gitlab] La demande de fusion !{ $number } a rejoint le train de fusion. Le reste suivra une fois fusionnée.
   *[other] La pull request #{ $number } a rejoint la file de fusion. Le reste suivra une fois fusionnée.
}

# The first sentence of the toast after a merge. $number is the pull request's number. Later sentences are appended after a space.
review-dialogs-merged = { $forge ->
    [gitlab] !{ $number } fusionnée.
   *[other] #{ $number } fusionnée.
}

# A sentence in the post-merge toast: the linked issue was closed.
review-dialogs-issue-closed = Son ticket est fermé.

# A sentence in the post-merge toast: the linked issue was already done.
review-dialogs-issue-already-done = Son ticket était déjà terminé.

# A sentence in the post-merge toast: the issue stayed open, with no reason on record (an old merge).
review-dialogs-issue-deferred = Son ticket est resté ouvert.

# A sentence in the post-merge toast: the Linear issue stayed open because its account isn't connected.
review-dialogs-issue-unconnected-linear = Son ticket Linear est resté ouvert : aucun compte Linear n'est connecté pour lui.

# A sentence in the post-merge toast: the Kaneo issue stayed open because no account, or more than one, matches it.
review-dialogs-issue-unconnected-kaneo = Son ticket Kaneo est resté ouvert : il ne correspond pas à un seul compte Kaneo connecté.

# A sentence in the post-merge toast: the issue couldn't be closed.
review-dialogs-issue-failed = Son ticket n'a pas pu être fermé ; le journal d'Ensemblr en donne la raison.

# A sentence in the post-merge toast: the local base was fast-forwarded.
review-dialogs-local-base-fast-forwarded = La base locale a avancé en avance rapide.

# A sentence in the post-merge toast: the local base has its own commits.
review-dialogs-local-base-diverged = La base locale a ses propres commits : elle a été laissée telle quelle.

# A sentence in the post-merge toast: the base's checkout has changes.
review-dialogs-local-base-blocked = La base locale n'a pas pu avancer en avance rapide : sa copie de travail contient des changements.

# A sentence in the post-merge toast: the base is checked out elsewhere.
review-dialogs-local-base-elsewhere = La base locale est extraite ailleurs : elle a été laissée telle quelle.

# A sentence in the post-merge toast: the base couldn't be updated.
review-dialogs-local-base-unavailable = La base locale n'a pas pu être mise à jour ; le journal d'Ensemblr en donne la raison.

# A sentence in the post-merge toast: the base has no upstream.
review-dialogs-local-base-no-upstream = La base locale n'a pas d'amont à suivre.

# The discard dialog's title for every uncommitted change.
review-dialogs-discard-title-all = Abandonner tous les changements non commités ?

# The discard dialog's title for one file. $file is its path.
review-dialogs-discard-title-file = Abandonner les changements de { $file } ?

# The discard dialog's body when there is nothing to discard.
review-dialogs-discard-body-nothing = Il n'y a rien à abandonner.

# The discard dialog's body: tracked files go back to the last commit. $count is how many.
review-dialogs-discard-body-tracked = Ramène { $count ->
    [one] { $count } fichier
   *[other] { $count } fichiers
} au dernier commit. Cette action est irréversible.

# The discard dialog's body: untracked files are deleted. $count is how many.
review-dialogs-discard-body-untracked = Supprime { $count ->
    [one] { $count } fichier
   *[other] { $count } fichiers
} que git ne suit pas. Cette action est irréversible.

# The discard dialog's body: tracked files revert, untracked ones are deleted. $tracked and $untracked are the counts.
review-dialogs-discard-body-both = Ramène { $tracked ->
    [one] { $tracked } fichier
   *[other] { $tracked } fichiers
} au dernier commit et supprime { $untracked ->
    [one] { $untracked } fichier
   *[other] { $untracked } fichiers
} que git ne suit pas. Cette action est irréversible.

# The agents that work in the Workspace while a discard is asked. $count is how many.
review-dialogs-running = { $count ->
    [one] Un agent travaille dans cet espace de travail et peut écrire à nouveau.
   *[other] { $count } agents travaillent dans cet espace de travail et peuvent écrire à nouveau.
}

# The discard dialog's confirm button. $count is the number of files.
review-dialogs-discard-button = Abandonner { $count ->
    [one] { $count } fichier
   *[other] { $count } fichiers
}
