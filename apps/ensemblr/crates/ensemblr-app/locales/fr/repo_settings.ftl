## The Repository Settings panes: Git, Scripts, Actions, Security and the layers behind each value.

# Shown when no Project is picked in the Repository Settings list.
repo-settings-no-project = Choisissez un projet dans la liste de gauche pour voir ses réglages.
# Shown while the Project's settings load.
repo-settings-loading = Lecture des réglages du projet…
# Over a pane, when the values come from a Workspace's branch. $branch is the branch name. Keep the `backticks` and the file name.
repo-settings-reading-branch = Les valeurs viennent de `.ensemblr/settings.toml` sur `{ $branch }`, de vos propres réglages pour ce projet et de config.json.
# Over a pane, when the values come from the Project's checkout. Keep the `backticks` and the file name.
repo-settings-reading-checkout = Les valeurs viennent de `.ensemblr/settings.toml` dans la copie de travail du projet, de vos propres réglages pour ce projet et de config.json.
# Shown when the Project has no committed settings file. Keep the `backticks` and the file name.
repo-settings-no-file = Le projet ne versionne aucun `.ensemblr/settings.toml` : les valeurs viennent de vos propres réglages pour ce projet et de config.json.
# Shown when settings.toml doesn't parse. $line and $column say where. Keep the `backticks` and the file name.
repo-settings-unparseable = `.ensemblr/settings.toml` est illisible (ligne { $line }, colonne { $column }) : ses valeurs sont ignorées et rien n'y est écrit tant qu'il n'est pas corrigé.

# A layer's name, as a row says where its value comes from. Keep file names as they are.
# Same as English.
repo-settings-source-worktreeinclude = .worktreeinclude
# Same as English.
repo-settings-source-committed = settings.toml
repo-settings-source-personal = votre propre valeur
repo-settings-source-user-rule = une règle de config.json
# Same as English.
repo-settings-source-user-default = config.json
repo-settings-source-built-in = la valeur par défaut

# Where a layered row's effective value comes from, in "In effect: value · from".
repo-settings-in-effect-default = par défaut
repo-settings-in-effect-override = votre remplacement
# What a layered row leads with. $value is the value in effect, $from where it comes from.
repo-settings-in-effect = En vigueur : { $value } · { $from }

# The small label over the user's own field on a layered row.
repo-settings-your-override = Votre remplacement
# Over a Setup or Archive field: it edits the file the repository shares.
repo-settings-script-shared = Partagé dans settings.toml
# The disclosure that hides the list of layers of a key.
repo-settings-layers-hide = Masquer l'origine
# The disclosure that lists every layer of a key. $count is the number of layers.
repo-settings-layers-show = { $count ->
    [one] Défini à { $count } endroit
   *[other] Défini à { $count } endroits
}
# A layer's own name in the list of layers.
repo-settings-layer-yours = Le vôtre
# One layer in that list. $source is the layer's name, $value its value.
repo-settings-layer-line = { $source } : { $value }
# The layer whose value is in effect, in that list.
repo-settings-layer-line-winning = { $source } : { $value }, en vigueur

# A setting's value shown as a word.
repo-settings-value-on = Activé
repo-settings-value-off = Désactivé
# An empty list of values.
repo-settings-value-nothing = rien
# How many variables a setting holds. $count is the number.
# Same as English.
repo-settings-variables = { $count ->
    [one] { $count } variable
   *[other] { $count } variables
}

# Section titles of the Git pane.
# Same as English.
repo-settings-branches = Branches
repo-settings-archive-and-merge = Archivage et fusion
repo-settings-upstream = Push et tickets
repo-settings-new-workspaces = Nouveaux espaces de travail

# Git pane rows: each setting's label, then the line under it.
repo-settings-git-branch-from = Créer la branche depuis
repo-settings-git-branch-from-hint = Les nouveaux espaces de travail partent de cette branche.
repo-settings-git-branch-prefix = Préfixe de branche
repo-settings-git-branch-prefix-hint = Début du nom de chaque branche qu'un espace de travail crée.
repo-settings-git-remote = Dépôt distant
repo-settings-git-remote-hint = Le dépôt distant dont les espaces de travail récupèrent et vers lequel ils poussent.
repo-settings-git-delete-branch = Supprimer la branche à l'archivage
repo-settings-git-delete-branch-hint = Archiver un espace de travail supprime la branche locale qu'il a créée. La branche distante reste.
repo-settings-git-archive-after-merge = Archiver après la fusion
repo-settings-git-archive-after-merge-hint = Un espace de travail dont la pull request ou la demande de fusion est fusionnée est archivé.
# The Git pane's forge row: its label, then the line under it. Say that the host decides when it is left on automatic.
# Same as English.
repo-settings-git-forge = Forge
repo-settings-git-forge-hint = La forge sur laquelle se trouve ce dépôt, quand son hôte ne le dit pas. Un GitLab auto-hébergé exige ici GitLab ou une connexion glab.
# The forge row's choices: the name, then the line under it. Keep each short.
repo-settings-git-forge-auto = Automatique
repo-settings-git-forge-auto-line = Déduite de l'hôte
# Same as English.
repo-settings-git-forge-github = GitHub
repo-settings-git-forge-github-line = Pull request, via gh
# Same as English.
repo-settings-git-forge-gitlab = GitLab
repo-settings-git-forge-gitlab-line = Demandes de fusion, via glab
repo-settings-git-forge-none = Aucune
repo-settings-git-forge-none-line = Ni pull request ni demande de fusion
# The forge section's title in the Git pane.
# Same as English.
repo-settings-forge = Forge
repo-settings-git-update-base = Mettre à jour la base après la fusion
repo-settings-git-update-base-hint = La fusion met à jour la branche de base locale par avance rapide, sauf si elle a ses propres commits.
repo-settings-git-set-upstream = Définir l'amont au push
repo-settings-git-set-upstream-hint = Un simple git push depuis un nouvel espace de travail définit l'amont de sa branche.
repo-settings-git-upstream-issues = Tickets de l'amont
repo-settings-git-upstream-issues-hint = Dans un fork, les tickets viennent du dépôt dont il a été forké.
repo-settings-git-files-to-copy = Fichiers à copier
repo-settings-git-files-to-copy-hint = Fichiers ignorés qu'un nouvel espace de travail reçoit de la copie de travail. Séparez les motifs par des virgules.

# What a text field shows while it is empty and has nothing to fall back to.
repo-settings-not-set = Non défini
# Branch from's first choice. $branch is the branch the layers below set.
repo-settings-branch-from-default = Par défaut ({ $branch })
repo-settings-branch-from-default-hint = Prend la branche de settings.toml ou de config.json.
repo-settings-branch-from-project-default = Branche par défaut du projet
repo-settings-branch-from-project-default-hint = La branche que le dépôt distant désigne comme sa branche par défaut.
# The first choice of a switch a layer below may decide.
repo-settings-follow-on = Par défaut (activé)
repo-settings-follow-off = Par défaut (désactivé)
repo-settings-follow = Par défaut
repo-settings-follow-hint = Prend la valeur de settings.toml, de config.json ou la valeur par défaut.
# A switch's own choices.
repo-settings-switch-on = Activé
repo-settings-switch-off = Désactivé
repo-settings-switch-hint = Pour ce projet, quoi que dise config.json.
repo-settings-committed-switch-hint = Écrit dans le settings.toml de l'espace de travail.

# The Scripts pane: the row that names the Workspace written to, then its line.
repo-settings-writes-to = Écrit dans
repo-settings-writes-to-hint = L'espace de travail dont le settings.toml reçoit vos changements. Ils atteignent le projet quand sa branche est fusionnée.

# A Workspace picker with none chosen.
repo-settings-choose-workspace = Choisir un espace de travail
# The default run script picker with none set.
repo-settings-no-default-script = Aucun
# A Workspace in that picker. $branch is its branch name; a long one is cut to 30 characters, so keep this short.
repo-settings-on-branch = Sur la branche { $branch }
# Title shown when there is no live Workspace to write scripts onto.
repo-settings-no-workspace-title = Aucun espace de travail où écrire
# Why there is no Workspace to write to. Keep the `backticks` and the file name.
repo-settings-no-workspace = Les scripts sont enregistrés dans le `.ensemblr/settings.toml` d'un espace de travail et atteignent le projet quand cette branche est fusionnée. Ensemblr n'écrit jamais dans la copie de travail du projet lui-même.
# Button: make a Workspace and stay here to write to it.
repo-settings-new-workspace = Créer un espace de travail pour les scripts
# The same button while the Workspace is being made.
repo-settings-creating-workspace = Création…
# Section title for the lifecycle scripts.
repo-settings-lifecycle = Cycle de vie
# The setup script's row: label, then the line under it.
repo-settings-setup = Installation
repo-settings-setup-hint = S'exécute à l'ouverture d'un espace de travail, sauf si rien dont il dépend n'a changé.
# The archive script's row: label, then the line under it.
repo-settings-archive = Archivage
repo-settings-archive-hint = S'exécute avant l'archivage d'un espace de travail.
# A command field's empty text.
repo-settings-no-command = Aucune commande
# The run mode row: label, then the line under it.
repo-settings-run-mode = Exécuter les scripts dans
repo-settings-run-mode-hint = Indique si un script d'exécution peut tourner dans plusieurs espaces de travail à la fois.
# A run mode's name, then the line under it.
repo-settings-run-mode-concurrent = Plusieurs espaces de travail à la fois
repo-settings-run-mode-concurrent-hint = Lancer un script le laisse tourner ailleurs.
repo-settings-run-mode-nonconcurrent = Un espace de travail à la fois
repo-settings-run-mode-nonconcurrent-hint = Lancer un script arrête les scripts d'exécution dans les autres espaces de travail du projet.
# The "run after setup" row: label, then the line under it.
repo-settings-auto-run = Exécuter après l'installation
repo-settings-auto-run-hint = Lance le script d'exécution par défaut dès que l'installation est terminée.

# Section title of the Run scripts list.
repo-settings-run-scripts = Scripts d'exécution
# The line under that title. "Run tab" is the Dock's tab of that name.
repo-settings-run-scripts-line = Commandes que l'onglet Exécution du dock lance.
# Shown when the Project has no run script yet.
repo-settings-no-run-scripts = Aucun script d'exécution pour l'instant.
# A run script's line when it is the default and has places. $places is a comma-separated list of places.
repo-settings-run-script-default-available = Le script par défaut. Disponible dans { $places }.
# A run script's line when it is the default.
repo-settings-run-script-default = Le script par défaut.
# A run script's line. $places is a comma-separated list of places.
repo-settings-run-script-available = Disponible dans { $places }.
# The default script's row: label, then the line under it.
repo-settings-default-script = Script par défaut
repo-settings-default-script-hint = Celui que le dock lance en premier, et que « Exécuter après l'installation » lance.
# The icon picker's tooltip. $icon is the icon's name, such as "Shield check".
repo-settings-icon-tip = Icône : { $icon }
# Remove a run script (a button's accessible label). $name is the script's name.
repo-settings-remove = Retirer { $name }
# The question before removing a run script. $name is the script's name.
repo-settings-remove-question = Retirer { $name } ?
# The remove button.
repo-settings-remove-button = Retirer
# Shown when a new script has no name.
repo-settings-needs-name = Donnez un nom au script.
# Shown when a new script has no command.
repo-settings-needs-command = Donnez au script une commande à exécuter.
# Shown when a new script's name is already used.
repo-settings-name-taken = Un script d'exécution porte déjà ce nom.
# Shown when a request is made while the computer that holds the Project isn't connected.
repo-settings-not-connected = L'ordinateur qui héberge ce projet n'est pas connecté : rien n'a été lu ni enregistré.
# Shown when the settings file changed since it was read.
repo-settings-scripts-changed = Le fichier a changé depuis sa lecture : rien n'a été enregistré. Refaites la modification.
# The line under the question before removing a run script. Keep the file name.
repo-settings-remove-script-line = Il disparaît du settings.toml de ce projet. Ajoutez-le à nouveau pour le récupérer.
# The new script's name field label.
repo-settings-new-name = Nom
# The new script's command field label.
repo-settings-new-command = Commande
# The button that adds the new script.
repo-settings-add = Ajouter
# The new script's row: label, then the line under it. "dev" is an example script name.
repo-settings-add-script = Ajouter un script d'exécution
repo-settings-add-script-hint = Un nom, comme dev, et la commande qu'il exécute.

# Settings file pane: the section about edits made in the checkout.
repo-settings-stranded-section = Modifications dans la copie de travail
# The checkout's file has edits that are on no branch. Keep the `backticks` and the file name.
repo-settings-stranded = Le `.ensemblr/settings.toml` de la copie de travail contient des modifications qui ne sont sur aucune branche. Publiez-les dans un espace de travail : elles atteindront le projet quand sa branche sera fusionnée.
# Nothing is stranded in the checkout. Keep the `backticks` and the file name.
repo-settings-not-stranded = Le `.ensemblr/settings.toml` de la copie de travail correspond à son dernier commit : rien à publier.
# The Workspace picker's row here: label, then the line under it.
repo-settings-publish-to = Publier dans
repo-settings-publish-to-hint = L'espace de travail dont le settings.toml reçoit les modifications de la copie de travail.
# Button: preview the merge.
repo-settings-preview = Prévisualiser la fusion

# Button: publish the checkout's edits onto a Workspace. $workspace is its name.
repo-settings-publish = Publier dans { $workspace }
# What the preview's diff is. $workspace is the Workspace's name. Keep the file name.
repo-settings-preview-heading = Ces lignes changent dans le settings.toml de { $workspace } :
# The merge changes nothing. $workspace is the Workspace's name.
repo-settings-nothing-to-merge = Rien à fusionner : { $workspace } a déjà ces réglages.
# The merge conflicts. $count is the number of conflicts, $workspace the Workspace's name.
repo-settings-conflicted = { $count ->
    [one] La fusion a { $count } conflit : aucun des deux fichiers n'a changé. Modifiez à la main le fichier de { $workspace }.
   *[other] La fusion a { $count } conflits : aucun des deux fichiers n'a changé. Modifiez à la main le fichier de { $workspace }.
}
# Published, with where the old file is. $workspace is the Workspace's name, $path where its file from before is kept. Keep the `backticks`.
repo-settings-published = Publié dans { $workspace }. Son fichier précédent est dans `{ $path }`.
# The restore row: label, then the line under it.
repo-settings-restore = Restaurer la copie de la copie de travail
repo-settings-restore-hint = Remet le fichier de la copie de travail à son dernier commit, une fois les modifications à l'abri sur une branche.
# The restore button.
repo-settings-restore-button = Restaurer
# The question before restoring. Keep the `backticks` and the file name.
repo-settings-restore-question = Remettre le `.ensemblr/settings.toml` de la copie de travail à son dernier commit ? Une copie du fichier modifié est d'abord conservée.
# The restore dialog's confirm button.
repo-settings-restore-confirm = Restaurer
# The restore dialog's cancel button.
repo-settings-cancel = Annuler
# Restored, with where the edited copy is. $path is that copy's path. Keep the `backticks`.
repo-settings-restored = Restauré. La copie modifiée de la copie de travail est dans `{ $path }`.

# Actions pane: the line over the prompts. Keep the file name.
repo-settings-actions-line = Votre propre texte oriente chaque action pour vous seul. Votre équipe reçoit le texte partagé de settings.toml.
# Actions pane: the prompts' section title.
repo-settings-prompts = Prompts des actions
# A prompt's label, then the line under it.
repo-settings-prompt-code-review = Revue de code
repo-settings-prompt-code-review-hint = Oriente le bouton Relire.
repo-settings-prompt-create-pr = Créer une pull request ou une demande de fusion
repo-settings-prompt-create-pr-hint = Oriente Créer une pull request ou une demande de fusion.
repo-settings-prompt-fix-errors = Corriger les erreurs
repo-settings-prompt-fix-errors-hint = Oriente Corriger les erreurs.
repo-settings-prompt-resolve-conflicts = Résoudre les conflits
repo-settings-prompt-resolve-conflicts-hint = Oriente Résoudre les conflits.
repo-settings-prompt-branch-rename = Noms de branche
repo-settings-prompt-branch-rename-hint = Oriente les noms que les agents donnent aux branches.
repo-settings-prompt-general = Chaque nouvelle discussion
repo-settings-prompt-general-hint = Placé avant le premier message de chaque nouvelle discussion de ce projet.
# The committed text's label. Keep the file name.
repo-settings-shared = Partagé dans settings.toml
# The chip of a prompt whose committed text applies. Keep the file name.
repo-settings-from-settings-toml = Depuis settings.toml
# Where the shared text comes from instead, when it isn't committed. $source is a layer's name.
repo-settings-shared-from = Depuis { $source }
# Shown when a prompt has no shared text.
repo-settings-no-shared = Aucun texte partagé.

# The user's own text's label.
repo-settings-yours-label = Votre texte
# The user's own text's empty field.
repo-settings-yours-placeholder = Votre propre texte pour cette action
# Says that the user's own text wins over the shared text.
repo-settings-yours-wins = Votre texte remplace le texte partagé pour vous seul.

# Security pane: the section title.
repo-settings-permission-mode = Mode d'autorisation
# The line under it.
repo-settings-permission-line = Jusqu'où les agents de ce projet agissent sans demander, sur cet ordinateur. Le mode propre à un espace de travail l'emporte.
# The choice that follows the lower layers. Keep the file name.
repo-settings-follow-config = Suivre config.json
# The same choice naming the mode it gives now. $mode is a Permission mode's name.
repo-settings-follow-config-mode = Suivre config.json : { $mode }
repo-settings-follow-config-hint = Le mode que config.json donne à ce projet.
# A Permission mode's name, then the line under it.
repo-settings-mode-workspace-trusted = Espace de travail de confiance
repo-settings-mode-workspace-trusted-hint = Le travail dans l'espace de travail s'exécute librement ; en sortir demande d'abord.
repo-settings-mode-approval-required = Approbation requise
repo-settings-mode-approval-required-hint = Chaque écriture demande d'abord.
repo-settings-mode-read-only = Lecture seule
repo-settings-mode-read-only-hint = Les agents ne changent rien.

# Environment pane: the variables in effect.
repo-settings-variables-in-effect = En vigueur
# The line under them.
repo-settings-variables-in-effect-line = Ce que reçoivent les agents, les scripts d'exécution et les terminaux de ce projet, et d'où vient chaque variable.
# Shown when the Project has no variables.
repo-settings-no-variables = Aucune variable pour ce projet.
# A variable that is the user's own.
repo-settings-variable-yours = La vôtre
# A variable's source. $source is a layer's name.
repo-settings-variable-from = Depuis { $source }
# A variable's source when a higher layer hides the user's own. $from is the text of the source above.
repo-settings-variable-shadowed = { $from }, au-dessus de la vôtre
# The user's own variables, as a section title.
repo-settings-yours = Les vôtres
# The line under them. Keep NAME=value and the file names as they are.
repo-settings-yours-line = Un NAME=value par ligne, pour ce projet sur cet ordinateur. settings.toml l'emporte sur elles nom par nom ; elles l'emportent sur config.json.
# A line that isn't NAME=value. $line is its number. Keep NAME=value as it is.
repo-settings-bad-variable = La ligne { $line } n'est pas de la forme NAME=value avec un nom de lettres, de chiffres et de _ : rien n'a été enregistré.
