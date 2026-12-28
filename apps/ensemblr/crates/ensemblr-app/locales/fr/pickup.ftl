## Issue pickup in Repository → Scripts (ADR 0275): its rows, its Add and Edit dialog, the ready marker's menu and a run's record. Tracker names, branches, Workspace names, spans and file names stay as written.

# The section's title.
pickup-title = Prise en charge des tickets
# What the section is for.
pickup-intro = Lance des agents pour les tickets prêts.
pickup-empty = Ce projet ne prend en charge aucun ticket.
pickup-loading = Lecture des prises en charge…
# Button that opens the dialog for a new pickup.
pickup-add = Ajouter une prise en charge
pickup-edit = Modifier
# Menu item of a row.
pickup-remove = Supprimer…
# Menu item on a pickup the Workspace removes: puts the block back.
pickup-keep = Conserver
# Button that opens the menu of statuses and labels.
pickup-choose = Choisir
# Tooltip of a row's ⋯ button.
pickup-more = Plus
# A refused write: somebody else changed settings.toml meanwhile.
pickup-file-changed = Le fichier a changé depuis sa lecture ; rien n'a été enregistré. Refaites le changement.
pickup-file-unwritable = Rien n'a été enregistré. L'écrire ferait perdre une partie de settings.toml : faites la modification dans le fichier.

# The card of teams and projects whose issues are picked up.
pickup-scope-title = Tickets provenant de
pickup-scope-linear-teams = Équipes Linear
pickup-scope-linear-teams-hint = Détermine aussi les tickets Linear affichés ici dans le backlog.
pickup-scope-linear-teams-all = Toutes les équipes de ces projets
pickup-scope-linear-projects = Projets Linear
pickup-scope-linear-projects-all = Tous les projets de ces équipes
pickup-scope-kaneo-projects = Projets Kaneo
# A list of teams or projects with nothing in it. $tracker is Linear or Kaneo.
pickup-scope-none = Aucun : les tickets de { $tracker } ne sont pas pris en charge
pickup-scope-add-team = Ajouter une équipe
pickup-scope-add-linear-project = Ajouter un projet Linear
pickup-scope-add-kaneo-project = Ajouter un projet Kaneo
# Tooltip of a chip's × button. $name is the team or project.
pickup-scope-remove-tip = Supprimer { $name }
# Under a list that the Workspace changes. $entries is the list on the base branch.
pickup-scope-merged = Sur la branche de base : { $entries }
pickup-scope-merged-none = Sur la branche de base : aucun
# Under a list of the file that isn't used, because the user picked links for the tracker in Repository → Issues. $tracker is Linear or Kaneo.
pickup-scope-picked = Non utilisé : le choix fait pour { $tracker } dans { settings-pane-issues } compte à la place.
pickup-scope-from-app = Choisi dans { settings-pane-issues }.
# Tooltip of a chip no connected account knows.
pickup-scope-unknown = Aucun compte connecté ne connaît cet élément.
pickup-scope-repository = Dépôt

# Before the ready status or label of a row, which follows it.
pickup-row-marked = Tickets marqués
# $active is how many picked-up Sessions are at work, $limit how many are allowed.
pickup-row-at-work = { $active } sur { $limit } en cours
# $limit is the most Sessions at once, 1 to 10.
pickup-row-at-most = Au plus { $limit } à la fois
pickup-row-batched = Une session pour tous les tickets prêts
pickup-row-unbatched = Une session par ticket
# $ago is a span such as 4m. $started and $left are counts of issues.
pickup-row-latest = Dernière fois il y a { $ago } : { $started } lancés, { $left } ignorés
# $ago is a span such as 4m.
pickup-row-latest-none = Dernière fois il y a { $ago } : aucun ticket n'était prêt
pickup-row-latest-checked = Dernière fois il y a { $ago } : vérification d’archivage
pickup-row-changed = Son statut ou son prompt a changé depuis son activation. Vérifiez-les et réactivez la prise en charge.
# Under a pickup that is off because what is picked under Repository → Issues is no longer what it was when the user turned it on.
pickup-row-links-changed = Le choix fait dans { settings-pane-issues } a changé depuis son activation. Vérifiez-le et réactivez la prise en charge.
pickup-repository-changed = Lors de son activation, les tickets venaient de { $approved }. Ils viennent maintenant de { $now }. Réactivez la prise en charge pour l'utiliser.
pickup-repository-gone = Lors de son activation, les tickets venaient de { $approved }. Aucun dépôt n'est lu maintenant. Réactivez la prise en charge.
pickup-repository-new = Aucun dépôt n'était lu lors de son activation. Les tickets viennent maintenant de { $now }. Réactivez la prise en charge pour l'utiliser.
pickup-row-not-merged = Non fusionné
# Over the keys the Workspace changes. $branch is the Workspace's branch.
pickup-row-after-merge = Après la fusion de { $branch } :
# A pickup the Workspace removes. $branch is its branch.
pickup-row-removed = { $branch } la supprime. Elle s'exécute jusqu'à sa fusion.
# Tooltip of the switch of a pickup that isn't merged.
pickup-row-switch-not-merged = Fusionnez d'abord : seul ce qui figure sur la branche de base s'exécute.

pickup-skip-linear = Les tickets Linear ne sont pas pris en charge : indiquez au moins une équipe ou un projet.
pickup-skip-kaneo = Les tickets Kaneo ne sont pas pris en charge : indiquez au moins un projet.
# $tracker is Linear or Kaneo. The pick made in Repository → Issues is damaged on that Machine.
pickup-skip-links-unreadable = Les tickets de { $tracker } ne sont pas pris en charge : le choix fait dans { settings-pane-issues } est illisible.
# $key is a Linear team's key.
pickup-skip-team-ambiguous = { $key } désigne une équipe dans plusieurs organisations Linear et est donc ignoré. Choisissez l'équipe dans la liste pour désigner la bonne.
# $key is a Kaneo project's key.
pickup-skip-project-ambiguous = { $key } désigne un projet dans plusieurs organisations Kaneo et est donc ignoré. Choisissez le projet dans la liste pour désigner le bon.
pickup-forge-unknown = Impossible d’identifier la forge du dépôt. Si vous n’utilisez que Linear ou Kaneo, définissez git.forge = "none".
pickup-skip-unknown-link = Aucun compte { $tracker } connecté ne connaît { $name }, aucun ticket n'y est donc pris en charge.
pickup-skip-unknown-marker = Il n'existe ni étiquette ni statut ouvert nommé { $marker } ({ $trackers }), aucun ticket n'est donc prêt.

pickup-form-add-title = Ajouter une prise en charge de tickets
# $name is the pickup.
pickup-form-edit-title = Modifier { $name }
pickup-form-name = Nom
pickup-form-status = Statut prêt
pickup-form-label = Étiquette prêt
pickup-form-status-or-label = Statut ou étiquette prêt
# Same as English.
pickup-form-prompt = Prompt
pickup-form-prompt-hint = Le lien du ticket est ajouté à la suite.
# Field label: how often it looks for issues.
pickup-form-every = Tous les
# Field label: the most Sessions at once.
pickup-form-at-most = Au plus
# After the At most field.
pickup-form-at-most-unit = tickets à la fois
pickup-form-at-most-unit-batched = sessions à la fois
pickup-form-batch = Prendre les tickets prêts ensemble
pickup-form-batch-help = Une seule session prend tous les tickets prêts, jusqu'à { $count } à la fois.
# $workspace is the Workspace whose settings.toml is written.
pickup-form-saved-in = Enregistré dans { $workspace }. S'applique une fois cette branche fusionnée.
pickup-form-turns-off = La prise en charge sera désactivée à la fusion, jusqu'à ce que vous la réactiviez.
pickup-form-stale = Le fichier a changé depuis l'ouverture de cette boîte de dialogue. Fermez-la et rouvrez-la.
pickup-form-add = Ajouter
pickup-form-save = Enregistrer
pickup-form-saving = Enregistrement…

pickup-problem-name = Utilisez des lettres, des chiffres et des traits d'union, 64 caractères au maximum.
pickup-problem-name-taken = Une autre automatisation porte ce nom.
pickup-problem-marker = Saisissez le statut ou l'étiquette.
pickup-problem-prompt = Saisissez un prompt.
pickup-problem-goal = Un prompt ne peut pas être une commande /goal. Vous seul pouvez fixer un objectif.
pickup-problem-every = Saisissez un entier suivi de s, m ou h, par exemple 15m.
pickup-problem-every-short = L'intervalle minimal est 1m.
pickup-problem-at-most = Saisissez un nombre de 1 à 10.

# A group of the ready marker's menu. $forge is GitHub or GitLab.
pickup-choices-labels = Étiquettes { $forge }
pickup-choices-reading = Lecture des statuts…
pickup-choices-reading-labels = Lecture des étiquettes…
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-choices-failed = Impossible de lire { $tracker } pour le moment. Vous pouvez quand même saisir le nom.
pickup-choices-no-team = Indiquez d'abord une équipe.
pickup-choices-no-project = Indiquez d'abord un projet.
# $tracker is Linear or Kaneo. Every link was removed under Repository → Issues, which counts instead of the file.
pickup-choices-none-picked = Les tickets de { $tracker } ne sont pas pris en charge : rien n'est choisi dans { settings-pane-issues }.
pickup-choices-no-status = { $tracker } n'a aucun statut ouvert de ce nom.
pickup-choices-no-label = { $tracker } n'a aucune étiquette de ce nom.
# $teams is a list of team or project keys.
pickup-choices-partly = Absent de certaines équipes : manque dans { $teams }.
pickup-choices-partly-projects = Absent de certains projets : manque dans { $projects }.

pickup-remove-title = Supprimer { $name } ?
# $workspace is the Workspace whose settings.toml is written.
pickup-remove-body = Sera supprimé du settings.toml de { $workspace }. La prise en charge s'exécute jusqu'à la fusion de cette branche.
pickup-remove-body-unmerged = Sera supprimé du settings.toml de { $workspace }.
pickup-remove-ok = Supprimer

pickup-run-show = Voir l'exécution
# $name is the pickup.
pickup-run-title = Dernière exécution de { $name }
pickup-run-started = Lancés
pickup-run-left-out = Ignorés
# A reason issues were left out; their identifiers follow it.
pickup-run-taken = Possède déjà un espace de travail
pickup-run-over-limit = Limite dépassée
# $reason says why.
pickup-run-not-created = Son espace de travail n'a pas été créé : { $reason }
pickup-run-interrupted = Arrêté avant le lancement
# After the first identifiers of a long list.
pickup-run-more = et { $count } de plus
pickup-run-more-left-out = { $count ->
        [one] { $count } ticket supplémentaire a été ignoré.
        [many] { $count } tickets supplémentaires ont été ignorés.
       *[other] { $count } tickets supplémentaires ont été ignorés.
    }
pickup-run-none-ready = Aucun ticket n'était prêt.
pickup-run-archive-check = Vérification des espaces de travail terminés à archiver. Les nouveaux tickets attendent l’intervalle.
pickup-run-looking = Recherche de tickets prêts…
# After an issue whose agent never started. $reason says why.
pickup-run-not-started = Son agent n'a pas démarré : { $reason }
pickup-run-starting = Démarrage de son agent…
# Where an issue's Workspace name would be once it is gone.
pickup-run-gone = Espace de travail supprimé
pickup-run-archived = { $workspace } (archivé)
pickup-run-not-connected = Aucune connexion à { $tracker } là-bas.
pickup-run-truncated = { $tracker } contient plus de tickets qu'une exécution n'en lit.
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-run-unread = Impossible de lire { $tracker }.
# $tool is gh or glab.
pickup-run-unread-missing = Impossible de lire { $tracker } : { $tool } n'est pas installé.
pickup-run-unread-signed-out = Impossible de lire { $tracker } : { $tool } n'est pas connecté.
pickup-run-unread-limited = Impossible de lire { $tracker } : les requêtes sont limitées.