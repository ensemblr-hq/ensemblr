## Phase 15's command labels, Settings pane names, theme names, and what a
## settings refusal or notice says.

# Menu and palette label: opens the Settings window.
settings-command-open-settings = Réglages…
# Menu and palette label: closes the Settings window.
settings-command-close-settings = Fermer les réglages
# Menu and palette label: opens Repository Settings.
settings-command-open-repo-settings = Réglages du dépôt…
# Menu and palette label: opens the command palette.
settings-command-show-palette = Palette de commandes…
# Menu and palette label: runs the setup wizard.
settings-command-run-setup-wizard = Assistant de configuration…
# Menu and palette label: checks the setup again.
settings-command-recheck-setup = Vérifier à nouveau la configuration
# Menu and palette label: copies the diagnostics bundle to the clipboard.
settings-command-copy-diagnostics = Copier le lot de diagnostics
# Menu and palette label: opens the file config.json; keep config.json as it is.
settings-command-open-config-file = Ouvrir config.json
# Menu and palette label: opens the Workspace in the user's primary editor.
settings-command-open-in-primary = Ouvrir dans l'éditeur
# Menu and palette label: opens the Open in menu.
settings-command-open-in-menu = Ouvrir dans…
# Palette label for opening in a specific app.
settings-command-open-in-target = Ouvrir dans
# Menu and palette label: copies the Workspace's path.
settings-command-copy-path = Copier le chemin
# Menu and palette label: opens a GitHub Project.
settings-command-open-github-project = Ouvrir un projet GitHub…
# Menu and palette label: opens a GitLab Project.
settings-command-open-gitlab-project = Ouvrir un projet GitLab…
# Menu and palette label: starts a Quick Start Project.
settings-command-quick-start = Démarrage rapide…

# View's submenu of Settings panes.
settings-submenu-settings = Réglages
# View's submenu of themes.
settings-submenu-appearance = Apparence

# A Settings pane's name, in the nav and after "Settings:" in the palette.
settings-pane-about = À propos
settings-pane-general = Général
settings-pane-models = Modèles
settings-pane-harnesses = Harnais
# The panes of environment variables. Not "Environments", so they don't read as the Environments pane of Machines.
# Same as English.
settings-pane-variables = Variables
# Same as English.
settings-pane-git = Git
settings-pane-appearance = Apparence
settings-pane-integrations = Intégrations
# The pane of Machines (Environments).
settings-pane-environments = Environnements
# Same as English.
settings-pane-diagnostics = Diagnostics
settings-pane-shortcuts = Raccourcis
settings-pane-experimental = Expérimental
# Same as English.
settings-pane-secrets = Secrets
# Same as English.
settings-pane-scripts = Scripts
settings-pane-settings-file = Fichier de réglages
# Same as English.
settings-pane-actions = Actions
settings-pane-security = Sécurité

# A theme's name. "Match System" follows the operating system's light or dark setting.
settings-theme-system = Suivre le système
settings-theme-light = Clair
settings-theme-dark = Sombre

# A refusal, shown in a toast or under the row it is about.
settings-failure-locked = Ce réglage est géré pour vous : il ne peut pas être modifié ici.
settings-failure-invalid = Cette valeur ne convient pas à ce réglage : il a gardé l'ancienne.
settings-failure-not-writable = Les agents ne peuvent pas modifier ce réglage. Vous le pouvez, dans les réglages.
settings-failure-config-changed = config.json n'a cessé de changer pendant l'enregistrement d'Ensemblr : rien n'a été enregistré. Réessayez.
# $variable is the name of an environment variable.
settings-failure-root-from-environment = { $variable } définit le dossier racine : il ne peut pas être modifié ici.
settings-failure-unknown-open-target = Cette app n'est plus là. Actualisez la liste et choisissez-en une autre.
settings-failure-launch-failed = L'app n'a pas démarré.
# $status is the exit status number.
settings-failure-launch-exited = L'app n'a pas démarré : elle s'est arrêtée avec le statut { $status }.
settings-failure-preview-stale = Les réglages ont changé après l'aperçu. Prévisualisez à nouveau la fusion.
# $count is the number of conflicts.
settings-failure-merge-conflicted = { $count ->
    [one] La fusion a { $count } conflit : aucun des deux fichiers n'a changé. Résolvez-le à la main.
   *[other] La fusion a { $count } conflits : aucun des deux fichiers n'a changé. Résolvez-les à la main.
}
settings-failure-root-settings-staged = Le settings.toml du projet contient des changements indexés ou en conflit : il n'a pas été restauré.
settings-failure-publish-failed = GitHub n'a pas créé le dépôt : rien n'a été créé.

# Why a file wasn't written. $path is the file's path.
settings-write-permission-denied = Ensemblr n'a pas le droit d'écrire { $path }.
settings-write-no-space = Le disque est plein : { $path } n'a pas été écrit.
settings-write-read-only = { $path } est sur un disque en lecture seule.
settings-write-other = Ensemblr n'a pas pu écrire { $path }. Son journal en donne la raison.

# Why a folder can't be the root.
settings-root-relative = Choisissez le dossier par son chemin complet.
settings-root-not-a-directory = C'est un fichier, pas un dossier.
settings-root-not-writable = Ensemblr ne peut pas écrire dans ce dossier.
# $entries is the number of other items in the folder.
settings-root-unmanaged-content = { $entries ->
    [one] Ce dossier contient déjà { $entries } autre élément. Choisissez un dossier vide, ou un dossier qu'Ensemblr a déjà utilisé.
   *[other] Ce dossier contient déjà { $entries } autres éléments. Choisissez un dossier vide, ou un dossier qu'Ensemblr a déjà utilisé.
}
settings-root-forbidden = Ce dossier appartient à Ensemblr 0.2 ou à Concierge. Choisissez-en un autre.

# A notice: why a new Project wasn't published to GitHub.
settings-notice-publish-gh-missing = Le projet reste sur cet ordinateur pour l'instant : gh n'est pas installé.
settings-notice-publish-gh-signed-out = Le projet reste sur cet ordinateur pour l'instant : gh n'est pas connecté.
# A notice: why a new Project wasn't published to GitLab.
settings-notice-publish-glab-missing = Le projet reste pour l'instant sur cet ordinateur : glab n'est pas installé.
settings-notice-publish-glab-signed-out = Le projet reste pour l'instant sur cet ordinateur : glab n'est pas connecté.
settings-notice-publish-owner-refused = Le projet reste sur cet ordinateur pour l'instant : ce propriétaire n'accepte pas de nouveaux dépôts.
settings-notice-publish-failed = Le projet reste sur cet ordinateur pour l'instant : GitHub a refusé de le créer.
# A notice after the root moved. $count is the number of repositories in the new root's repos folder that aren't Projects yet.
settings-notice-unregistered-clones = { $count ->
    [one] Un dépôt du dossier repos de la nouvelle racine n'est pas encore un projet. Utilisez Ouvrir un projet… pour l'ajouter.
   *[other] { $count } dépôts du dossier repos de la nouvelle racine ne sont pas encore des projets. Utilisez Ouvrir un projet… pour les ajouter.
}
# Open GitLab project's title.
settings-gitlab-title = Cloner un projet GitLab
# The label above its address field.
settings-gitlab-address = Adresse du projet
# Its address field's placeholder. Say that a host, a group path or a URL all work.
settings-gitlab-filter = Rechercher des projets ou coller groupe/projet ou une URL
# The label above its host select. Shown when the user is signed in to more than one GitLab host.
settings-gitlab-host = Hôte GitLab
# The label above its list.
settings-gitlab-recent = Projets récents
# What the list says when nothing matches the address.
settings-gitlab-no-projects = Aucun projet ne correspond. Collez hôte/groupe/projet ou une URL pour le cloner.
# The pill of a project only the host's signed-in users see. Keep it short.
settings-gitlab-internal = Interne
# What the list says when the user isn't signed in to any GitLab host.
settings-gitlab-signed-out = Connectez-vous avec glab pour lister vos projets GitLab. Vous pouvez quand même coller une adresse pour le cloner.
# Quick start: the label above the forge choice.
settings-quick-start-forge = Publier sur
# Quick start: a forge and the host it is on, in the forge menu. $forge is `github`, `gitlab` or `other`; $host is the host.
# Same as English.
settings-forge-choice = { $forge ->
    [github] GitHub
    [gitlab] GitLab · { $host }
   *[other] { $host }
}
# Quick start's owner label when the forge is GitLab.
settings-quick-start-gitlab-owner = Groupe GitLab
# The owner select while `glab` is asked for the groups.
settings-quick-start-gitlab-loading = Interrogation de GitLab sur vos groupes…
# Quick start's note when GitLab has no namespace to publish under.
settings-quick-start-gitlab-local-only = Reste sur cet ordinateur : GitLab n'est pas connecté.
# A GitLab namespace the user owns, among the owners. $path is the namespace.
settings-quick-start-gitlab-you = { $path } (vous)
