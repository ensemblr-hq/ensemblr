## The composer: its buttons, popups, strips, the model picker's words, and the dialogs that move things between Accounts.

# The composer button that opens the file chooser. Tooltip.
composer-attach-files = Joindre des fichiers
# The Remove button on an Attachment chip. Tooltip.
composer-attachment-remove = Retirer cette pièce jointe
# The composer's Stop button, while a turn runs. Tooltip and accessibility label.
composer-stop = Arrêter
# The composer's Send button. Accessibility label; the tooltip is the send key.
composer-send = Envoyer

# What the empty field says: $agent is the Harness's agent name, such as Claude. Keep it on one line.
composer-placeholder = Demandez à { $agent }. / pour les commandes, @ pour les fichiers.

# Shown when a directory is dropped on the composer.
composer-attachments-no-folders = Un dossier ne peut pas accompagner un message. Joignez-le plutôt à la tâche avec le + sous la zone de saisie.

# Shown when a directory is dropped on the Quick panel, which has no button that attaches a Folder.
composer-attachments-no-folders-quick = Un dossier ne peut pas accompagner un message. Ouvrez une tâche dans la fenêtre principale et joignez-le là.

# Shown when more files are added than a message takes. $max is the limit.
composer-attachments-too-many = Un message accepte { $max } pièces jointes au plus.

## The "/" and "@" popups.

# The tag on a slash command that only works in Claude Code's terminal; keep it short.
composer-popup-terminal-only = Terminal seulement
# The file popup, while the first search runs.
composer-popup-searching = Recherche de fichiers…
# The file popup, when nothing matched.
composer-popup-no-files = Aucun fichier
# What the "@" popup calls where a file was found; keep it short.
composer-place-folder = Dossier
composer-place-project = Projet
composer-place-scratch = Brouillon
composer-place-output = Résultat
composer-place-home = Personnel

## The model picker.

# What the model picker says for a model or thinking level left to the Harness when it can't name it.
composer-model-default = Par défaut
# The model button's tooltip before the Harness has started and listed its models. $agent is the Harness's agent name.
composer-model-tip-empty = Les modèles apparaissent dès que { $agent } a démarré
# The model button's tooltip once models are listed.
composer-model-tip = Le modèle et le niveau de réflexion de cette tâche, à partir de son prochain message
# The picker's empty state. $agent is the Harness's agent name.
composer-model-empty = Les modèles apparaissent dès que { $agent } a démarré.
# Why another Harness's models can't be picked once the Task has sent. $harness is the Harness's name.
composer-model-held = Démarrez une nouvelle tâche pour utiliser { $harness }
# The picker's footer menu heading for the Task's Access level.
composer-footer-access = Niveau d’accès
# The picker's footer menu heading for the Task's Approval mode.
composer-footer-approval = Mode d’approbation

## The context window meter.

# The meter popover's title.
composer-context-title = Fenêtre de contexte
# How much of the context window is used. $percent is a whole number.
composer-context-used = { $percent } % utilisé

## The Folders this Machine hasn't mapped, above the composer.

# What the strip says when the daemon refused a message for Folders it can't name here.
composer-unmapped-refused = Un dossier n’est pas sur cette machine.
# The strip's button that sends the message anyway, when one Folder is unmapped.
composer-unmapped-send-without-one = Envoyer sans ce dossier
# The same button when several Folders are unmapped.
composer-unmapped-send-without-many = Envoyer sans ces dossiers
# The button that asks for the directory a Folder is in here, when several Folders are listed. $name is the Folder's name.
composer-unmapped-map-named = Lier { $name }…
# The same button when one Folder is listed.
composer-unmapped-map = Lier…
# That button's tooltip for a Folder attached on another Machine. $machine is that Machine's name, $path where it sits.
composer-unmapped-attached-on = Joint sur { $machine } comme { $path }

## The voice button's status line.

# A failed dictation's button that tries again.
composer-voice-retry = Réessayer
# A failed dictation's button that downloads the speech model again.
composer-voice-redownload = Télécharger de nouveau

## The Ensemblr Bridge strip.

# The button that opens Settings' Ensemblr Bridge section; keep it short.
composer-bridge-defaults = Réglages par défaut…
# That button's tooltip.
composer-bridge-defaults-tip = Ouvrir la section Ensemblr Bridge des réglages

## Where a Task syncs: the Account chip and its menu, and the sign-out and move dialogs.

# The line under This Machine only in a picker.
composer-placement-this-machine-detail = Reste sur cette machine. Aucun serveur de synchronisation ne la reçoit.
# What a group, a picker or a mark calls a thing whose Account this Machine has left.
composer-placement-unknown-account = Un autre compte
# The composer's Account chip tooltip, after the Account's name and detail.
composer-placement-chip-tooltip = Où cette tâche se synchronise. À définir avant l’envoi.
# The name of the place for things that never sync.
composer-placement-this-machine-only = Cette machine seulement
# The line under an Account this Machine has left, in a picker.
composer-placement-account-gone = Cette machine n’y est plus connectée.
# The line under an Account that has an Alias. $email is its address, $host its server.
composer-placement-detail-alias = { $email } sur { $host }
# The line under an Account in a picker. $host is its server.
composer-placement-detail-syncs = Se synchronise via { $host }

# A count in the sign-out line.
composer-placement-count-project = { $count ->
    [one] 1 projet
   *[other] { $count } projets
}
composer-placement-count-task = { $count ->
    [one] 1 tâche
   *[other] { $count } tâches
}
composer-placement-count-automation = { $count ->
    [one] 1 automatisation
   *[other] { $count } automatisations
}
composer-placement-count-skill = { $count ->
    [one] 1 compétence
   *[other] { $count } compétences
}
# Joins the counts in the sign-out line. $rest is the earlier counts, already separated by commas.
composer-placement-list-end = { $rest } et { $last }

# The sign-out dialog's line when nothing of the Account is here.
composer-placement-leaving-none = Rien de ce compte n’est sur cette machine.
# What signing out removes. $list is the counts, such as "2 Projects and 1 Task". The Sync server keeps them.
composer-placement-leaving-kept = { $list } quittent cette machine. Le serveur de synchronisation les garde, et une nouvelle connexion avec la clé de récupération les ramène.
# The same when a Project is among them.
composer-placement-leaving-kept-projects = { $list } quittent cette machine. Le serveur de synchronisation les garde, et une nouvelle connexion avec la clé de récupération les ramène. Les tâches, la mémoire et les automatisations d’un projet partent avec lui.
# What signing out removes when this is the Account's last Machine, so the server keeps nothing.
composer-placement-leaving-last = { $list } quittent cette machine.
# The same when a Project is among them.
composer-placement-leaving-last-projects = { $list } quittent cette machine. Les tâches, la mémoire et les automatisations d’un projet partent avec lui.

# The warning when this Machine is the Account's last.
composer-placement-last-machine = C’est la dernière machine du compte. La déconnecter supprime le compte et tout son contenu du serveur de synchronisation. Cette action est irréversible.
# The warning when the server's list of Machines hasn't been read.
composer-placement-last-machine-maybe = Cette machine est peut-être la dernière du compte : le serveur de synchronisation n’a pas dit quelles machines il a. Si c’est le cas, la déconnecter supprime le compte et tout son contenu du serveur de synchronisation. Cette action est irréversible.
# The sign-out dialog's title. $account is the Account's address.
composer-placement-sign-out-question = Se déconnecter de { $account } ?
# The sign-out dialog's title once the sign-out failed.
composer-placement-sign-out-failed = Impossible de se déconnecter de { $account }
# The sign-out dialog's checkbox, followed by a picker of where to move things.
composer-placement-move-first = Les déplacer d’abord vers
# The sign-out dialog's body while it counts what leaves.
composer-placement-counting = Décompte de ce qui quitte cette machine…
# The sign-out dialog's button while things move. $done is the one being moved, $total how many.
composer-placement-signing-progress = Déplacement de { $done } sur { $total }…
# The sign-out dialog's button while it signs out.
composer-placement-signing-out = Déconnexion…
# The sign-out dialog's button when this is the Account's last Machine.
composer-placement-sign-out-delete = Se déconnecter et supprimer le compte
# The sign-out dialog's button.
composer-placement-sign-out = Se déconnecter

# The move dialog's line for a Project: what moves with it. Nothing is removed from a server.
composer-placement-move-project = Ses tâches, instructions, mémoire et automatisations partent avec lui.
# The same for a Project that syncs through $host, whose first copy is removed.
composer-placement-move-project-removed = Ses tâches, instructions, mémoire et automatisations partent avec lui. Il est supprimé définitivement de { $host }.
# The move dialog's line for an Automation.
composer-placement-move-automation = Ses exécutions partent avec elle.
# The same for an Automation that syncs through $host.
composer-placement-move-automation-removed = Ses exécutions partent avec elle. Elle est supprimée définitivement de { $host }.
# The move dialog's line for a Task or a Skill that syncs through $host.
composer-placement-move-removed = Supprimé définitivement de { $host }.
# The move dialog's title. $name is the thing's name.
composer-placement-move-question = Déplacer « { $name } »
# The move dialog's title once the move failed.
composer-placement-move-failed = Impossible de déplacer « { $name } »
# The move dialog's label before the picker of where to move to.
composer-placement-move-to = Déplacer vers
# The move dialog's button while it moves.
composer-placement-moving = Déplacement…
# The move dialog's button after a refusal.
composer-placement-move-retry = Réessayer
# The move dialog's button.
composer-placement-move = Déplacer

# The strip above the composer for a message that takes files from another Account's things to the Task's server. $count is the number of files, $from picks the source (machine, others or account), $name is the Account's name, $host the server.
composer-placement-reach = Ce message envoie { $count ->
    [one] un fichier
   *[other] { $count } fichiers
} { $from ->
    [machine] venant de cette machine seulement
    [others] venant d’autres comptes
   *[account] venant de { $name }
} vers { $host }.

## The Quick panel, the file right-click menu and the daemon start notices.

# Quick panel, Account picker button tooltip. $account is the Account the next click moves to.
composer-quick-account-tip = Où cette discussion se synchronise. Cliquez pour { $account }.

# Quick panel, line under the box while no Harness is set up.
composer-quick-setup-missing = Concierge n’est pas encore configuré.

# Quick panel, button beside that line; opens Concierge's Setup screen. Keep it short.
composer-quick-setup-open = Ouvrir Concierge

# Quick panel, button that moves the Chat to the Main window. Keep it short.
composer-quick-pop-out = Détacher

# Quick panel, the agent's name before the daemon names a Harness; the subject of the sentences below.
composer-quick-agent-generic = L’agent

# Quick panel, working line while the agent has not answered yet. $agent is its name.
composer-quick-thinking = { $agent } réfléchit…

# Quick panel, card title when the Chat waits for a permission. $agent is its name.
composer-quick-permission-title = { $agent } a besoin d’une autorisation pour continuer

# Quick panel, the card's explanation.
composer-quick-permission-why = Répondez-y dans la fenêtre principale.

# Quick panel, the card's button; opens the permission in the Main window.
composer-quick-permission-review = Examiner l’autorisation

# File menu, item that opens the file.
composer-menu-open = Ouvrir

# File menu, item that shows the file in the file manager.
composer-menu-show-in-folder = Afficher dans le dossier

# File menu, item that asks which app opens the file.
composer-menu-open-with = Ouvrir avec…

# File menu, item that puts the file's path on the clipboard.
composer-menu-copy-path = Copier le chemin

# File menu, item that puts the picture on the clipboard.
composer-menu-copy-image = Copier l’image

# File menu, item that makes a SKILL.md a new Skill.
composer-menu-add-to-skills = Ajouter aux compétences…

# File menu, greyed-out line when the file is gone.
composer-menu-missing = Fichier absent du disque

# Error notice when copying a picture fails. $reason is the system's reason.
composer-menu-copy-image-failed = Impossible de copier l’image. Réessayez. ({ $reason })

# Settings note under Restart on macOS: what restarting goes through.
composer-parts-service-restarts-launchd = Redémarre l’agent launchd du démon.

# Settings note under Restart on Linux: what restarting goes through.
composer-parts-service-restarts-systemd = Redémarre l’unité utilisateur systemd du démon.

# Notice title when the app could not start the daemon.
composer-parts-service-failed-title = Impossible de démarrer Concierge en arrière-plan.

# Notice detail. $reason is why it failed.
composer-parts-service-failed-detail = Choisissez « Réessayer », ou patientez : Concierge continue d’essayer. ({ $reason })

# Notice title when the daemon starts but keeps stopping.
composer-parts-service-stopping-title = Concierge s’arrête sans cesse en arrière-plan.

# Notice detail. $log says where to look: a file path on macOS, a command on Linux.
composer-parts-service-stopping-detail = Choisissez « Réessayer ». S’il continue de s’arrêter, son journal en donne peut-être la raison : { $log }.

# Notice title while the app starts the daemon.
composer-parts-service-starting = Démarrage de Concierge…

# Shown in the history when Edit can't put a message back. $held is how many Attachments the message box holds, $most how many a message takes.
composer-too-many-attachments = La zone de saisie contient { $held } pièces jointes. Un message en accepte au maximum { $most }. Retirez-en quelques-unes, puis choisissez de nouveau « Modifier ».
