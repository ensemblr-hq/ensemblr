## Builder C's words (ADR 0115): the Backlog's and the Workspaces from issues' codes, the Board's issue cards and toolbar, and the new Workspace dialog's Issues tab.

# What `failure` says. Case: no-linked-issue.
integrations-trackers-failure-no-linked-issue = Cet espace de travail n'a pas été créé à partir d'un ticket.
# What `failure` says. Case: issue-not-taken.
integrations-trackers-failure-issue-not-taken = Ce ticket ne concerne pas ce dépôt. Choisissez un autre dépôt ou ajoutez l'équipe ou le projet du ticket dans Réglages › { settings-rows-repository } › { settings-pane-issues }.
integrations-trackers-failure-issue-links-unreadable = Le choix fait pour ce dépôt dans Réglages › { settings-rows-repository } › { settings-pane-issues } est illisible. Il n'accepte aucun ticket et ne peut pas être modifié sur cette machine.
# A change under Repository → Issues was refused, because it would have copied a list the settings file has a mistake in. $key is where, such as linear.projects.
integrations-trackers-failure-issue-links-file-unread = Rien n'a été modifié : { $key } est illisible dans .ensemblr/settings.toml. Corrigez-le dans ce fichier, puis réessayez.
# The same for a settings file that doesn't parse at all.
integrations-trackers-failure-issue-links-file-unparseable = Rien n'a été modifié : .ensemblr/settings.toml est illisible. Corrigez le fichier, puis réessayez.
# What `notice` says.
integrations-trackers-notice-team-key-ambiguous = La clé d'équipe { $key } est utilisée dans { $organizations }. Choisissez la bonne équipe dans Réglages › { settings-rows-repository } › { settings-pane-issues }.
# The toast after a dismissal.
integrations-trackers-dismissed = Ticket masqué du backlog de cet ordinateur.
# The source facet's choices. Case: all.
integrations-trackers-source-all = Tous les tickets
# The source facet's choices. Case: linear.
# Same as English.
integrations-trackers-source-linear = Linear
# The source facet's choices. Case: github.
# Same as English.
integrations-trackers-source-github = GitHub
# The source facet's choices. Case: gitlab.
# Same as English.
integrations-trackers-source-gitlab = GitLab
# The sort's choices. Case: priority.
integrations-trackers-sort-priority = Priorité
# The sort's choices. Case: updated.
integrations-trackers-sort-updated = Dernière mise à jour
# The Assignee filter with nobody chosen.
integrations-trackers-anyone = Tout le monde
# The Assignee filter's signed-in user.
integrations-trackers-me = Moi
# The Assignee filter's nobody.
integrations-trackers-unassigned = Non assigné
# The Assignee menu's heading over the people.
integrations-trackers-assignee = Assigné
# The issue view menu's heading over its sources.
# Same as English.
integrations-trackers-source = Source
# The issue view menu's heading over its sorts.
integrations-trackers-sort-by = Trier par
# Refresh, the toolbar's.
integrations-trackers-refresh = Actualiser les tickets
# The toolbar's Refresh tooltip with when the issues were last refreshed. $stamp says it.
integrations-trackers-refresh-stamped = Actualiser les tickets · { $stamp }
# The stamp before the sources answered once.
integrations-trackers-never-updated = Pas encore actualisé
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-stale = Dernière récupération { $ago }
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-fresh = Actualisé { $ago }
# One banner: the sources folded, and why they couldn't be read.
# Same as English.
integrations-trackers-banner-sources = { $count } sources
# One banner: the sources folded, and why they couldn't be read. Case: forge-missing. $forge is github or gitlab; gh and glab are the forges' command-line tools and stay as written.
integrations-trackers-banner-forge-missing = { $forge ->
    [gitlab] Impossible de lire { $what } : glab n'est pas installé. Affichage des derniers tickets récupérés.
   *[other] Impossible de lire { $what } : gh n'est pas installé. Affichage des derniers tickets récupérés.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-not-authenticated. $forge is github or gitlab.
integrations-trackers-banner-forge-not-authenticated = { $forge ->
    [gitlab] Impossible de lire { $what } : glab n'est pas connecté. Affichage des derniers tickets récupérés.
   *[other] Impossible de lire { $what } : gh n'est pas connecté. Affichage des derniers tickets récupérés.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-rate-limited. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-banner-forge-rate-limited = { $forge ->
    [gitlab] Impossible de lire { $what } : GitLab limite les requêtes. Réessayez plus tard. Affichage des derniers tickets récupérés.
   *[other] Impossible de lire { $what } : GitHub limite les requêtes. Réessayez plus tard. Affichage des derniers tickets récupérés.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-failed. $forge is github or gitlab.
integrations-trackers-banner-forge-failed = { $forge ->
    [gitlab] Impossible de lire { $what } : glab a échoué. Son journal en donne la raison. Affichage des derniers tickets récupérés.
   *[other] Impossible de lire { $what } : gh a échoué. Son journal en donne la raison. Affichage des derniers tickets récupérés.
}
# One banner: the sources folded, and why they couldn't be read. Case: linear.
integrations-trackers-banner-linear = Impossible de lire { $what } : Linear n'a pas répondu. Affichage des derniers tickets récupérés.
# A priority's name, Linear's scale.
integrations-trackers-priority-urgent = Urgente
# A priority's name, Linear's scale.
integrations-trackers-priority-high = Haute
# A priority's name, Linear's scale.
integrations-trackers-priority-medium = Moyenne
# A priority's name, Linear's scale.
integrations-trackers-priority-low = Basse
# A priority's name, Linear's scale.
integrations-trackers-priority-no-priority = Sans priorité
# The empty Backlog when no tracker is connected.
integrations-trackers-no-trackers = Aucun signalement pour le moment. Connectez un compte Linear ou Kaneo dans les réglages, ou ajoutez un dépôt GitHub ou GitLab.
# Where a card's issue comes from: its tracker, then its Linear project, else its team's key, or its GitHub repository's name, short enough to stay whole on a narrow card.
# Same as English.
integrations-trackers-origin = { $tracker } · { $place }
# The card menu's.
integrations-trackers-open-in-linear = Ouvrir dans Linear
# The card menu's. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-open-in-forge = { $forge ->
    [gitlab] Ouvrir dans GitLab
   *[other] Ouvrir dans GitHub
}
# The card menu's.
integrations-trackers-create-workspace = Créer un espace de travail depuis le ticket…
# The card menu's.
integrations-trackers-dismiss = Retirer du backlog
# How to start work on a Board issue.
integrations-trackers-issue-card-tip = Double-cliquez ou glissez la carte dans « { board-column-in-progress } » pour créer un espace de travail.
# A card waiting for its Workspace.
integrations-trackers-creating = Création de l'espace de travail…
# The repository choice's title.
integrations-trackers-choose-repository = Pour quel dépôt ?
# The Issues dialog's title.
integrations-trackers-picker-title = Nouvel espace de travail depuis un ticket
# Its repository picker's label.
# Its button.
integrations-trackers-picker-create = Créer l'espace de travail
# Its cancel button.
integrations-trackers-picker-cancel = Annuler
# Its list with nothing in it.
integrations-trackers-picker-empty = Aucun ticket de ce dépôt n’attend d’être commencé.
# Its list when the search matches nothing.
integrations-trackers-picker-no-match = Aucun ticket correspondant de ce dépôt n’attend d’être commencé.
# Its list with no Project yet.
integrations-trackers-picker-no-project = Ouvrez d'abord un projet.
# Why no Workspace was made on another Machine. $machine is its name.
integrations-trackers-issue-not-signed-in = { $machine } n’est pas connecté au compte de ce ticket, aucun Workspace n’y a donc été créé. Connectez-vous là-bas et réessayez.
# How many issues the picker lists.
integrations-trackers-picker-count = { $count ->
        [one] { $count } ticket
       *[other] { $count } tickets
    }

# The chip of a linked issue from a tracker the app has no name for; keep it short.
integrations-trackers-linked-issue-label = Ticket
# Same as English.
integrations-trackers-source-kaneo = Kaneo
integrations-trackers-open-in-kaneo = Ouvrir dans Kaneo
integrations-trackers-kaneo-column = Colonne
integrations-trackers-kaneo-labels = Étiquettes

integrations-trackers-kaneo-due = Échéance
integrations-trackers-kaneo-no-due = Aucune échéance
