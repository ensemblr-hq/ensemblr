## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Passer depuis Ensemblr 0.2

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
cutover-applying = Ajout en cours…

# Headline when the plan is ready.
cutover-ready = Prêt pour l’ajout

# Explains the ready plan.
cutover-ready-detail = Vérifiez le plan ci-dessous avant de l’appliquer. Si quelque chose change, vérifiez le nouveau plan avant de continuer.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 est toujours en cours d’exécution

# Explains the blocked state.
cutover-blocked-detail = Quittez Ensemblr 0.2, puis relancez la vérification.

# Headline when there is nothing to move.
cutover-empty = Rien à ajouter

# Explains the empty state.
cutover-empty-detail = Vous pouvez appliquer ce plan pour terminer la vérification de ce dossier.

# Headline when the scan failed.
cutover-failed = Ensemblr n’a pas pu terminer la vérification

# Headline after the plan ran.
cutover-applied = Vérification terminée

# Headline when everything was already moved.
cutover-repeated = Aucun nouveau projet, espace de travail ou session n’a été repris.

# Button that scans again.
cutover-try-again = Vérifier à nouveau

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Seule une copie installée d’Ensemblr peut effectuer cette opération.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = En attente du daemon d'Ensemblr.

# Summary row label.
cutover-projects = Projets

# Summary row label.
cutover-workspaces = Espaces de travail

# Summary row label.
cutover-sessions = Sessions reprenables

# Summary row label: items left behind.
cutover-skipped = Laissés dans Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = Non repris

# A row's verdict before a run: the item will be moved.
cutover-adopt = Sera ajouté

# A row's verdict once cutover ran.
cutover-adopted = Ajouté

# A row's verdict: the item is already here.
cutover-already-present = Déjà présent

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = { $projects } { $projects ->
        [one] projet ajouté
       *[other] projets ajoutés
    }, { $workspaces } { $workspaces ->
        [one] espace de travail ajouté
       *[other] espaces de travail ajoutés
    } et { $sessions } { $sessions ->
        [one] session reprenable ajoutée
       *[other] sessions reprenables ajoutées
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

# Heading for confirming the suggested root folder.
cutover-root-title = Confirmer le dossier racine

# Why the folder needs confirmation.
cutover-root-detail = Confirmez le dossier utilisé par Ensemblr 0.2. Si vous en choisissez un autre, la version 0.2 continuera à utiliser l’ancien emplacement.

# Explains why the folder picker is unavailable.
cutover-environment-root = Une variable d’environnement définit ce dossier.

# What Apply changes and what to close before continuing.
cutover-before-apply = Les changements commencent lorsque vous choisissez Appliquer. Ensemblr laisse intacts la base de données de la version 0.2 et les fichiers de vos espaces de travail. Quittez Ensemblr 0.2 avant de continuer.

# Explains which root Ensemblr uses after Apply.
cutover-root-after-apply = Après application du plan, Ensemblr utilisera ce dossier comme dossier racine, même si rien n’est à importer.
cutover-fixed-root-recovery = Ensemblr ne peut pas utiliser ce dossier racine. Modifiez la variable d’environnement qui le définit, puis redémarrez Ensemblr et son daemon.

# Confirms the proposed folder and checks it.
cutover-confirm-root = Confirmer le dossier

# Opens the folder picker.
cutover-change-root = Choisir un autre dossier

# Returns to the root selection step.
cutover-review-root = Changer de dossier

# The proposed folder does not exist.
cutover-root-missing = Ensemblr n’a pas trouvé ce dossier. Restaurez-le avant de le confirmer.

# The confirmed folder was replaced during Apply.
cutover-root-changed = Ce dossier a été remplacé pendant l’application du plan.

# Some evidence about the old installation could not be read.
cutover-evidence = Ensemblr n’a pas pu vérifier une partie de l’installation 0.2. Confirmez le dossier pour voir ce qui peut être repris.

# Recovery when some of the requested changes may already be in place.
cutover-review-again = Certains changements ont peut-être déjà été effectués. Vous pouvez relancer la vérification et examiner un nouveau plan sans risque.
cutover-root-interrupted = Certains changements ont peut-être déjà été effectués. Confirmez le dossier et vérifiez le nouveau plan. Quittez Ensemblr 0.2 avant de continuer. Sa base de données et les fichiers de vos espaces de travail restent intacts.

# Opens the confirmation for turning off future offers.
cutover-decline = Ne plus proposer

# Heading of the permanent decline confirmation.
cutover-decline-title = Ne plus proposer cette vérification ?

# Explains how to open the review manually after declining.
cutover-decline-detail = Vous pouvez toujours l’ouvrir depuis le menu de l’application ou la palette de commandes avec « Passer depuis Ensemblr 0.2… ».

# Turns off future offers.
cutover-decline-confirm = Ne plus proposer

# Closes the permanent decline confirmation.
cutover-cancel = Annuler

# Heading of the settings section.
cutover-settings = Paramètres

# The same settings file is already in use.
cutover-settings-shared = Les deux versions utilisent le même fichier de paramètres. Vos paramètres actuels s’appliquent déjà.
cutover-settings-source = Fichier de paramètres d’Ensemblr 0.2
cutover-settings-destination = Fichier de paramètres de cette version

# Explains why imported executable settings need review.
cutover-settings-run-later = Les scripts, commandes et chemins d’exécutables importés peuvent être utilisés plus tard pour lancer des programmes. Vérifiez leurs valeurs avant d’appliquer le plan.

# Heading for settings that will be imported.
cutover-settings-imported = Paramètres à importer

# Heading for settings already set in the destination.
cutover-settings-kept = Paramètres déjà définis

# Heading for settings the plan will skip.
cutover-settings-skipped = Paramètres à ignorer

# A managed setting needs separate setup.
cutover-settings-managed = Paramètre géré. Configurez-le séparément dans cette version.

# This version cannot use the value.
cutover-settings-invalid = Cette version ne peut pas utiliser cette valeur.

# An existing setting conflicts with the proposed value.
cutover-settings-conflict = En conflit avec un paramètre déjà utilisé.

# Counts of Projects, Workspaces and resumable Sessions found.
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

# Counts by outcome before or after Apply.
cutover-outcome-summary = { $adopt } { $tense ->
        [applied] { $adopt ->
            [one] ajouté
           *[other] ajoutés
        }
       *[review] { $adopt ->
            [one] sera ajouté
           *[other] seront ajoutés
        }
    } · { $present } { $present ->
        [one] déjà présent
       *[other] déjà présents
    } · { $skipped } { $skipped ->
        [one] laissé dans la 0.2
       *[other] laissés dans la 0.2
    } · { $omitted } { $omitted ->
        [one] non repris
       *[other] non repris
    }{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } autre type non repris, nombre inconnu
       *[other] { " · " }{ $unknown } autres types non repris, nombres inconnus
    }

# Heading for settings imported by Apply.
cutover-settings-imported-done = Paramètres importés

# Heading for settings skipped by Apply.
cutover-settings-skipped-done = Paramètres ignorés
