## The Checks tab's words: the pull request and its pill, the sections.

# The Project's remote is on neither GitHub nor GitLab: the Checks tab's first line.
review-checks-no-forge = Aucun dépôt distant GitHub ou GitLab : rien à suivre
# The tab is on its way.
review-checks-loading = { $forge ->
    [github] Interrogation de GitHub…
    [gitlab] Interrogation de GitLab…
   *[other] Interrogation de la forge…
}

# The title field.
review-checks-title-placeholder = Titre

# The description field.
# Same as English.
review-checks-body-placeholder = Description

# The buttons.
review-checks-create-pr = { $forge ->
    [gitlab] Créer la MR
   *[other] Créer la PR
}

# The open pull request, with the editor's words.
review-checks-update-pr = { $forge ->
    [gitlab] Mettre à jour la demande de fusion
   *[other] Mettre à jour la pull request
}

# Out of draft.
review-checks-mark-ready = Marquer comme prête

# The merge dialog.
review-checks-merge = Fusionner

# The failing checks, to the agent: the band says they fail beside it.
review-checks-fix = Corriger

# The conflicts, to the agent.
review-checks-resolve = Résoudre les conflits

# Ask GitHub now.
review-checks-refresh = Actualiser

# When the forge last answered; $ago is a time such as "2 min ago".
review-checks-updated = Actualisé { $ago }

# The same place while the forge is being asked.
review-checks-updating = Actualisation…

# The same place on neither GitHub nor GitLab, or when neither ever answered.
review-checks-nothing = Aucune vérification ici

review-checks-edit-pr = Modifier le titre et la description
# The pull request on its forge, as a tooltip and as a menu row. $forge is github, gitlab or other.
review-checks-open-on-forge = Ouvrir sur { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la forge
}
# The pull request's tooltip: its state, then the way to its forge. $state is the state in words, $forge is github, gitlab or other.
review-checks-state-open-on-forge = { $state } · Ouvrir sur { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la forge
}

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = Plus

# The band's button and its menu's row for Update pull request.
review-checks-short-update-pr = { $forge ->
    [gitlab] Mettre à jour la MR
   *[other] Mettre à jour la PR
}

# The spinner in the action's place while the Workspace's agents work.
review-checks-agents-working = Agents au travail : la fusion les attend

# A merged PR's first action (ADR 0156).
review-checks-continue = Continuer

# Continue, in its tooltip.
review-checks-continue-tip = Continuer à travailler ici, sur une nouvelle branche issue de la base mise à jour

# The comments, to the chat.
review-checks-add-all = Tout ajouter à la discussion

# Push.
review-checks-push = Pousser

# Commit and push.
review-checks-commit-push = Valider et pousser

# The deployment preview.
review-checks-preview = Aperçu

# The preview's link.
review-checks-open-preview = Ouvrir l'aperçu

# The new todo's field.
review-checks-todo-placeholder = Ajouter une tâche

# A todo's toggle, while it isn't done.
review-checks-todo-done = Marquer comme faite

# A todo's toggle, once it is done.
review-checks-todo-undone = Marquer comme non faite

# A todo's remove button.
review-checks-remove-todo = Retirer

# An outdated comment's pill.
review-checks-outdated = Obsolète

# A resolved thread's pill.
review-checks-resolved = Résolu

# A pull request's pill: draft.
review-checks-pill-draft = Brouillon

# A pull request's pill: open.
review-checks-pill-open = Ouverte

# A pull request's pill: checking.
review-checks-pill-checking = Vérifications en cours

# A pull request's pill: failing.
review-checks-pill-failing = Vérifications en échec

# A pull request's pill: conflicting.
review-checks-pill-conflicting = Conflits

# A pull request's pill: ready.
review-checks-pill-ready = Prête à fusionner

# A pull request's pill: merged.
review-checks-pill-merged = Fusionnée

# A pull request's pill: closed.
review-checks-pill-closed = Fermée

# The band's words over what is left: uncommitted.
review-checks-band-uncommitted = Changements non commités

# The band's words over what is left: unpushed.
review-checks-band-unpushed = Changements non poussés

# The band's words over what is left: conflicts.
review-checks-band-conflicts = Conflits

# A Checks section's heading: checks.
review-checks-section-checks = Vérifications

# A Checks section's heading: comments.
review-checks-section-comments = Commentaires

# A Checks section's heading: todos.
review-checks-section-todos = Vos tâches

# A Checks section's heading: branch.
review-checks-section-branch = État git

# A Checks section's heading: conflicts.
review-checks-section-conflicts = Conflits

# What an empty Checks section says: checks.
review-checks-empty-checks = { $forge ->
    [github] GitHub ne signale aucune vérification sur cette pull request.
    [gitlab] GitLab ne signale aucun job de pipeline sur cette demande de fusion.
   *[other] La forge ne signale aucune vérification sur cette pull request.
}

# What an empty Checks section says: comments.
review-checks-empty-comments = Aucun commentaire pour l'instant. Cliquez sur un numéro de ligne dans un diff pour en laisser un.

# What an empty Checks section says: todos.
review-checks-empty-todos = Rien à faire.

# What an empty Checks section says: conflicts.
review-checks-empty-conflicts = Aucun conflit.

# A check's state in words: pass.
review-checks-state-pass = Réussie

# A check's state in words: fail.
review-checks-state-fail = Échouée

# A check's state in words: pending.
review-checks-state-pending = En cours

# A check's state in words: skipped.
review-checks-state-skipped = Ignorée
# A check's state in words: it failed but is allowed to fail (a GitLab job with allow_failure).
review-checks-state-warning = Échec autorisé
# A check's state in words: it waits for someone to start it (a GitLab manual job).
review-checks-state-manual = En attente de lancement manuel

# A check's state in words: cancelled.
review-checks-state-cancelled = Annulée

# The Checks tally, one part: how many checks fail. Parts are joined with ' · '.
review-checks-tally-failing = { $count } en échec

# The Checks tally, one part: how many checks are running.
review-checks-tally-running = { $count } en cours

# The Checks tally, one part: how many checks passed.
review-checks-tally-passed = { $count } réussies

# The Checks tally, one part: how many checks were skipped.
review-checks-tally-skipped = { $count } ignorées
# The Checks tally, one part: how many checks failed but are allowed to (GitLab).
review-checks-tally-warning = { $count } avec échec autorisé
# The Checks tally, one part: how many checks wait for someone to start them (GitLab manual jobs).
review-checks-tally-manual = { $count } manuel(s)

# A check row's accessible name. $name is the check, $state its state in words.
review-checks-check-label = { $name } : { $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names.
# Same as English.
review-checks-branches = { $forge ->
    [gitlab] !{ $number } · { $head } → { $base }
   *[other] #{ $number } · { $head } → { $base }
}

# The Checks tab when GitHub couldn't be asked: gh isn't installed. $since says since when, such as '4 min ago'.
review-checks-refresh-failed-unavailable = { $forge ->
    [gitlab] Impossible d'interroger GitLab : la CLI de GitLab, glab, n'est pas installée ou ne démarre pas. Premier échec { $since } ; les informations affichées peuvent être obsolètes.
   *[other] Impossible d'interroger GitHub : la CLI de GitHub, gh, n'est pas installée ou ne démarre pas. Premier échec { $since } ; les informations affichées peuvent être obsolètes.
}

# The Checks tab when GitHub couldn't be asked: gh isn't signed in. $since says since when.
review-checks-refresh-failed-not-authenticated = { $forge ->
    [gitlab] Impossible d'interroger GitLab : glab n'est pas connecté ; exécutez la commande ci-dessous. Premier échec { $since } ; les informations affichées peuvent être obsolètes.
   *[other] Impossible d'interroger GitHub : gh n'est pas connecté ; exécutez la commande ci-dessous. Premier échec { $since } ; les informations affichées peuvent être obsolètes.
}

# The Checks tab when GitHub couldn't be asked: rate limited. $since says since when.
review-checks-refresh-failed-rate-limited = { $forge ->
    [gitlab] Impossible d'interroger GitLab : GitLab limite les requêtes. Premier échec { $since } ; les informations affichées peuvent être obsolètes.
   *[other] Impossible d'interroger GitHub : GitHub limite les requêtes. Premier échec { $since } ; les informations affichées peuvent être obsolètes.
}

# The Checks tab when GitHub couldn't be asked: gh failed. $since says since when.
review-checks-refresh-failed-failed = { $forge ->
    [gitlab] Impossible d'interroger GitLab : glab a échoué, et le journal d'Ensemblr en donne la raison. Premier échec { $since } ; les informations affichées peuvent être obsolètes.
   *[other] Impossible d'interroger GitHub : gh a échoué, et le journal d'Ensemblr en donne la raison. Premier échec { $since } ; les informations affichées peuvent être obsolètes.
}

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = Ouvrir l'aperçu Vercel

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = Ouvrir l'aperçu Netlify

# A row of the band's overflow menu: create a pull request. Keep it short.
review-checks-menu-create-pr = { $forge ->
    [gitlab] Créer la MR
   *[other] Créer la PR
}

# A row of the band's overflow menu: create a draft pull request. Keep it short.
review-checks-menu-create-draft-pr = { $forge ->
    [gitlab] Créer une MR brouillon…
   *[other] Créer une PR brouillon…
}
# A row of the band's overflow menu: create the pull request on its forge's site. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-pr-on-forge = { $forge ->
    [github] Créer la PR sur GitHub
    [gitlab] Créer la MR sur GitLab
   *[other] Créer la PR sur la forge
}

# The branch facts: nothing is uncommitted.
review-checks-uncommitted-none = Rien de non commité

# The branch facts: how many files are uncommitted.
review-checks-uncommitted = { $count ->
    [one] { $count } fichier non commité
   *[other] { $count } fichiers non commités
}

# The merge summary when files conflict. $count is how many.
review-checks-merge-blocked-conflicts = Bloquée par { $count ->
    [one] { $count } fichier en conflit
   *[other] { $count } fichiers en conflit
}

# The merge summary when checks fail. $count is how many.
review-checks-merge-blocked-failing = Bloquée par { $count ->
    [one] { $count } vérification en échec
   *[other] { $count } vérifications en échec
}

# The merge summary while checks run. $count is how many.
review-checks-merge-waiting = En attente de { $count ->
    [one] { $count } vérification en cours
   *[other] { $count } vérifications en cours
}

# The merge summary when nothing blocks. $count is the commits ahead, $base the base branch.
review-checks-merge-merges = Fusionne { $count ->
    [one] { $count } commit
   *[other] { $count } commits
} dans { $base }

# One item of the merge summary's second line: open todos. The items are joined with ' · ' and the first letter of the line is capitalised.
review-checks-merge-open-todos = { $count ->
    [one] { $count } tâche ouverte
   *[other] { $count } tâches ouvertes
}

# One item of the merge summary's second line: unresolved comments.
review-checks-merge-unresolved-comments = { $count ->
    [one] { $count } commentaire non résolu
   *[other] { $count } commentaires non résolus
}

# The branch facts: the branch was never pushed.
review-checks-unpushed-never = Pas encore poussée

# The branch facts: nothing to push. $upstream is the upstream branch.
review-checks-unpushed-up-to-date = À jour avec { $upstream }

# The branch facts: commits not pushed. $count is how many, $upstream the upstream branch.
review-checks-unpushed = { $count ->
    [one] { $count } commit non poussé vers { $upstream }
   *[other] { $count } commits non poussés vers { $upstream }
}

# The branch against its base. $ahead and $behind are commit counts, $base is the base branch.
review-checks-against = { $ahead } en avance, { $behind } en retard sur { $base }

# A conflict's kind after its file: a merge or rebase is in progress.
review-checks-conflict-unmerged = Non fusionné

# A conflict's kind after its file: it conflicts with the base branch.
review-checks-conflict-with-base = En conflit avec la base

# Who wrote a comment: the user.
review-checks-author-you = Vous

# Who wrote a comment: an agent whose Session has no name.
# Same as English.
review-checks-author-agent = Agent

# The Comments heading's count of unresolved threads.
review-checks-unresolved = { $count } non résolus

# A fold's count row for checks that passed or were skipped.
review-checks-fold-passed = { $count } réussies ou ignorées

# A fold's count row for resolved threads.
review-checks-fold-resolved = { $count ->
    [one] { $count } fil résolu
   *[other] { $count } fils résolus
}
# A line under the Checks heading: the forge still shows the head from before a push, so these checks are the previous run's.
review-checks-previous-run = Issu de l'exécution précédente. La nouvelle exécution n'est pas encore signalée.
# The merge request's approvals: it has all it needs (GitLab).
review-checks-approvals-approved = Approuvée
# The merge request's approvals: how many are missing (GitLab). $count is zero when GitLab says it isn't approved without counting.
review-checks-approvals-missing = { $count ->
    [0] Pas encore approuvée
    [one] 1 approbation manquante
   *[other] { $count } approbations manquantes
}
# The merge request's approvals: GitLab didn't say how many are missing, so it is not known.
review-checks-approvals-unknown = Approbations : inconnues
# What GitLab says of a merge request's merge: the source branch has to be rebased.
review-checks-detail-needs-rebase = GitLab : la branche doit être rebasée
# What GitLab says of a merge request's merge: it is a draft.
review-checks-detail-draft = GitLab : c'est un brouillon
# What GitLab says of a merge request's merge: its pipeline runs.
review-checks-detail-checks-running = GitLab : le pipeline est en cours
# What GitLab says of a merge request's merge: the pipeline has to pass first.
review-checks-detail-checks-must-pass = GitLab : le pipeline doit d'abord réussir
# What GitLab says of a merge request's merge: it needs approvals.
review-checks-detail-not-approved = GitLab : elle attend des approbations
# What GitLab says of a merge request's merge: a reviewer asked for changes.
review-checks-detail-changes-requested = GitLab : un relecteur a demandé des modifications
# What GitLab says of a merge request's merge: discussions are unresolved.
review-checks-detail-discussions-unresolved = GitLab : des discussions ne sont pas résolues
# What GitLab says of a merge request's merge: a merge policy or an external check blocks it.
review-checks-detail-policy = GitLab : une règle de fusion ou une vérification externe la bloque
# What GitLab says of a merge request's merge: it conflicts with its target.
review-checks-detail-conflict = GitLab : elle est en conflit avec sa branche cible
# What GitLab says of a merge request's merge: it is still working it out.
review-checks-detail-checking = GitLab : détermine encore si elle peut être fusionnée
# What GitLab says of a merge request's merge: it can merge.
review-checks-detail-mergeable = GitLab : elle peut être fusionnée
# What GitLab says of a merge request's merge, in a status this version doesn't know. $status is GitLab's own spelling.
review-checks-detail-other = GitLab indique : { $status }
