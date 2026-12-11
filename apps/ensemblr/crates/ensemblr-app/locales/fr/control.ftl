## Agent control: failure notices and the confirmation card an agent's request opens.

# What the daemon says when agents can't reach Ensemblr's control layer.
control-failure-unavailable = Les agents ne peuvent pas joindre Ensemblr pour le moment.
# A confirmation answered or withdrawn before the user's answer arrived.
control-failure-unknown-confirmation = Cette demande a déjà reçu une réponse ou a été retirée.

# Who asks, as a sentence's subject: an agent whose tab the app doesn't know yet.
control-asker-unknown-tab = Un agent
# Who asks, as a sentence's subject: an agent running in a Workspace terminal.
control-asker-terminal = Un agent dans un terminal

# The card's title. $who is the asker, $action what it wants to do ("merge the pull request").
control-title-write = { $who } veut { $action }
# The card's title for a peer request. $who is the asker.
control-title-peer = { $who } veut démarrer une conversation entre pairs
# The card's title for a frontier model. $who is the asker, $model the model's name.
control-title-frontier = { $who } veut utiliser { $model }
# The card's title for a settings change. $who is the asker.
control-title-settings = { $who } veut modifier les réglages d'Ensemblr

# Why Ensemblr asks, under the title.
control-why-write = Cet espace de travail demande avant qu'un agent y change quoi que ce soit.
# Why Ensemblr asks about a peer, under the title.
control-why-peer = Un pair est un second agent qui travaille dans ce même checkout, donc Ensemblr demande toujours.
# Why Ensemblr asks about a frontier model, under the title.
control-why-frontier =
    C'est un modèle de pointe, plus coûteux. Si vous approuvez, les agents de cet espace de travail pourront l'utiliser jusqu'au redémarrage d'Ensemblr.
# Why Ensemblr asks about a settings change, under the title.
control-why-settings = Ensemblr demande toujours avant qu'un agent modifie ses réglages.

# The line that says which tab asked, when it isn't the one in front. $tab is the tab's title.
control-from-tab = Depuis l'onglet « { $tab } »

# What a merge reaches when its base isn't known. $branch is the branch's name.
control-target-into-base = { $branch } dans sa base
# What a merge reaches: the branch and the base it merges into.
# Same as English.
control-target-merge = { $branch } → { $base }

# The primary answer on a merge's card; keep it short.
control-approve-merge = Fusionner
# The primary answer when one setting changes; keep it short.
control-approve-change-setting = Modifier le réglage
# The primary answer when several settings change; keep it short. $count is more than one.
control-approve-change-settings = Modifier { $count } réglages

# The permission card's primary answer; keep it short.
control-allow = Autoriser
# The permission card's secondary answer; keep it short.
control-deny = Refuser

# The answer didn't reach the daemon.
control-not-sent = Impossible d'envoyer votre réponse. Réessayez.

# A setting's new value: its default.
control-value-default = Par défaut
# A switch's new value.
control-value-on = Activé
# A switch's new value.
control-value-off = Désactivé

# What an op does, as the rest of "wants to …": the op isn't in the table.
control-action-unknown = modifier quelque chose dans cet espace de travail
# What an agent wants to do, as the rest of "wants to …".
control-action-spawn-chat-tab = ouvrir un onglet de discussion
control-action-start-conversation = démarrer une conversation
control-action-send-follow-up = envoyer un suivi à une autre discussion
control-action-message-concierge = écrire à Concierge
control-action-close-tab = fermer un onglet de discussion
control-action-start-terminal = démarrer un terminal
control-action-stop-terminal = arrêter un terminal
control-action-write-terminal = saisir du texte dans un terminal
control-action-run-queued = exécuter une commande dans la file de calcul
control-action-cancel-job = annuler une tâche de la file de calcul
control-action-open-tab = ouvrir un onglet
control-action-focus-tab = mettre un onglet de discussion au premier plan
control-action-focus-dock-tab = mettre un terminal au premier plan
control-action-focus-panel = mettre un panneau au premier plan
control-action-focus-workspace = passer à un autre espace de travail
control-action-create-workspace = créer un espace de travail
control-action-set-workspace-status = déplacer cet espace de travail sur le tableau
control-action-merge-pull-request = fusionner la pull request ou la demande de fusion
control-action-set-name = renommer sa discussion
control-action-set-branch-name = renommer la branche
control-action-set-summary = définir le résumé de sa discussion
control-action-add-diff-comments = ajouter des commentaires de revue
control-action-resolve-diff-comments = résoudre des commentaires de revue
control-action-start-review = démarrer une revue
control-action-linear-create-comment = commenter un ticket Linear
control-action-linear-create-issue = créer un ticket Linear
control-action-linear-update-issue = mettre à jour un ticket Linear

# A settings section's name, as Settings names it.
control-section-general = Général
control-section-models = Modèles
control-section-providers = Fournisseurs
# Same as English.
control-section-git = Git
control-section-appearance = Apparence
# Same as English.
control-section-concierge = Concierge
control-section-experimental = Expérimental
