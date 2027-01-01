## A Task's timeline: its status words, tool lines, Subagents, outputs and the Task view's header and controls.

# What a Subagent's card says when Claude gave it no description.
timeline-subagent-undescribed = Sous-agent
# How many Subagents are running, in words.
timeline-subagents-running = { $count ->
    [one] { $count } sous-agent en cours
   *[other] { $count } sous-agents en cours
}

# The line under a file's name: what the Task did to it.
timeline-file-created = Créé
# The line under a file's name: what the Task did to it.
timeline-file-changed = Modifié
# The line under a file's name when the file isn't there any more.
timeline-file-missing = Introuvable

# The heading of the Work files section. $count is how many files there are.
timeline-work-files-heading = Fichiers de travail ({ $count })

## The screen of a deleted Task.

# What the screen of a deleted Task says.
timeline-task-deleted = Cette tâche a été supprimée
# The button on that screen, which closes the Task; keep it short.
timeline-deleted-back = Retour

## The Outputs panel and its toggle.

# The tooltip of the header icon that shows the Outputs panel.
timeline-outputs-show = Afficher les résultats
# The tooltip of the header icon that hides the Outputs panel.
timeline-outputs-hide = Masquer les résultats
# The header icon's label while the panel is hidden. $count is how many Outputs there are.
timeline-outputs-toggle-count = Résultats { $count }
# The tooltip of an Output that lives on another Machine. $machine is its name, $path the file's path there.
timeline-output-on-machine-path = Sur { $machine } : { $path }
# The line under the name of an Output that lives on another Machine. $machine is its name.
timeline-output-on-machine = Sur { $machine }

## The Task view's timeline lines.

# The label of a printed command's output when the command has no name.
timeline-command-output = Résultat de la commande
# A notice's link; keep it short.
timeline-open-network-settings = Ouvrir les réglages réseau
# A notice's link; keep it short.
timeline-open-connectors = Ouvrir les connecteurs
# A notice's link that picks a stopped turn up again; keep it short.
timeline-continue = Continuer
# The heading when the user declined to answer questions. $agent is the agent's name, $count how many questions it asked.
timeline-declined-questions = { $count ->
    [one] Vous avez refusé de répondre à la question de { $agent }
   *[other] Vous avez refusé de répondre aux questions de { $agent }
}
# The word on an approval line the user allowed.
timeline-approval-allowed = Autorisé
# The word on an approval line the user denied.
timeline-approval-denied = Refusé
# The word on an approval line that was withdrawn before the user answered.
timeline-approval-withdrawn = Retiré

## A Subagent's card, and a message that waits or was refused.

# What a Subagent's card says when it was stopped before it reported.
timeline-subagent-stopped = Arrêté avant d’avoir transmis un résultat.
# What a Subagent's card says while it has no result.
timeline-subagent-no-result = Pas encore de résultat.
# What the card of a Subagent that Concierge started says until it writes or does anything.
timeline-subagent-starting = Démarrage…
# What a held message says it waits for. $machine is the Machine's name.
timeline-held-for-machine = En attente de la fin du travail sur { $machine }
# What a held message says when it waits for a Machine the Task didn't name.
timeline-held-other-machine = En attente de la fin du travail sur l’autre machine
# What a message held for this Task's own turn says.
timeline-held-here = Attend que cette tâche soit libre
# What a refused message says. $reason is why the daemon refused it.
timeline-not-sent = Non envoyé : { $reason }
# A refused message's button; keep it short.
timeline-retry = Réessayer
# A refused message's button that sends it without the Folders this Machine hasn't mapped; keep it short.
timeline-send-without-it = Envoyer sans
# A refused message's button that puts it back in the message box; keep it short.
timeline-edit = Modifier
# The tooltip of that button.
timeline-edit-tip = Le remettre dans la zone de message

## A failed turn.

# Under a failed turn: what to do next. Case: signing in helps.
timeline-failure-next-sign-in = Connectez-vous, puis renvoyez votre message.
# Case: Pi, which is signed in from its own program. Keep pi and /login as they are.
timeline-failure-next-pi = Lancez pi dans un terminal, saisissez /login, puis renvoyez votre message.
# Case: it failed on another Machine, where signing in has to happen. $agent is the agent's name.
timeline-failure-next-elsewhere = Connectez-vous à { $agent } sur la machine où ce travail a eu lieu.
# Case: a rate limit or billing.
timeline-failure-next-plan = Vérifiez l’offre et la facturation, puis continuez.
# Case: the message itself was declined.
timeline-failure-next-change = Modifiez votre message et renvoyez-le.
# Case: sending the message again may work.
timeline-failure-next-again = Renvoyez votre message.
# Case: the provider blocked the account. Details is the toggle under this line.
timeline-failure-next-blocked = Le fournisseur en donne la raison dans Détails. Renvoyez votre message une fois le problème réglé.
# Case: the provider is down.
timeline-failure-next-wait = Renvoyez votre message dans un instant.
# Case: the account may not use the model.
timeline-failure-next-model = Choisissez un autre modèle, puis renvoyez votre message.
# Case: the conversation is too long.
timeline-failure-next-context = Raccourcissez votre message ou démarrez une nouvelle discussion.
# Case: a limit, or the agent cancelled. Continue is the button under this line.
timeline-failure-next-continue = Continuer reprend là où il s’est arrêté.

## The permission card's buttons.

# The permission card's note while the Task is held back. $held is the reason without its final full stop.
timeline-permission-held = { $held }. Répondez-y à la fin de la session.
# The permission card's button that denies the call; keep it short.
timeline-permission-deny = Refuser
# The permission card's button that allows this one call, beside a lasting allow; keep it short.
timeline-permission-allow-once = Autoriser une fois
# The permission card's button that allows the call; keep it short.
timeline-permission-allow = Autoriser

## The Task view's menus, header and footer.

# A right-click menu's item that copies the selected text; keep it short.
timeline-menu-copy = Copier
# A right-click menu's item that selects all the text; keep it short.
timeline-menu-select-all = Tout sélectionner
# The tooltip of the button in the Task header that opens its Access level, Approval mode and Grants.
timeline-reach-tip = Niveau d’accès, mode d’approbation et autorisations
# When an Approval mode stops to ask, in a few words; starts lowercase and follows the Access level's name.
timeline-approval-ask = demande avant d’agir
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-auto = demande avant de supprimer définitivement
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-never-ask = ne demande que pour les connecteurs
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-ask-line = Demande avant d’agir
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-auto-line = Demande avant de supprimer définitivement
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-never-ask-line = Ne demande que pour les connecteurs
# The error above the composer when the agent stopped. $agent is its name, $reason says why without a final full stop.
timeline-agent-stopped = { $agent } s’est arrêté : { $reason }. Votre prochain message le relance.
# Who a Task was shared by when the name isn't known.
timeline-the-owner = Le propriétaire
# The empty Task's invitation. $agent is the agent's name.
timeline-say-what-you-need = Dites ce qu’il vous faut. { $agent } démarre avec votre premier message.

# The history's line when the Task's Approval mode changed. $mode is its name.
timeline-notice-approval-mode = Mode d'approbation changé pour { $mode }.
# The history's line when the Task's model changed. $model is its name.
timeline-notice-model = Modèle changé pour { $model }.
# The history's line when the Task's thinking level changed. $level is its name.
timeline-notice-thinking-level = Niveau de réflexion changé pour { $level }.
# The history's line when the Task's Access level changed. $access is its name.
timeline-notice-access-level = Niveau d'accès changé pour { $access }.
# The history's line when a Folder was attached read and write. $path is the Folder's path.
timeline-notice-folder-attached = Dossier { $path } attaché.
# The history's line when a Folder was attached read only. $path is the Folder's path.
timeline-notice-folder-attached-read-only = Dossier { $path } attaché, en lecture seule.
# The history's line when a Folder was made read only. $path is the Folder's path.
timeline-notice-folder-made-read-only = Dossier { $path } passé en lecture seule.
# The history's line when a Folder was made read and write. $path is the Folder's path.
timeline-notice-folder-made-read-write = Dossier { $path } passé en lecture et écriture.
# The history's line when a Folder was detached. $path is the Folder's path.
timeline-notice-folder-detached = Dossier { $path } détaché.
# The history's line when the Task was archived.
timeline-notice-archived = Archivée.
# The history's line when the Task came back from the archive.
timeline-notice-unarchived = Sortie des archives.
# The history's line when the user stopped a turn.
timeline-notice-stopped = Arrêté.
