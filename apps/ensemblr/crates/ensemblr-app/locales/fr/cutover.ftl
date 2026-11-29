## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Migrer depuis Ensemblr 0.2

# Closes the review.
cutover-close = Fermer

# Copies the review as a text report.
cutover-copy-report = Copier le rapport

# Button that runs the reviewed plan.
cutover-run = Lancer la bascule

# Leaves a review with nothing left to run.
cutover-done = Terminé

# Shown while the old installation is scanned.
cutover-scanning = Vérification de l'installation existante…

# Shown while the plan runs.
cutover-applying = Déplacement des éléments vérifiés…

# Headline when the plan is ready.
cutover-ready = Prêt à migrer

# Explains the ready plan.
cutover-ready-detail = Passez chaque élément en revue ci-dessous. Lancer la bascule applique exactement ce plan. Si la source change, Ensemblr s'arrête avant d'écrire.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Quittez Ensemblr 0.2 avant de continuer.

# Explains the blocked state.
cutover-blocked-detail = Ensemblr vérifiera à nouveau une fois l'ancienne app et son daemon arrêtés.

# Headline when there is nothing to move.
cutover-empty = Rien à migrer

# Explains the empty state.
cutover-empty-detail = Aucun projet, espace de travail ni session reprenable n'a été trouvé dans les dossiers d'Ensemblr 0.2.

# Headline when the scan failed.
cutover-failed = Ensemblr n'a pas pu vérifier l'installation existante.

# Headline after the plan ran.
cutover-applied = Bascule terminée

# Headline when everything was already moved.
cutover-repeated = Tout était déjà en place

# Button that scans again.
cutover-try-again = Vérifier à nouveau

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Seule une version Release peut lancer la bascule.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = En attente du daemon d'Ensemblr.

# How to go back to Ensemblr 0.2 after cutover.
cutover-rollback = Les fichiers d'Ensemblr 0.2 sont toujours là où ils étaient. Pour revenir en arrière, quittez cet Ensemblr et rouvrez la 0.2.

# The place items move from; a product name.
# Same as English.
cutover-source = Ensemblr 0.2

# The place items move to: this Release build; a channel name.
# Same as English.
cutover-destination = Release

# Summary row label.
cutover-projects = Projets

# Summary row label.
cutover-workspaces = Espaces de travail

# Summary row label.
cutover-sessions = Sessions reprenables

# Summary row label: items left behind.
cutover-skipped = Laissés dans Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = Non migrés

# A row's verdict before a run: the item will be moved.
cutover-adopt = Sera migré

# A row's verdict once cutover ran.
cutover-adopted = Migré

# A row's verdict: the item is already here.
cutover-already-present = Déjà présent

# The summary's labels, read after their number: "3 will move".
cutover-already-present-count = déjà présents

cutover-skipped-count = laissés dans la 0.2

# The summary's two rows: what the scan found, and what happens to it.
cutover-found = Trouvé

cutover-outcome = Résultat

cutover-not-migrated-count = non migrés

# The summary's label for moved items, after a run: "3 moved".
cutover-adopt-count-moved = migrés

# The summary's label for items that will move, before a run: "3 will move".
cutover-adopt-count-will = seront migrés

# The noun after a number of Projects in the summary; singular.
cutover-project-one = projet

# The noun after a number of Projects in the summary; plural.
cutover-project-other = projets

# The noun after a number of Workspaces in the summary; singular.
cutover-workspace-one = espace de travail

# The noun after a number of Workspaces in the summary; plural.
cutover-workspace-other = espaces de travail

# The noun after a number of resumable Sessions in the summary; singular.
cutover-session-one = session reprenable

# The noun after a number of resumable Sessions in the summary; plural.
cutover-session-other = sessions reprenables

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = { $projects } { $projects ->
        [one] projet migré
       *[other] projets migrés
    }, { $workspaces } { $workspaces ->
        [one] espace de travail migré
       *[other] espaces de travail migrés
    } et { $sessions } { $sessions ->
        [one] session reprenable migrée
       *[other] sessions reprenables migrées
    }.

# A kind of data cutover doesn't move.
cutover-not-migrated-board = Colonnes et ordre du tableau
cutover-not-migrated-pins = Espaces de travail épinglés
cutover-not-migrated-chat-tabs = Onglets de discussion ouverts et leur ordre
cutover-not-migrated-ui-preferences = Préférences de fenêtre et d'interface

# One kind of data not moved, whose count Ensemblr 0.2 never kept; singular. Shown after a number of kinds.
cutover-not-counted-one = autre type non migré, nombre inconnu

# The same, plural.
cutover-not-counted-other = autres types non migrés, nombres inconnus

# A row's count when Ensemblr 0.2 kept none.
cutover-observed-unknown = Non compté dans Ensemblr 0.2

# A row's count in Ensemblr 0.2. { $count } is a number.
cutover-observed-count = { $count } trouvés dans Ensemblr 0.2

# Why an item is left in Ensemblr 0.2.
cutover-skip-unsafe-path = Chemin non sûr
cutover-skip-missing = Le chemin n'existe plus
cutover-skip-not-directory = Un dossier était attendu
cutover-skip-not-repository = Aucun dépôt Git pris en charge
cutover-skip-broken-worktree = Worktree Git cassé
cutover-skip-branch-collision = Branche déjà utilisée par un autre espace de travail
cutover-skip-session-collision = Session appartenant déjà à un autre espace de travail
cutover-skip-malformed-config = La configuration n'a pas pu être lue en toute sécurité

# A Harness's name; product names, keep as is.
# Same as English.
cutover-harness-claude-code = Claude Code
# Same as English.
cutover-harness-codex = Codex
# Same as English.
cutover-harness-pi = Pi
cutover-harness-fake = Agent de test

# A skipped item 0.2's files don't name.
cutover-unreadable-item = Élément illisible
