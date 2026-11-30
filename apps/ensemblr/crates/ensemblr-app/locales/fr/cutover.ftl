## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Migrer depuis Ensemblr 0.2

# Closes the review.
cutover-close = Pas maintenant

# Copies the review as a text report.
cutover-copy-report = Copier le rapport

# Button that runs the reviewed plan.
cutover-run = Appliquer

# Leaves a review with nothing left to run.
cutover-done = Terminé

# Shown while the old installation is scanned.
cutover-scanning = Vérification de l'installation existante…

# Shown while the plan runs.
cutover-applying = Déplacement des éléments vérifiés…

# Headline when the plan is ready.
cutover-ready = Prêt à migrer

# Explains the ready plan.
cutover-ready-detail = Vérifiez le plan ci-dessous avant de l’appliquer. Si quelque chose change, vérifiez le nouveau plan avant de continuer.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 est toujours en cours d’exécution

# Explains the blocked state.
cutover-blocked-detail = Quittez Ensemblr 0.2, arrêtez son démon, puis relancez la vérification.

# Headline when there is nothing to move.
cutover-empty = Rien à migrer

# Explains the empty state.
cutover-empty-detail = Vous pouvez appliquer ce plan pour terminer la vérification de ce dossier.

# Headline when the scan failed.
cutover-failed = Ensemblr n’a pas pu terminer la vérification

# Headline after the plan ran.
cutover-applied = Bascule terminée

# Headline when everything was already moved.
cutover-repeated = Aucun nouveau projet, espace de travail ou session n’a été repris.

# Button that scans again.
cutover-try-again = Vérifier à nouveau

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Seule une version Release peut lancer la bascule.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = En attente du daemon d'Ensemblr.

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

cutover-root-title = Confirmer le dossier des espaces de travail

cutover-root-detail = Confirmez le dossier utilisé par Ensemblr 0.2. Si vous en choisissez un autre, la version 0.2 continuera à utiliser l’ancien emplacement.

cutover-environment-root = Une variable d’environnement définit ce dossier.

cutover-before-apply = Les changements commencent lorsque vous choisissez Appliquer. Ensemblr laisse intacts la base de données de la version 0.2 et les fichiers de vos espaces de travail. Quittez la version 0.2 et arrêtez son démon avant de continuer.

cutover-linux-settings = Sous Linux, les deux versions d’Ensemblr utilisent le même fichier de configuration.

cutover-confirm-root = Confirmer le dossier

cutover-change-root = Choisir un autre dossier

cutover-review-root = Changer de dossier

cutover-root-missing = Ensemblr n’a pas trouvé ce dossier. Restaurez-le avant de le confirmer.

cutover-root-changed = Ce dossier a été remplacé pendant l’application du plan. Confirmez-le à nouveau et vérifiez le nouveau plan.

cutover-evidence = Ensemblr n’a pas pu vérifier une partie de l’installation 0.2. Confirmez le dossier pour voir ce qui peut être repris.

cutover-review-again = Certains changements ont peut-être déjà été effectués. Vous pouvez relancer la vérification et examiner un nouveau plan sans risque.

cutover-decline = Ne plus proposer

cutover-decline-title = Ne plus proposer cette vérification ?

cutover-decline-detail = Vous pouvez toujours l’ouvrir depuis le menu de l’application ou la palette de commandes avec «Passer depuis Ensemblr 0.2…».

cutover-decline-confirm = Ne plus proposer

cutover-cancel = Annuler

cutover-settings = Paramètres

cutover-settings-shared = Vos paramètres actuels s’appliquent déjà.

cutover-settings-run-later = Les scripts, commandes et chemins d’exécutables importés peuvent être utilisés plus tard pour lancer des programmes. Vérifiez leurs valeurs avant d’appliquer le plan.

cutover-settings-imported = Paramètres à importer

cutover-settings-kept = Paramètres déjà définis

cutover-settings-skipped = Paramètres à ignorer

cutover-settings-managed = Paramètre géré. Configurez-le séparément dans cette version.

cutover-settings-invalid = Cette version ne peut pas utiliser cette valeur.

cutover-settings-conflict = En conflit avec un paramètre déjà utilisé.

cutover-found-summary = { $projects } { $projects ->
        [one] projet
       *[other] projets
    } · { $workspaces } { $workspaces ->
        [one] espace de travail
       *[other] espaces de travail
    } · { $sessions } { $sessions ->
        [one] session reprenable
       *[other] sessions reprenables
    }

cutover-outcome-summary = { $adopt } { $tense ->
        [applied] { $adopt ->
            [one] migré
           *[other] migrés
        }
       *[review] { $adopt ->
            [one] sera migré
           *[other] seront migrés
        }
    } · { $present } { $present ->
        [one] déjà présent
       *[other] déjà présents
    } · { $skipped } { $skipped ->
        [one] laissé dans la 0.2
       *[other] laissés dans la 0.2
    } · { $omitted } { $omitted ->
        [one] non migré
       *[other] non migrés
    }{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } autre type non migré, nombre inconnu
       *[other] { " · " }{ $unknown } autres types non migrés, nombres inconnus
    }

cutover-settings-imported-done = Paramètres importés

cutover-settings-skipped-done = Paramètres ignorés
