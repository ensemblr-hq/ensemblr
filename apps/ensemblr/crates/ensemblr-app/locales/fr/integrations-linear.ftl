## Linear's view, account and failure words.

# What `failure` says. Case: linear-client-id-missing.
integrations-linear-failure-linear-client-id-missing = Aucune app Linear n'est configurée dans cette version.
# What `failure` says. Case: linear-not-connected.
integrations-linear-failure-linear-not-connected = Connectez Linear pour voir ses tickets.
# What `failure` says. Case: linear-reconnect-required.
integrations-linear-failure-linear-reconnect-required = Reconnectez-vous à ce compte Linear.
# What `failure` says. Case: linear-ambiguous-account.
integrations-linear-failure-linear-ambiguous-account = Plusieurs organisations ont un ticket portant ce numéro. Choisissez une organisation.
# What `failure` says.
integrations-linear-failure-linear-not-found = Linear n'a aucun ticket { $issue }.
# What `failure` says. Case: linear-rate-limited.
integrations-linear-failure-linear-rate-limited = Linear limite les requêtes. Réessayez dans un instant.
# What `failure` says. Case: linear-permission-denied.
integrations-linear-failure-linear-permission-denied = Linear n'a pas autorisé cette modification.
# What `failure` says. Case: linear-unreachable.
integrations-linear-failure-linear-unreachable = Impossible de joindre Linear.
# What `failure` says. Case: linear-sign-in-timed-out.
integrations-linear-failure-linear-sign-in-timed-out = La connexion à Linear a expiré.
# What `failure` says. Case: linear-sign-in-denied.
integrations-linear-failure-linear-sign-in-denied = La connexion à Linear a été refusée.
# What `failure` says. Case: linear-sign-in-canceled.
integrations-linear-failure-linear-sign-in-canceled = La connexion à Linear a été annulée.
# What `failure` says. Case: linear-sign-in-ports-busy.
integrations-linear-failure-linear-sign-in-ports-busy = Aucun port de rappel local n'est libre pour la connexion à Linear.
# What `failure` says. Case: linear-asset-host-refused.
integrations-linear-failure-linear-asset-host-refused = Cette image ne vient pas de l'hôte d'envoi de Linear.
# Why an organization's issues didn't load, as the clause after its name. Case: reconnect-required.
integrations-linear-why-reconnect-required = reconnectez-vous dans les réglages
# Why an organization's issues didn't load, as the clause after its name. Case: rate-limited.
integrations-linear-why-rate-limited = Linear limite les requêtes
# Why an organization's issues didn't load, as the clause after its name. Case: permission-denied.
integrations-linear-why-permission-denied = Linear a refusé l'accès
# Why an organization's issues didn't load, as the clause after its name. Case: unreachable.
integrations-linear-why-unreachable = Linear est injoignable
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
# Same as English.
integrations-linear-narrowed-account = { $organization } ({ $why })
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed = Impossible de charger les nouveaux tickets de { $who }. Les tickets chargés précédemment sont affichés.
# Loads the list again after some organizations failed.
integrations-linear-retry = Réessayer
# What `notice` says. Case: linear-narrowed.
integrations-linear-notice-linear-narrowed = Impossible de charger les nouveaux tickets de chaque organisation. Les tickets chargés précédemment sont affichés.
# What `notice` says. Case: linear-revoke-failed.
integrations-linear-notice-linear-revoke-failed = Le compte a été retiré ici, mais Linear n'a pas confirmé la révocation.
# What `notice` says. Case: linear-close-out-skipped.
integrations-linear-notice-linear-close-out-skipped = Le ticket lié n'a pas été déplacé car son organisation n'est pas connectée ici.
# Issues.
integrations-linear-issues = Tickets
# Reset filters.
integrations-linear-reset-filters = Réinitialiser les filtres
# Refresh's tooltip: what it reloads.
integrations-linear-refresh = Recharger les tickets
# The search box's placeholder: what it searches.
integrations-linear-search = Rechercher un titre ou un numéro
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = Recherche de tickets…
# The empty search's way out.
integrations-linear-clear-search = Effacer la recherche
# The list's words when `query` matches no issue.
integrations-linear-no-match = Aucun ticket ne correspond à « { $query } ».
# Connect.
integrations-linear-connect = Connecter Linear
# Disconnect.
integrations-linear-disconnect = Déconnecter
# The question before a Linear organization is disconnected.
integrations-linear-disconnect-title = Déconnecter cette organisation Linear ?
# What disconnecting removes.
integrations-linear-disconnect-body = Son jeton et ses tickets en cache sont supprimés de cet ordinateur.
# Reconnect.
integrations-linear-reconnect = Reconnecter
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = Modifier le ticket
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = Ouvrir dans Linear
# Loading.
integrations-linear-loading = Chargement des tickets…
# Empty.
integrations-linear-empty = Aucun ticket ne correspond à ces filtres.
# Above the open issue when it replaces the list in a narrow window.
integrations-linear-back = Retour aux tickets
# Pick.
integrations-linear-pick = Choisissez un ticket pour lire ses détails.
# Comments.
integrations-linear-comments = Commentaires
# Description.
# Same as English.
integrations-linear-description = Description
# Priority.
integrations-linear-priority = Priorité
# Accounts.
# Same as English.
integrations-linear-accounts = Linear
# Accounts line.
integrations-linear-accounts-line = Organisations connectées. Choisissez dans { settings-rows-repository } › { settings-pane-issues } les tickets qui concernent chaque dépôt.
# The connect row's name while no account is listed.
integrations-linear-not-connected = Aucun compte Linear n'est connecté
# All organizations.
integrations-linear-all-organizations = Toutes les organisations
# Organization.
# All teams.
integrations-linear-all-teams = Toutes les équipes
# Team.
integrations-linear-team = Équipe
# Any assignee.
integrations-linear-any-assignee = Tout assigné
# Assigned to me.
integrations-linear-assigned-to-me = Assignés à moi
# Unassigned.
integrations-linear-unassigned = Non assigné
# State.
integrations-linear-state = État
# The state filter with none chosen.
integrations-linear-all-states = Tous les états
# A workflow type's name, where Linear's own state name isn't known. Case: triage.
# Same as English.
integrations-linear-state-triage = Triage
# A workflow type's name, where Linear's own state name isn't known. Case: backlog.
# Same as English.
integrations-linear-state-backlog = Backlog
# A workflow type's name, where Linear's own state name isn't known. Case: unstarted.
integrations-linear-state-unstarted = Non démarré
# A workflow type's name, where Linear's own state name isn't known. Case: started.
integrations-linear-state-started = Démarré
# A workflow type's name, where Linear's own state name isn't known. Case: completed.
integrations-linear-state-completed = Terminé
# A workflow type's name, where Linear's own state name isn't known. Case: canceled.
integrations-linear-state-canceled = Annulé
# A workflow type's name, where Linear's own state name isn't known. Case: open.
integrations-linear-state-open = Ouvert
# Assignee.
integrations-linear-assignee = Assigné
# No states.
integrations-linear-no-states = Aucun état connu
# Title.
integrations-linear-title = Titre
# Writes the title and the description, then leaves editing.
integrations-linear-save = Enregistrer
# Leaves editing, dropping what wasn't saved.
integrations-linear-cancel = Annuler
# The issue window's label. Case: window.
integrations-linear-scope-window = Récents
# The issue window's label. Case: started.
integrations-linear-scope-started = Démarrés
# The issue window's label. Case: unstarted.
integrations-linear-scope-unstarted = Non démarrés
# Linear's name for priority `level`, 0 to 4.
# Same as English.
integrations-linear-priority-urgent = Urgent
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-high = Haute
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-medium = Moyenne
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-low = Basse
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-no-priority = Aucune priorité
# An issue with no description.
integrations-linear-no-description = Aucune description.
# No comments.
integrations-linear-no-comments = Aucun commentaire pour l'instant.
# An issue in no Linear project.
integrations-linear-no-project = Aucun projet Linear
# Why Connect Linear is off with no OAuth app.
integrations-linear-no-client-id = Cette version n'a pas d'app Linear pour se connecter. Ajoutez l'ID client de votre app OAuth Linear comme app.linear.clientId dans config.json.
# The Connect button while the sign-in starts.
integrations-linear-starting = Démarrage…
# Why Connect Linear is off with no secret store.
integrations-linear-store-first = Choisissez d'abord un stockage des secrets ci-dessus.
# An organization whose token lapsed.
integrations-linear-reconnect-required = Reconnexion requise
# An account that signs in fine.
integrations-linear-connected = Connecté
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = Annuler la connexion
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = Connecté en tant que { $viewer } · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = Connecté en tant que { $viewer } · { $state }. { $why }
# The Settings row's title: Linear's Work on issue → Custom script opening an issue here.
integrations-linear-script-title = Travailler sur un ticket depuis Linear
# The row's words while Linear's coding tools file is read.
integrations-linear-script-checking = Lecture du fichier des outils de code de Linear…
# The row's words when Linear's file has no Work on issue command.
integrations-linear-script-missing = Configurez Work on issue → Custom script de Linear pour ouvrir un ticket ici, dans un nouvel espace de travail avec le ticket en brouillon.
# The row's words when Linear's file runs this install.
integrations-linear-script-ensemblr = Script installé.
# The row's words when Linear's file runs an Ensemblr at another path.
integrations-linear-script-other-ensemblr = Le Custom script de Linear lance un Ensemblr situé à { $path }. Mettez-le à jour pour lancer celui-ci.
# The row's words when Linear's file runs another program's command.
integrations-linear-script-other = Le Custom script de Linear lance { $path }. Remplacez-le pour ouvrir les tickets ici.
# The row's words when Linear's file can't be read as JSON.
integrations-linear-script-unreadable = Le fichier des outils de code de Linear à { $path } n'est pas du JSON lisible, donc Ensemblr n'y touche pas. Corrigez-le ou supprimez-le, puis rouvrez les Réglages.
# The note that Custom script is also a switch in Linear's settings.
integrations-linear-script-turn-on = Activez Custom script dans les réglages de Linear.
# The link to Linear's coding tools settings.
integrations-linear-script-open-linear = Ouvrir les réglages de Linear
# The row's button when Linear's file has no entry.
integrations-linear-script-set-up = Configurer
# The row's button when the entry runs an Ensemblr at another path.
integrations-linear-script-update = Mettre à jour
# The row's button when the entry runs another command, and the confirmation's button.
integrations-linear-script-replace = Remplacer
# The row's button while the file is written.
integrations-linear-script-working = Écriture…
# The question before another command is replaced.
integrations-linear-script-replace-title = Remplacer le Custom script de Linear ?
# What replacing copies first and what it keeps.
integrations-linear-script-replace-body = Le Custom script de Linear lance { $path }. Ensemblr copie d'abord le fichier de Linear dans coding-tools.json.bak, puis ne change que la commande Work on issue ; le reste du fichier reste tel quel.
# A toast: no connected organization has the issue Linear passed.
integrations-linear-script-refused-not-found = Aucune organisation Linear connectée n'a { $identifier }.
# A toast: the issue is in more than one connected organization.
integrations-linear-script-refused-ambiguous = Plusieurs organisations Linear connectées ont { $identifier }. Dans la vue Tickets, choisissez l’organisation du ticket, puis « { integrations-linear-new-workspace } ».
# A toast: no Project fits the issue.
integrations-linear-script-refused-no-project = Aucun projet ne correspond à { $identifier }. Dans Linear, choisissez un dossier d’un projet qui accepte le ticket ou ajoutez son équipe ou son projet dans Réglages › { settings-rows-repository } › { settings-pane-issues }.
# A toast: several Projects fit the issue, named.
integrations-linear-script-refused-several-projects = { $identifier } correspond à plusieurs projets : { $projects }. Choisissez dans Linear un dossier de l'un d'eux.
# A toast: several Projects fit the issue.
integrations-linear-script-refused-several-projects-unnamed = { $identifier } correspond à plusieurs projets. Choisissez dans Linear un dossier de l'un d'eux.
# A toast: Linear's coding tools file can't be read and was left alone.
integrations-linear-script-refused-unreadable = Ensemblr ne peut pas lire le fichier des outils de code de Linear à { $path } et l'a laissé tel quel.
# A toast: another program's command is in Linear's file and was left alone.
integrations-linear-script-refused-other-command = Le Custom script de Linear lance { $path }, donc Ensemblr l'a laissé tel quel. Remplacez-le depuis Réglages › Intégrations › Linear.

integrations-linear-open-integrations = Ouvrir les intégrations
integrations-linear-new-workspace = Nouvel espace de travail
# The Issues view's button when a live Workspace already holds the issue.
integrations-linear-open-workspace = Ouvrir l'espace de travail
integrations-linear-apply-immediately = Les modifications s’appliquent immédiatement
integrations-linear-open-in-view = Ouvrir dans la vue Tickets
integrations-linear-open-in-browser = Ouvrir dans le navigateur
integrations-linear-another-organization = Autre organisation
integrations-linear-waiting-for-organization = Sélectionnez { $organization } dans le navigateur pour la reconnecter.
integrations-issues-view-refused-project = Sélectionnez un espace de travail dans un projet qui accepte { $identifier }, puis réessayez ici. Vous choisissez les tickets qu’un projet accepte dans Réglages › { settings-rows-repository } › { settings-pane-issues }.
integrations-issues-view-refused-several-projects = { $identifier } correspond à plusieurs projets : { $projects }. Sélectionnez un espace de travail dans l’un d’eux, puis réessayez ici.

integrations-linear-waiting = En attente de la flotte

integrations-linear-waiting-line = Linear a refusé cette connexion, et une machine de votre flotte qui en a peut-être une plus récente n’a pas répondu.

integrations-linear-connect-again = Reconnecter

integrations-linear-why-waiting = elle attend la flotte

integrations-linear-disconnect-body-fleet = Son jeton et ses tickets en cache sont supprimés de toutes les machines de votre flotte.
integrations-linear-state-closed = Fermé
integrations-issues-all-repositories = Tous les dépôts
integrations-issues-all-containers = Toutes les équipes et tous les dépôts
integrations-issues-capped-one = { $repository } affiche ses 100 tickets ouverts mis à jour le plus récemment. La recherche trouve les autres.
integrations-issues-capped-many = { $count ->
    [one] { $count } dépôt affiche seulement ses 100 tickets ouverts mis à jour le plus récemment. La recherche trouve les autres.
   *[other] { $count } dépôts affichent seulement leurs 100 tickets ouverts mis à jour le plus récemment. La recherche trouve les autres.
}
integrations-issues-read-only = Vous ne pouvez pas modifier ce ticket.
integrations-issues-picture = Image
integrations-issues-repositories = { $count ->
    [one] { $count } dépôt
   *[other] { $count } dépôts
}
integrations-issues-saving = Enregistrement…
integrations-issues-stale = La connexion a été interrompue : ce ticket ne peut pas être modifié avant d’avoir été relu. Votre saisie est conservée.
integrations-issues-replaced = Un autre ticket se trouve désormais à son adresse : celui-ci ne peut être ni ouvert ni modifié ici.
integrations-issues-switched = Vous avez changé de compte depuis que vous avez ouvert ce ticket. Revenez au précédent pour le modifier, ou rouvrez-le.
integrations-issues-switched-editing = Vous avez changé de compte depuis que vous avez ouvert ce ticket. Revenez au précédent pour enregistrer votre brouillon, ou cliquez sur Annuler pour recommencer.
integrations-issues-search-capped-one = { $repository } a plus de résultats que ceux affichés. Ajoutez des mots pour affiner la recherche.
integrations-issues-search-capped-many = { $count ->
    [one] { $count } dépôt a plus de résultats que ceux affichés. Ajoutez des mots pour affiner la recherche.
   *[other] { $count } dépôts ont plus de résultats que ceux affichés. Ajoutez des mots pour affiner la recherche.
}
integrations-issues-conflict-title = Quelqu’un d’autre a modifié le titre. Votre brouillon est conservé ; enregistrer à nouveau remplacera sa version.
integrations-issues-conflict-description = Quelqu’un d’autre a modifié la description. Votre brouillon est conservé ; enregistrer à nouveau remplacera sa version.
integrations-issues-conflict-both = Quelqu’un d’autre a modifié le titre et la description. Votre brouillon est conservé ; enregistrer à nouveau remplacera sa version.
integrations-issues-current-title = { $forge ->
    [gitlab] Titre actuel sur GitLab
   *[other] Titre actuel sur GitHub
}
integrations-issues-current-description = { $forge ->
    [gitlab] Description actuelle sur GitLab
   *[other] Description actuelle sur GitHub
}
integrations-issues-dropped = { $field ->
    [title] Le nouveau titre n’a pas été accepté.
    [description] La nouvelle description n’a pas été acceptée.
    [state] Le changement d’état n’a pas été accepté.
   *[assignee] Le changement de responsables n’a pas été accepté.
}
integrations-issues-failure-unknown-repository = Ce ticket n’appartient au dépôt d’aucun projet ici.
integrations-issues-failure-not-found = Ce ticket n’existe plus.
integrations-issues-failure-not-an-issue = Ce n’est pas un ticket.
integrations-issues-failure-denied = Vous n’êtes pas autorisé à modifier ce ticket.
integrations-issues-failure-sign-in-changed = Vous avez changé de compte depuis que vous avez ouvert ce ticket.
integrations-issues-failure-unread-missing = { $forge ->
    [gitlab] glab n’est pas installé.
   *[other] gh n’est pas installé.
}
integrations-issues-failure-unread-signed-out = { $forge ->
    [gitlab] glab n’est pas connecté.
   *[other] gh n’est pas connecté.
}
integrations-issues-failure-unread-limited = { $forge ->
    [gitlab] GitLab limite les requêtes. Réessayez plus tard.
   *[other] GitHub limite les requêtes. Réessayez plus tard.
}
integrations-issues-failure-unread-failed = { $forge ->
    [gitlab] glab a échoué. Son journal indique pourquoi.
   *[other] gh a échoué. Son journal indique pourquoi.
}
