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
# Menu and palette label: opens a repository from GitHub, GitLab or any git address as a Project.
settings-command-open-hosted-project = Ouvrir un dépôt…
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
# The app menu's item that opens the Integrations pane.
settings-pane-integrations-menu = Intégrations…
# The pane of Machines (Environments).
settings-pane-environments = Environnements
# Same as English.
settings-pane-diagnostics = Diagnostics
settings-pane-shortcuts = Raccourcis
settings-pane-experimental = Expérimental
# Same as English.
settings-pane-secrets = Secrets

# The Repository pane that says which Linear and Kaneo issues belong to the repository.
settings-pane-issues = Tickets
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
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-failure-publish-failed = { $forge ->
    [github] GitHub n'a pas créé le dépôt : rien n'a été créé.
    [gitlab] GitLab n'a pas créé le dépôt : rien n'a été créé.
   *[other] L'hébergeur n'a pas créé le dépôt : rien n'a été créé.
}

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
settings-root-forbidden = Ce dossier appartient à une autre app, comme Concierge. Choisissez-en un autre.

# A notice: why a new Project wasn't published to GitHub.
settings-notice-publish-gh-missing = Le projet reste sur cet ordinateur pour l'instant : gh n'est pas installé.
settings-notice-publish-gh-signed-out = Le projet reste sur cet ordinateur pour l'instant : gh n'est pas connecté.
# A notice: why a new Project wasn't published to GitLab.
settings-notice-publish-glab-missing = Le projet reste pour l'instant sur cet ordinateur : glab n'est pas installé.
settings-notice-publish-glab-signed-out = Le projet reste pour l'instant sur cet ordinateur : glab n'est pas connecté.
settings-notice-publish-owner-refused = Le projet reste sur cet ordinateur pour l'instant : ce propriétaire n'accepte pas de nouveaux dépôts.
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-notice-publish-failed = { $forge ->
    [github] Le projet reste sur cet ordinateur pour l'instant : GitHub a refusé de le créer.
    [gitlab] Le projet reste sur cet ordinateur pour l'instant : la publication sur GitLab n'a pas pu aboutir. Le dépôt existe peut-être déjà là-bas ; vérifiez-le avant de réessayer.
   *[other] Le projet reste sur cet ordinateur pour l'instant : l'hébergeur a refusé de le créer.
}
# A notice after the root moved. $count is the number of repositories in the new root's repos folder that aren't Projects yet.
settings-notice-unregistered-clones = { $count ->
    [one] Un dépôt du dossier repos de la nouvelle racine n'est pas encore un projet. Utilisez Ouvrir un projet… pour l'ajouter.
   *[other] { $count } dépôts du dossier repos de la nouvelle racine ne sont pas encore des projets. Utilisez Ouvrir un projet… pour les ajouter.
}
# Open repository's title.
settings-open-title = Ouvrir un dépôt
# The label above its address field.
settings-open-address = Adresse du dépôt
# Its address field's placeholder. Say that owner/name, a group path, a host path or any git URL all work.
settings-open-filter = Rechercher des dépôts ou coller une adresse
# The label above its list, which holds the repositories of every forge the user is signed in to.
settings-open-recent = Vos dépôts
# What the list says while the forges answer.
settings-open-loading = Chargement de vos dépôts…
# What the list says when nothing matches the address.
settings-open-no-results = Aucun dépôt ne correspond. Collez une adresse pour le cloner.
# The pill of a project only the host's signed-in users see. Keep it short.
settings-gitlab-internal = Interne
# What the list says when the user isn't signed in to any forge. Calm, never an error: gh and glab are the tools.
settings-open-signed-out = Connectez-vous avec gh ou glab pour lister vos dépôts. Vous pouvez quand même coller une adresse pour le cloner.
# Quick start: the label above the owner select, which lists the owners of every forge the user is signed in to.
settings-quick-start-owner = Propriétaire
# Same as English.
settings-forge-mark = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] Git
} · { $host }
# The owner select while a forge is asked for its owners. $forge is `github` or `gitlab`.
settings-quick-start-loading = { $forge ->
    [gitlab] Interrogation de GitLab sur vos groupes…
   *[github] Interrogation de GitHub sur vos comptes…
}
# The owner select's only choice when no forge is signed in.
settings-quick-start-this-computer = Cet ordinateur uniquement
# Quick start's note under it. Neither forge is signed in; `gh` and `glab` are the commands.
settings-quick-start-local-only = Connectez-vous avec gh ou glab et le démarrage rapide pourra aussi publier le projet.
# A GitLab namespace the user owns, among the owners. $path is the namespace.
settings-quick-start-gitlab-you = { $path } (vous)
settings-command-open-repo-automations = Automatisations du dépôt…

# A Settings page: what agents remember.
settings-pane-memory = Mémoire
