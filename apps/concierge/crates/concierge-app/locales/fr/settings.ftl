
## Settings: the model and state layers (defaults, storage, network, about, shortcuts, skills, open at login, keys)

# Defaults for new Tasks, line at the top of the pane. `concierge chat` is a command; keep it in backticks.
settings-m-defaults-applies-to = S’applique aux nouvelles tâches de la fenêtre principale, du panneau rapide et de `concierge chat`. Les automatisations gardent leurs propres réglages.

# Defaults for new Tasks, note under the "Follow my last choice" switch.
settings-m-defaults-follow-note = Quand vous changez le niveau d’accès ou le mode d’approbation d’une tâche, les nouvelles tâches démarrent aussi avec ce réglage.

# Note after a change switched Grants off. { $name } is a Grant such as Browser control, { $level } the Access level.
settings-m-defaults-off-one = { $name } est maintenant désactivé : « { $level } » ne le permet pas.

# Same for several Grants. { $names } is a list of Grants.
settings-m-defaults-off-many = { $names } sont maintenant désactivés : « { $level } » ne les permet pas.

# Confirm dialog title before every new Task starts at Full access.
settings-m-defaults-full-title = Démarrer chaque nouvelle tâche en accès complet ?

# Confirm dialog text for Full access.
settings-m-defaults-full-detail = Les nouvelles tâches agissent comme vous, sans confinement.

# Confirm button for Full access.
settings-m-defaults-full-confirm = Utiliser l’accès complet

# Confirm dialog title before every new Task starts in Never ask mode.
settings-m-defaults-never-ask-title = Démarrer chaque nouvelle tâche en mode « Ne jamais demander » ?

# Confirm dialog title before every new Task starts in Auto mode.
settings-m-defaults-auto-title = Démarrer chaque nouvelle tâche en mode « Auto » ?

# Confirm dialog text for Auto mode.
settings-m-defaults-auto-detail = Les nouvelles tâches feront tout ce que permet leur niveau d’accès sans demander.

# Confirm button for Auto mode.
settings-m-defaults-auto-confirm = Utiliser « Auto »

# Confirm dialog title before a Grant is on for every new Task. { $grant } is the Grant's name.
settings-m-defaults-grant-title = Démarrer chaque nouvelle tâche avec « { $grant } » ?

# Confirm dialog text for the browser control Grant.
settings-m-defaults-grant-detail-browser = Les nouvelles tâches pourront utiliser votre vrai navigateur, où vous êtes connecté.

# Confirm dialog text for the computer use Grant.
settings-m-defaults-grant-detail-computer = Les nouvelles tâches pourront voir votre écran et piloter la souris et le clavier, après votre accord à chaque tour.

# Confirm button for a Grant. { $grant } is the Grant's name.
settings-m-defaults-grant-confirm = Activer « { $grant } »

# Access level row note. { $note } is what the level allows, { $names } the Grants it switches off.
settings-m-defaults-level-switches-off = { $note } Désactive { $names }.

# Approval mode row note for Ask.
settings-m-defaults-mode-ask = Demande avant chaque écriture, commande shell et action sortante.

# Approval mode row note for Auto.
settings-m-defaults-mode-auto = Va de l’avant, mais demande avant de supprimer définitivement en dehors du brouillon de la tâche.

# Approval mode row note for Never ask. Ask first is a Connector setting.
settings-m-defaults-mode-never-ask = Ne s’arrête pas pour demander, sauf pour les connecteurs réglés sur « Demander d’abord ».

# Model and thinking level lists, first row: Claude Code's own default.
settings-m-defaults-claude-code-default = Valeur par défaut de Claude Code

# Model list, shown while Claude Code has not said which models it offers.
settings-m-defaults-models-unknown = Les modèles apparaissent dès que Claude a démarré.

# Model list, line under the first row when Claude Code gives no description.
settings-m-defaults-whichever-model = Le modèle que Claude Code choisit.

# Model list, line under the first row when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-in-use-until = Utilisé jusqu’à ce que Claude Code propose de nouveau { $name }.

# Model list, warning when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-no-longer-offered = Claude Code ne propose plus { $name }. Les nouvelles tâches démarrent avec la valeur par défaut de Claude Code.

# Model name with the 1M token context suffix. { $name } is the model alias, such as Sonnet.
settings-m-defaults-wide-context = { $name } (contexte 1M)

# Thinking level row, line under Claude Code default.
settings-m-defaults-think-default-detail = Claude Code décide de la durée de réflexion.

# Thinking level row name.
settings-m-defaults-think-low = Faible

# Thinking level row, line under Low.
settings-m-defaults-think-low-detail = Le plus rapide

# Thinking level row name.
settings-m-defaults-think-medium = Moyen

# Thinking level row, line under Medium.
settings-m-defaults-think-medium-detail = Équilibré

# Thinking level row name.
settings-m-defaults-think-high = Élevé

# Thinking level row, line under High.
settings-m-defaults-think-high-detail = Plus profond

# Thinking level row name.
settings-m-defaults-think-xhigh = Très élevé

# Thinking level row, line under Extra high.
settings-m-defaults-think-xhigh-detail = Encore plus profond

# Thinking level row name.
settings-m-defaults-think-max = Maximum

# Thinking level row, line under Max.
settings-m-defaults-think-max-detail = Le plus profond

# Storage settings, line at the top of the pane.
settings-m-storage-intro = Vos tâches, et tout ce que Concierge et ses tâches gardent sur cet ordinateur, tâches supprimées comprises. Les fichiers que vous retirez ici vont à la corbeille.

# Storage settings, line under the "Clean up deleted Tasks" button: what it takes and what it leaves.
settings-m-storage-cleanup-line = Leurs brouillons et les fichiers de session de leurs agents. Les fichiers qu’elles ont créés dans vos dossiers ou votre dossier personnel restent : retirez-les un par un sous « Tâches ».

# Storage settings, line above the list of Tasks.
settings-m-storage-tasks-line = Chaque tâche active, et chaque tâche supprimée qui a encore des fichiers sur le disque, avec ce qu’elle garde. Cochez-en plusieurs pour les supprimer ensemble.

# Storage settings, line above the orphans: files that belong to no Task.
settings-m-storage-orphans-line = Dossiers de brouillon et fichiers Claude Code qui n’appartiennent à aucune tâche connue de Concierge.

# Storage settings, note under the speech model row: what removing it costs.
settings-m-storage-speech-model-note = La dictée télécharge de nouveau le modèle dont elle a besoin à la prochaine utilisation.

# Storage settings, tooltip on a disabled Move to trash button for a live Task's Scratch or Claude Code files.
settings-m-storage-in-use = La tâche l’utilise encore. Supprimez la tâche pour le retirer.

# Storage settings, tooltip on a disabled Move to trash button for an Output outside the cleanable folders.
settings-m-storage-outside = Il est hors des dossiers que Concierge peut nettoyer.

# Storage settings, title for a Task that has no title yet.
settings-m-storage-untitled = Sans titre

# Storage settings, filter choice: all Tasks, live and deleted.
settings-m-storage-shown-all = Toutes

# Storage settings, filter choice: only Tasks that were not deleted.
settings-m-storage-shown-live = Actives

# Storage settings, filter choice: only deleted Tasks.
settings-m-storage-shown-deleted = Supprimées

# Storage settings, sort choice: largest first.
settings-m-storage-sort-size = Taille

# Storage settings, sort choice: latest first.
# Same as English.
settings-m-storage-sort-date = Date

# Storage settings, Project filter choice for a Project without a name.
settings-m-storage-unnamed-project = Projet sans nom

# Storage settings, Project filter choice for Tasks in no Project.
settings-m-storage-no-project = Aucun projet

# Storage settings, Project filter button when no Project is picked.
settings-m-storage-all-projects = Tous les projets

# Dialog title before a deleted Task is removed from the Sync server. { $title } is the Task's title.
settings-m-storage-remove-title = Retirer « { $title } » du serveur ?

# Dialog text under that title. { $server } is the Sync server's host.
settings-m-storage-remove-note = L’historique, les fichiers et les copies publiées de cette tâche seront définitivement supprimés de { $server }. Vos machines et celles des personnes avec qui vous avez partagé la tâche en conservent leur copie jusqu’à leur prochaine synchronisation, puis la suppriment. Cette action est irréversible.

# Task title used inside the remove-from-server question when the Task has no title.
settings-m-storage-untitled-task = Tâche sans titre

# Line under a Task's title. { $when } is a relative time such as "2 days ago".
# Same as English.
settings-m-storage-active = Active { $when }

# Line under a deleted Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-deleted = Supprimée { $when }

# Storage totals bar legend: Task Scratch folders.
settings-m-storage-share-scratch = Brouillons

# Storage totals bar legend: files attached to messages.
settings-m-storage-share-attachments = Pièces jointes

# Storage totals bar legend: Outputs kept outside a Scratch folder.
settings-m-storage-share-outputs-elsewhere = Résultats hors brouillon

# Storage totals bar legend: Claude Code session files.
settings-m-storage-share-claude-sessions = Sessions Claude Code

# Storage totals bar legend: Codex session files.
settings-m-storage-share-codex-sessions = Sessions Codex

# Storage totals bar legend: Pi session files.
settings-m-storage-share-pi-sessions = Sessions Pi

# Storage totals bar legend: Muse Code session files.
settings-m-storage-share-muse-sessions = Sessions Muse Code

# Storage totals bar legend: downloaded speech models.
settings-m-storage-share-speech-models = Modèles vocaux

# Storage totals bar legend: Concierge's database.
settings-m-storage-share-database = Base de données

# Storage item kind label: a Scratch folder.
settings-m-storage-kind-scratch = Brouillon

# Storage item kind label: an Output the Task created.
settings-m-storage-kind-created = Créé

# Storage item kind label: an Output the Task changed.
settings-m-storage-kind-changed = Modifié

# Storage item kind label: a folder the Task works in.
settings-m-storage-kind-work-folder = Dossier de travail

# Storage item kind label: the downloaded speech model.
settings-m-storage-kind-speech-model = Modèles vocaux

# Storage item line when the file is gone.
settings-m-storage-missing = Introuvable

# Storage item line. { $size } is a size such as 2.1 MB.
settings-m-storage-in-attachments = { $size } en pièces jointes

# Storage item line for an Output or work folder inside the Task's Scratch.
settings-m-storage-in-scratch = Dans son brouillon

# Summary of files a bulk action moves to the trash, such as "3 items, 2.1 MB".
settings-m-storage-batch-summary = { $count ->
    [one] { $count } élément, { $size }
   *[other] { $count } éléments, { $size }
}

# Count of files, such as "3 items".
settings-m-storage-items = { $count ->
    [one] { $count } élément
   *[other] { $count } éléments
}

# Message after files were moved to the trash. { $size } is the space freed.
settings-m-storage-trashed = { $count ->
    [one] { $count } élément ({ $size }) déplacé vers la corbeille.
   *[other] { $count } éléments ({ $size }) déplacés vers la corbeille.
}

# Storage settings, tooltip on a deleted Task that can't be picked for bulk cleanup.
settings-m-storage-nothing-to-clean = Il ne reste que des fichiers de vos dossiers ou de votre dossier personnel : retirez-les un par un.

settings-m-storage-hidden-tasks = { $count ->
    [one] { $count } tâche supprimée qui n'a plus rien sur le disque est masquée.
   *[other] { $count } tâches supprimées qui n'ont plus rien sur le disque sont masquées.
}

# Storage settings, bulk summary under the list. "Tasks" are Concierge Tasks.
settings-m-storage-bulk-summary = { $count ->
    [one] { $count } tâche, { $size }
   *[other] { $count } tâches, { $size }
}

# Dialog title before deleting one picked Task. { $title } is the Task's title.
settings-m-storage-bulk-delete-one = Supprimer « { $title } » ?

# Dialog title before deleting several picked Tasks.
settings-m-storage-bulk-delete-many = { $count ->
    [one] Supprimer { $count } tâche ?
   *[other] Supprimer { $count } tâches ?
}

# Dialog text when the one picked Task was deleted already. { $size } is the space its files take.
settings-m-storage-bulk-description-already-one = Elle a déjà été supprimée. Ses fichiers de brouillon et de session ({ $size }) vont à la corbeille. Les fichiers qu’elle a créés dans vos dossiers ou votre dossier personnel restent.

# Dialog text when every picked Task was deleted already.
settings-m-storage-bulk-description-already-many = Elles ont déjà été supprimées. Leurs fichiers de brouillon et de session ({ $size }) vont à la corbeille. Les fichiers qu’elles ont créés dans vos dossiers ou votre dossier personnel restent.

# Dialog text when the one picked Task is live.
settings-m-storage-bulk-description-live-one = Sa conversation disparaît, et ses fichiers de brouillon et de session ({ $size }) vont à la corbeille. Les fichiers qu’elle a créés dans vos dossiers ou votre dossier personnel restent.

# Dialog text when several live Tasks are picked.
settings-m-storage-bulk-description-live-many = Leurs conversations disparaissent, et leurs fichiers de brouillon et de session ({ $size }) vont à la corbeille. Les fichiers qu’elles ont créés dans vos dossiers ou votre dossier personnel restent.

# Dialog text when live Tasks are picked together with exactly one that was deleted already.
settings-m-storage-bulk-description-mixed-one = Leurs conversations disparaissent, et leurs fichiers de brouillon et de session ({ $size }) vont à la corbeille. L’une d’elles avait déjà été supprimée et n’a plus que ses fichiers. Les fichiers qu’elles ont créés dans vos dossiers ou votre dossier personnel restent.

# Dialog text when live Tasks are picked together with { $already } that were deleted already (two or more).
settings-m-storage-bulk-description-mixed-many = Leurs conversations disparaissent, et leurs fichiers de brouillon et de session ({ $size }) vont à la corbeille. { $already } d’entre elles avaient déjà été supprimées et n’ont plus que leurs fichiers. Les fichiers qu’elles ont créés dans vos dossiers ou votre dossier personnel restent.

# Storage settings, row over the list while nothing is picked.
settings-m-storage-select-all = Tout sélectionner

# Storage settings, row over the list. { $picked } of { $selectable } Tasks are picked and take { $size }.
settings-m-storage-selection-line = { $picked } sur { $selectable } sélectionnées · { $size }

# Message after Tasks were deleted from the Storage list.
settings-m-storage-bulk-deleted = { $count ->
    [one] { $count } tâche supprimée.
   *[other] { $count } tâches supprimées.
}

# Error when the one live Task could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-one = Impossible de supprimer la tâche. ({ $error })

# Error when some of several live Tasks could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-many = Impossible de supprimer { $failed } tâches sur { $asked }. ({ $error })

# Delete Task dialog text when the Task's storage was not read yet.
settings-m-storage-deletion-general = Sa conversation disparaît, et ses fichiers de brouillon et de session vont à la corbeille. Les fichiers qu’elle a modifiés dans vos dossiers restent.

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-scratch = son brouillon ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-claude = sa session Claude Code ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-codex = sa session Codex ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-pi = sa session Pi ({ $size })

# Part of the delete question: the Muse Code session. { $size } is its size, such as 48 KB.
settings-m-storage-deletion-muse = sa session Muse Code ({ $size })

# Delete Task dialog text when no files go to the trash.
settings-m-storage-deletion-nothing = Sa conversation disparaît.

# Delete Task dialog text when one thing goes to the trash. { $what } is such as "its Scratch (2.1 MB)".
settings-m-storage-deletion-one = Sa conversation disparaît, et { $what } va à la corbeille.

# Delete Task dialog text when two things go to the trash.
settings-m-storage-deletion-two = Sa conversation disparaît, et { $first } et { $second } vont à la corbeille.

# Delete Task dialog, added after the text above when the Task created Outputs outside its Scratch.
settings-m-storage-deletion-with-outputs = { $moved } Elle a aussi créé les fichiers ci-dessous. Ils restent, sauf si vous les cochez.

# Network settings, line at the top of the pane: what the lists are for and when a change takes hold.
settings-m-network-applies-to = Ce réglage s’applique aux tâches et aux exécutions dont le niveau est inférieur à « Accès au dossier personnel », au prochain démarrage de leur agent. Un agent déjà lancé conserve sa liste d’hôtes.

# Network settings note on what no list can do. `:28981` is a port.
settings-m-network-ports-note = Aux niveaux inférieurs à « Accès au dossier personnel », seuls les ports 80 et 443 sont accessibles aux tâches. Pour utiliser un autre port, par exemple Paperless sur `:28981`, choisissez « Accès au dossier personnel ».

# Network settings note on why a host on this computer can stay blocked after it was added.
settings-m-network-localhost-note = Un nom qui pointe seulement vers cet ordinateur reste bloqué, sauf si `localhost` ou son adresse figure aussi dans la liste.

# Network settings line above the user's own hosts. Folder access and Sandboxed are access levels.
settings-m-network-your-hosts-line = L’accès au dossier les atteint. « En bac à sable » non : il s’en tient aux hôtes dont son harnais a besoin.

# Network settings line above a Connector's hosts. Home access, Sandboxed are access levels.
settings-m-network-servers-line = Chaque connecteur a accès à ses hôtes à tous les niveaux inférieurs à « Accès au dossier personnel », y compris « En bac à sable ».

# Network settings line above the built-in hosts.
settings-m-network-built-in-line = Chaque tâche les a déjà.

# Network settings line above the hosts a Task's proxy refused.
settings-m-network-refused-line = Ajoutez un hôte pour que l’accès au dossier l’atteigne. Des tâches ont essayé ceux-ci et ont été refusées.

# Alert note when the network settings file is invalid; what is wrong with the file shows under it.
settings-m-network-problem-note = Les tâches dont le niveau est inférieur à « Accès complet » ne peuvent pas démarrer. Ouvrez le fichier des réglages réseau, corrigez le problème indiqué ci-dessous, puis réessayez.

# Placeholder of the host field while it is empty.
# Same as English.
settings-m-network-placeholder = example.com

# Refusal under the host field when the host is already listed. { $host } is the typed host.
settings-m-network-already-in-list = `{ $host }` figure déjà dans cette liste.

# Refusal under the host field when a listed pattern covers the typed host.
settings-m-network-list-covers = `{ $listed }` dans cette liste couvre déjà `{ $host }`.

settings-m-network-invalid = `{ $host }` n’est ni un nom d’hôte, ni un joker `*.`, ni une adresse IP.
settings-m-network-apex = Cela couvre les sous-domaines de { $apex }, pas { $apex } lui-même. Ajoutez { $apex } séparément si vous en avez aussi besoin.
settings-m-network-shared-service = { $service } héberge les sites de n’importe qui : *.{ $service } laisse les tâches les atteindre tous, y compris ceux d’inconnus. Indiquez plutôt l’hôte exact.
settings-m-network-top-level = *.{ $domain } couvre tous les sites sous .{ $domain }. Indiquez plutôt les hôtes dont vous avez besoin.

# Refusal under the host field when a built-in host is reached at every access level.
settings-m-network-reached-every-level = Chaque niveau atteint déjà `{ $host }`.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-every-level-through = Chaque niveau atteint déjà `{ $host }`, via `{ $through }`.

# Refusal under the host field when a built-in host is reached by Folder access.
settings-m-network-reached-folder-access = L’accès au dossier atteint déjà `{ $host }`.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-folder-access-through = L’accès au dossier atteint déjà `{ $host }`, via `{ $through }`.

# About, and the copied version info: the build of a development build.
settings-m-about-development-build = Build de développement

# About, "Installed" row: the app was built from source, not installed as an AppImage or from Nix.
settings-m-about-install-mac-app = App Mac
settings-m-about-install-source = Compilée depuis les sources

# Copied version info line. { $build } is a commit and date, or the development build text.
settings-m-about-build-line = Build : { $build }

# Copied version info line. { $install } is AppImage, Nix or the built-from-source text.
settings-m-about-installed-line = Installation : { $install }

# Copied version info line. { $id } is the app id, such as dev.ensemblr.concierge.
settings-m-about-app-id-line = ID de l’app : { $id }

# Copied version info line. { $version } is the daemon's version.
settings-m-about-service-line = Service d’arrière-plan : { $version }

# Row label in the report's App section.
# Same as English.
settings-m-about-row-version = Version

# Row label in the report's App section.
# Same as English.
settings-m-about-row-build = Build

# Row label in the report's App section.
settings-m-about-row-installed = Installation

# Row label in the report's App section.
settings-m-about-row-app-id = ID de l’app

# Shortcuts settings, command name: start a new chat.
settings-m-shortcuts-label-new-chat = Nouvelle discussion

# Shortcuts settings, command name: open Settings.
settings-m-shortcuts-label-open-settings = Ouvrir les réglages

# Shortcuts settings, command name: search across all Tasks.
settings-m-shortcuts-label-search-tasks = Rechercher dans toutes les tâches

# Shortcuts settings, command name: go to the previous Task in the sidebar.
settings-m-shortcuts-label-previous-task = Tâche précédente

# Shortcuts settings, command name: go to the next Task in the sidebar.
settings-m-shortcuts-label-next-task = Tâche suivante

# Shortcuts settings, command name: scroll to the message the user wrote before.
settings-m-shortcuts-label-previous-prompt = Message précédent

# Shortcuts settings, command name: scroll to the message the user wrote after.
settings-m-shortcuts-label-next-prompt = Message suivant

# Shortcuts settings, command name: toggle the sidebar.
settings-m-shortcuts-label-toggle-sidebar = Afficher ou masquer la barre latérale

# Shortcuts settings, command name: toggle the Outputs panel.
settings-m-shortcuts-label-toggle-outputs = Afficher ou masquer les résultats

# Shortcuts settings, command name on macOS: the app stays in the menu bar, so this closes windows only.
settings-m-shortcuts-label-close-all-windows = Fermer toutes les fenêtres

# Shortcuts settings, command name on Linux: quit the app.
settings-m-shortcuts-label-quit = Quitter

# Shortcuts settings, line under the search command.
settings-m-shortcuts-description-search-tasks = Place le curseur dans le champ de recherche de la barre latérale.

# Shortcuts settings, line under the previous and next prompt commands.
settings-m-shortcuts-description-prompt-jump = Fait défiler la tâche ouverte jusqu’au message que vous avez écrit avant ou après.

# Shortcuts settings, line under the close-all-windows command on macOS.
settings-m-shortcuts-description-quit-mac = Concierge reste actif dans la barre des menus. Quittez-le depuis l’icône de la barre des menus.

# Shortcuts settings, line under the quit command on Linux.
settings-m-shortcuts-description-quit = Fonctionne depuis toute fenêtre de Concierge.

# Shortcuts settings, warning under a command whose keystroke another command has. { $command } is that command's name.
settings-m-shortcuts-clash-command = C’est aussi le raccourci de « { $command } »

# Shortcuts settings, warning under a command whose keystroke text fields act on.
settings-m-shortcuts-clash-text-fields = Les champs de texte utilisent cette touche

# Send key setting, detail under the Enter option on Linux.
settings-m-shortcuts-detail-enter-linux = Maj+Entrée ajoute une nouvelle ligne.

# Send key setting, detail under the Enter option on macOS. ⇧ is the Shift key glyph.
settings-m-shortcuts-detail-enter-mac = ⇧Entrée ajoute une nouvelle ligne.

# Send key setting, detail under the Ctrl+Enter (⌘Enter on macOS) option.
settings-m-shortcuts-detail-ctrl-enter = Entrée ajoute une nouvelle ligne.

# Composer hint. { $keys } is the key that sends, such as Enter or Ctrl+Enter.
settings-m-shortcuts-hint-send = { $keys } pour envoyer

# Quick panel hint under an answer. { $keys } is the key that sends.
settings-m-shortcuts-hint-quick-panel = { $keys } pour demander · Échap pour fermer

# Skills section, text under the section title. Scratch is a Task's own folder.
settings-m-skills-intro = Les compétences sont des instructions que chaque agent charge quand le travail s’y prête. Elles se synchronisent vers vos autres machines. À un niveau inférieur à « Accès complet », une tâche laisse les nouvelles compétences dans son brouillon pour que vous les ajoutiez.

# Skills section, line under the Concierge Skills title.
settings-m-skills-concierge-line = Les nouvelles tâches reçoivent celles qui sont activées, à côté de celles de chaque agent.

# Skills section, shown when the list of Concierge Skills is empty.
settings-m-skills-none-yet = Pas encore de compétence Concierge. Ajoutez-en une et chaque agent pourra l’utiliser.

# Skills section, line under the agents' own skills title.
settings-m-skills-harnesses-line = Gérées par les agents eux-mêmes : Concierge ne fait que les lister. Ajoutez-les ou retirez-les dans l’agent.

# Skills section, shown when an agent's list holds none.
settings-m-skills-no-own = Pas encore de compétence propre.

# Delete dialog title. { $name } is the Skill's name.
settings-m-skills-delete-title = Supprimer « { $name } » ?

# Delete dialog text under the title.
settings-m-skills-delete-note = Les nouvelles tâches cessent de la recevoir, sur chaque machine de votre compte. Cette action est irréversible.

# Count of an agent's own skills, next to its name.
settings-m-skills-counted = { $count ->
    [0] Aucune compétence
    [one] { $count } compétence
   *[other] { $count } compétences
}

# Where an agent keeps its skills, one folder. { $directory } is a path in backticks, drawn as code.
settings-m-skills-looks-in-one = Cherche dans { $directory }.

# Where an agent keeps its skills, several folders. { $first } is a comma-separated list of paths in backticks, { $last } the final one.
settings-m-skills-looks-in-many = Cherche dans { $first } et { $last }.

# Skill editor title for a new Skill.
settings-m-skills-new-title = Nouvelle compétence

# Skill editor title for an existing Skill. { $name } is the Skill's name.
settings-m-skills-edit-title = Modifier { $name }

# Where on macOS the user turns Concierge back on after turning it off. Match the wording of the system's own Settings app.
settings-m-open-at-login-login-items = Réglages Système › Général › Ouverture et extensions

# Open at login row where a Nix configuration decides.
settings-m-open-at-login-managed-by-nix = Géré par votre configuration Nix.

# Open at login row when the user turned the Mac app off in System Settings. { $where } is the System Settings path.
settings-m-open-at-login-system-settings = Concierge est désactivé dans { $where }. Réactivez-le là-bas.

# Open at login row on Linux where home-manager decides. { $option } is a home-manager option name.
settings-m-open-at-login-nix-linux = Changez-le avec `{ $option }`.

# Open at login row on macOS where a Nix configuration decides.
settings-m-open-at-login-nix-mac = Changez-le là où votre configuration Nix lance Concierge.

# Open at login row when the AppImage leaves the autostart entry to another installation.
settings-m-open-at-login-other-installation = Concierge est aussi installé d’une autre façon ici, par exemple avec home-manager, et l’AppImage laisse cette installation tranquille. Changez-le là où cette installation est configurée.

# Open at login row on Linux for a build that is neither the AppImage nor started by Nix.
settings-m-open-at-login-nothing-linux = Seuls l’AppImage ou Concierge depuis Nix s’ouvrent à la connexion. Ce build n’est ni l’un ni l’autre.

# Open at login row on macOS for a binary run outside its app bundle.
settings-m-open-at-login-nothing-mac = Seul Concierge.app dans Applications s’ouvre à la connexion. Ce build s’exécute hors du bundle de l’app.

# Recovery key field, while it is empty. Shows the shape of the key; keep the groups of four.
# Same as English.
settings-m-keys-placeholder = XXXX-XXXX-XXXX-…

# Recovery key row while signing in to an Account that exists already.
settings-m-keys-sign-in-key-line = Tout le contenu du compte est chiffré avec elle. Sans elle, cette machine se connecte mais ne synchronise rien.

# Row that unlocks an Account. The key is 32 letters and digits.
settings-m-keys-unlock-line = 32 lettres et chiffres, tels que vous les avez notés.

# Fingerprint row in Settings. Collaborators are the people a Task is shared with.
settings-m-keys-fingerprint-line = Vos collaborateurs voient cette empreinte pour votre clé. Si l’empreinte qu’ils voient diffère de celle-ci, ne partagez rien tant qu’elles ne correspondent pas.

# Recovery key row of an Account that can make a new key.
settings-m-keys-recovery-row-line = Ouvre ce compte sur une nouvelle machine.

# Dialog title before a new Recovery key replaces the old one.
settings-m-keys-new-key-title = Créer une nouvelle clé de récupération ?

# Dialog note under the new-key question.
settings-m-keys-new-key-note = La clé de récupération actuelle cesse de fonctionner. Une nouvelle machine ne pourra alors lire le compte qu’avec la nouvelle clé. Les machines déjà connectées continuent de se synchroniser.

# Title of the screen that shows a Recovery key made with the Account.
settings-m-keys-save-title = Enregistrez votre clé de récupération

# Title of the screen that shows a Recovery key that replaced another.
settings-m-keys-save-new-title = Enregistrez votre nouvelle clé de récupération

# Line on the Recovery key screen saying what the key is for.
settings-m-keys-save-line = Une nouvelle machine a besoin de cette clé pour lire quoi que ce soit dans le compte. Gardez-la dans un gestionnaire de mots de passe ou notez-la. Elle ne s’affiche qu’une seule fois.

# Line on the Recovery key screen saying the old key no longer works.
settings-m-keys-old-key-gone = L’ancienne clé de récupération ne fonctionne plus.

# Warning on the Recovery key screen about losing the key.
settings-m-keys-loss-warning = Si vous perdez cette clé et toutes les machines connectées au compte, les données sont perdues pour toujours. Personne ne peut les récupérer, pas même l’opérateur du serveur.

# Checkbox label that has to be ticked before the Recovery key screen closes.
settings-m-keys-kept-label = Je l’ai rangée en lieu sûr

# Line above the fingerprints in a shared Task's Collaborator list.
settings-m-keys-compare-line = Comparez chaque empreinte avec la personne concernée en dehors de Concierge. Si elles ne correspondent pas, une clé a peut-être été remplacée : ne partagez rien tant qu’elles ne correspondent pas.

# Warning under a Collaborator whose key changed after they were invited.
settings-m-keys-changed-since-invited = Sa clé a changé depuis son invitation. Vérifiez cette empreinte avec elle avant de partager davantage.

# Warning under the Task's starter whose key changed after the Collaborator joined.
settings-m-keys-changed-since-joined = Sa clé a changé depuis que vous avez rejoint la tâche. Vérifiez cette empreinte avec elle avant de partager davantage.

# Line under the Recovery key screen's title. { $email } is the Account's email, { $host } the server.
settings-m-keys-for-line = Pour `{ $email }` sur `{ $host }`.

# Defaults for new Tasks, error line when a change failed. { $error } is the daemon's reason.
settings-m-defaults-change-failed = Impossible de modifier les valeurs par défaut. Réessayez. ({ $error })

# Network settings, error line when a change to the hosts failed. { $error } is the daemon's reason.
settings-m-network-change-failed = Impossible de modifier les hôtes. Réessayez. ({ $error })

# Skills section, error line when turning a Skill on or off failed. { $error } is the daemon's reason.
settings-m-skills-toggle-failed = Impossible d’activer ou de désactiver la compétence. Réessayez. ({ $error })

# Skills section, error line when deleting a Skill failed. { $error } is the daemon's reason.
settings-m-skills-delete-failed = Impossible de supprimer la compétence. Réessayez. ({ $error })

# Skills section, error line when reading a Skill failed. { $error } is the daemon's reason.
settings-m-skills-read-failed = Impossible de lire la compétence. ({ $error })

# Storage settings, error line when removing a Task from the Sync server failed. { $error } is the reason.
settings-m-storage-remove-failed = Impossible de la retirer du serveur. Réessayez. ({ $error })

# Storage settings, error line when moving files to the trash failed. { $error } is the reason.
settings-m-storage-trash-failed = Impossible de les déplacer vers la corbeille. Réessayez. ({ $error })

# Storage settings, error line when moving deleted Tasks' files to the trash failed. { $error } is the reason.
settings-m-storage-bulk-trash-failed = Impossible de déplacer leurs fichiers vers la corbeille. ({ $error })

# Open at login row, error line when changing the setting failed. { $error } is the reason.
settings-m-open-at-login-change-failed = Impossible de changer l’ouverture de Concierge à la connexion. Réessayez. ({ $error })

# Open at login row, error line when reading what starts at login failed. { $error } is the reason.
settings-m-open-at-login-read-failed = Impossible de lire ce qui démarre à la connexion. ({ $error })

## Settings panes: General, Hotkeys, Network, Storage, Skills, About, Defaults, Ensemblr Bridge, Connectors, and the parts they share.

# General pane, the Open at login row's description.
settings-general-open-at-login-description = Démarrer Concierge à votre connexion.

# General pane, under the Startup heading (macOS).
settings-general-startup-line-macos = Concierge démarre dans la barre des menus à votre connexion, sans fenêtre ouverte. Les automatisations s’exécutent à la connexion dans les deux cas.

# General pane, under the Startup heading (Linux).
settings-general-startup-line-other = Concierge démarre dans la zone de notification à votre connexion, sans fenêtre ouverte. Les automatisations s’exécutent à la connexion dans les deux cas.

# General pane, shown while the system hasn't answered yet.
settings-general-checking = Vérification de ce qui démarre à la connexion…

# General pane, the locked value when a Nix configuration turns Open at login on; keep it short.
settings-general-on = Activé

# General pane, the locked value when a Nix configuration turns Open at login off; keep it short.
settings-general-off = Désactivé

# General pane, the label of the Open at login row.
settings-general-open-at-login = Ouvrir à la connexion

# General pane, button that reads the login list again after a failure.
settings-general-try-again = Réessayer

# General pane, the section heading.
settings-general-startup = Démarrage

# Settings panes, button that loads a pane again after a failure.
settings-parts-try-again = Réessayer

# Settings panes, the failure line: what failed, then why. $what is the pane's own sentence, $reason the daemon's words.
settings-parts-failed-with-reason = { $what } : { $reason }

# About pane, under the name. { $version } is the version number.
# Same as English.
settings-about-version = Version { $version }

# About pane, row label for the build.
# Same as English.
settings-about-build = Build

# About pane, row label for how Concierge was installed.
settings-about-installed = Installation

# About pane, row label for who made Concierge.
settings-about-creator = Créateur

# About pane, row label for the application id.
settings-about-app-id = ID de l’app

# About pane, row label for the background service.
settings-about-background-service = Service d’arrière-plan

# About pane, row label for the license.
settings-about-license = Licence

# About pane, row label for the Rust crates' licenses.
settings-about-rust-crates = Crates Rust

# About pane, heading of the open source software section.
settings-about-open-source = Logiciels open source

# About pane, button that copies the version info; keep it short.
settings-about-copy-version = Copier les infos de version

# About pane, shown beside the Copy button for a moment after copying.
settings-about-copied = Copié

# About pane, tooltip of the Quit button. { $keys } is the shortcut.
settings-about-quit-tooltip = Quitter Concierge ({ $keys })

# About pane, button that quits the app; keep it short.
settings-about-quit = Quitter Concierge

# Connectors pane, heading of the section with the default for every Task.
settings-connectors-default-title = Valeur par défaut pour chaque tâche

# Connectors pane, shown when reading the Connectors failed, before the reason.
settings-connectors-waiting-failed = Impossible de lire les connecteurs

# Connectors pane, shown while the Connectors load.
settings-connectors-waiting-loading = Lecture des connecteurs…

# Connectors pane, button that shows or hides how a Connector starts and its tools' own names.
settings-connectors-technical = Détails techniques

# Connectors pane, shown under an open Connector that listed no tools.
settings-connectors-no-tools = Il n’a proposé aucun outil à sa dernière connexion.

# Connectors pane, in an opened Connector that isn't connected and has no known tools.
settings-connectors-tools-once-connected = Ses outils s’affichent une fois qu’il est connecté.

# Connectors pane, button that shows or hides a Connector's tools. { $count } is how many.
settings-connectors-tools-count = Outils · { $count }

# Ensemblr Bridge pane, the line under the default section's heading.
settings-ensemblr-default-line = Ce que reçoit chaque tâche, sauf si son projet ou la tâche le change. Une tâche a aussi besoin d’un projet Ensemblr lié : liez-en un dans l’onglet Ensemblr d’un projet, ou avec le bouton Bridge de la zone de saisie.

# Ensemblr Bridge pane, the line under the Messages heading.
settings-ensemblr-messages-line = Les agents d’Ensemblr peuvent écrire à une tâche ici.

# Ensemblr Bridge pane, heading of the section that says how Ensemblr is.
settings-ensemblr-status = État

# Ensemblr Bridge pane, heading of the section with the default for every Task.
settings-ensemblr-default-title = Valeur par défaut pour chaque tâche

# Ensemblr Bridge pane, heading of the section that picks the Task that takes Ensemblr's agents' messages.
# Same as English.
settings-ensemblr-messages = Messages

# Defaults pane, shown when reading the defaults failed, before the reason.
settings-defaults-waiting-failed = Impossible de lire les valeurs par défaut

# Defaults pane, shown while the defaults load.
settings-defaults-waiting-loading = Lecture des valeurs par défaut…

# Defaults pane, the Harness row's description.
settings-defaults-harness-line = Agent utilisé pour les nouvelles tâches. Vous pouvez en choisir un autre jusqu’au premier message.

# Defaults pane, under the model section's heading.
settings-defaults-model-line = Modèle utilisé pour les nouvelles tâches Claude Code et durée de sa réflexion avant de répondre. Les tâches des autres agents utilisent leurs propres réglages par défaut. Si le modèle ne propose pas le niveau de réflexion choisi, il utilise le plus proche.

# Defaults pane, heading of the Access level section.
settings-defaults-access-title = Niveau d’accès

# Defaults pane, under the Access level heading.
settings-defaults-access-line = Jusqu’où une nouvelle tâche peut aller.

# Defaults pane, heading of the Approval mode section.
settings-defaults-approval-title = Mode d’approbation

# Defaults pane, under the Approval mode heading. Ask, Auto and Never ask are the mode names.
settings-defaults-approval-line = Si une nouvelle tâche demande avant d’agir. En « Demander » et « Auto », tout ce qui sort du niveau d’accès demande ; en « Ne jamais demander », c’est refusé.

# Defaults pane, heading of the Grants section.
settings-defaults-grants-title = Autorisations

# Defaults pane, under the Grants heading.
settings-defaults-grants-line = Ce qu’une nouvelle tâche peut atteindre au-delà de son niveau d’accès.

# Defaults pane, the Model row's description when the chosen model has none.
settings-defaults-model-fallback = Modèle utilisé au démarrage d’une tâche.

# Defaults pane, label of the Model row.
settings-defaults-model = Modèle

# Defaults pane, title of the section on the Subagents a Task's agent starts.
settings-defaults-agents-title = Sous-agents

# Defaults pane, under that title.
settings-defaults-agents-line = Agents que l’agent d’une tâche démarre pour répartir le travail. Un changement s’applique à toutes les tâches de cet ordinateur dès leur prochain tour.

# Defaults pane, label of the switch that lets a Task's agent start Subagents on other agents than its own, such as Codex from Claude Code.
settings-defaults-cross-harness = Orchestration entre harnais

# Defaults pane, that switch's description.
settings-defaults-cross-harness-line = L’agent d’une tâche peut démarrer des sous-agents sur tout agent installé ici. Si l’option est désactivée, il ne peut les démarrer que sur le sien.

# Defaults pane, label of the switch for the Subagents an agent has itself. `{ $harness }` is its name, such as Codex.
settings-defaults-native-subagents = Sous-agents propres à { $harness }

# Defaults pane, that switch's description.
settings-defaults-native-subagents-line = { $harness } peut aussi démarrer des sous-agents avec ses propres outils. Si l’option est désactivée, il ne les démarre que par Concierge.

# Defaults pane, label of the row for Muse Code's Contributor mode, a setting of Muse Code's own.
settings-defaults-contributor = Mode Contributor

# Defaults pane, the Contributor mode row's description.
settings-defaults-contributor-line = Avec un abonnement Muse, Meta peut entraîner ses modèles avec vos prompts, votre code et les réponses. En échange, votre quota d’utilisation augmente.

# Defaults pane, Contributor mode: the choice that follows Muse Code's own setting.
settings-defaults-contributor-as-in-muse = Comme dans Muse Code

# Under that choice in the menu. /settings is a command in Muse Code; keep it.
settings-defaults-contributor-as-in-muse-line = Suit le réglage de /settings dans Muse.

# Defaults pane, Contributor mode: the choice that turns it off for every Muse Code Task.
settings-defaults-contributor-off = Désactivé

# Under that choice in the menu.
settings-defaults-contributor-off-line = Meta n’entraîne pas ses modèles avec ce qu’envoient vos tâches. S’applique au prochain démarrage d’une tâche.

# Defaults pane, heading of the model and thinking level section.
settings-defaults-model-title = Modèle et niveau de réflexion

# Defaults pane, label of the Harness row.
settings-defaults-harness = Harnais

# Defaults pane, label of the Thinking level row.
settings-defaults-thinking = Niveau de réflexion

# Defaults pane, label of the switch that makes a Task's last level or mode the default.
settings-defaults-follow = Suivre mon dernier choix

# Hotkeys pane, the recorder's button text while it waits for the new keys; keep it short, it sits in a button.
settings-hotkeys-recording = Appuyez sur le nouveau raccourci · Échap annule

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Linux keyboards.
settings-hotkeys-needs-modifier-linux = Maintenez Ctrl, Alt ou Super avec la touche, ou utilisez une touche F.

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Mac keyboards.
settings-hotkeys-needs-modifier-mac = Maintenez Contrôle, Option ou Commande avec la touche, ou utilisez une touche F.

# Hotkeys pane, what an unbound global shortcut shows; keep it short.
settings-hotkeys-not-set = Non défini

# Hotkeys pane, under a global shortcut whose keys change only in the desktop's settings.
settings-hotkeys-change-in-desktop = Changez-le dans les réglages clavier de votre bureau.

# Hotkeys pane, macOS: under a global shortcut that couldn't be registered.
settings-hotkeys-keys-taken = Une autre app utilise déjà ces touches. Le panneau rapide s’ouvre toujours depuis l’icône de la barre des menus.

# Hotkeys pane, macOS: under a shortcut other than the Quick panel's that couldn't be registered.
settings-hotkeys-keys-taken-other = Une autre app utilise déjà ces touches.

# Hotkeys pane, heading of the global shortcuts section.
settings-hotkeys-global-title = Raccourcis globaux

# Hotkeys pane, under the global shortcuts heading.
settings-hotkeys-global-line = Votre environnement de bureau gère ces raccourcis. Ils fonctionnent dans toutes les apps tant que Concierge est en cours d’exécution.

# Hotkeys pane, macOS: under the global shortcuts heading.
settings-hotkeys-global-line-mac = Concierge définit ces raccourcis. Ils fonctionnent dans toutes les apps tant qu’il est en cours d’exécution.

# Hotkeys pane, heading of the section that picks the key that sends a message.
settings-hotkeys-send-title = Envoyer les messages avec

# Hotkeys pane, under the Send messages with heading.
settings-hotkeys-send-line = Dans la fenêtre principale et dans le panneau rapide.

# Hotkeys pane, button that resets every in-app shortcut.
settings-hotkeys-reset-all = Tout rétablir par défaut

# Hotkeys pane, heading of the in-app shortcuts section.
settings-hotkeys-in-app-title = Raccourcis de l’app

# Hotkeys pane, under the in-app shortcuts heading.
settings-hotkeys-in-app-line = Cliquez sur un raccourci ou sélectionnez-le avec Entrée, puis appuyez sur la nouvelle combinaison de touches.

# Hotkeys pane, tooltip of a shortcut's keys button. { $command } is the command's name.
settings-hotkeys-change-for = Changer le raccourci de « { $command } »

# Hotkeys pane, tooltip of the button that resets one shortcut. { $keys } are its default keys.
settings-hotkeys-back-to = Revenir à { $keys }

# Hotkeys pane, shown while the global shortcuts are being set up.
settings-hotkeys-setting-up = Configuration…

# Hotkeys pane, button that opens the desktop's shortcut settings; keep it short.
settings-hotkeys-change = Modifier…

# Hotkeys pane, warning when the desktop's shortcut settings couldn't be opened. { $failure } is the reason.
settings-hotkeys-settings-failed = Impossible d’ouvrir les réglages de raccourcis de votre bureau. ({ $failure })

# Hotkeys pane, the value of a global shortcut that is turned off; keep it short.
settings-hotkeys-off = Désactivé

# Hotkeys pane, under a turned-off global shortcut. { $switch } is an environment variable name.
settings-hotkeys-turned-off = Désactivé par { $switch }.

# Hotkeys pane, above the command to bind by hand.
settings-hotkeys-bind-by-hand = Associez cette commande à une touche dans les réglages de votre bureau :

# Network pane, button that adds a refused host to the allowed hosts; keep it short.
settings-network-add = Ajouter

# Network pane, button that hides the refused hosts; keep it short.
settings-network-dismiss = Ignorer

# Network pane, heading of the section that lists hosts a Task's proxy refused.
settings-network-refused-title = Refusés pour une tâche

# Network pane, shown in an empty host list the user can add to.
settings-network-none-yet = Aucun pour l’instant.

# Network pane, shown in an empty host list the user can't change.
settings-network-none = Aucun.

# Network pane, heading of the section with the hosts the user allows.
settings-network-your-hosts-title = Vos hôtes

# Network pane, heading of the section with the hosts each Connector may reach.
settings-network-connectors-title = Connecteurs

# Network pane, row label for the hosts every level may reach.
settings-network-every-level = Tous les niveaux

# Network pane, row label for the hosts Folder access adds.
settings-network-folder-access-adds = Ajoutés par l’accès au dossier

# Network pane, heading of the section with the hosts that are always allowed.
settings-network-built-in-title = Intégrés

# Network pane, row label for the path of the settings file.
settings-network-file = Fichier

# Network pane, row label for the path a settings file link points to.
settings-network-links-to = Pointe vers

# Network pane, button that opens the settings file; keep it short.
settings-network-open-settings-file = Ouvrir le fichier de réglages

# Network pane, note under the lists. { $path } is where the list is kept; the backticks show it in the code font.
settings-network-kept-in = Concierge garde cette liste dans `{ $path }`.

# Network pane, button that reads the network settings again; keep it short.
settings-network-try-again = Réessayer

# Network pane, shown when the settings couldn't be read. { $failure } is the reason.
settings-network-load-failed = Impossible de lire les réglages réseau. Réessayez. ({ $failure })

# Network pane, shown while the network settings load.
settings-network-loading = Lecture des réglages réseau…

# Network pane, tooltip of the button that takes a host out of a list.
settings-network-remove = Retirer

# Network pane, label before the paths a Connector may read; keep it short, it has a fixed width.
settings-network-reads = Lit

# Network pane, label before the paths a Connector may write; keep it short, it has a fixed width.
settings-network-writes = Écrit

# Network pane, Pictures section, the switch row's description.
settings-network-pictures-load-line = Affiche les images dont une réponse contient le lien. Concierge télécharge chaque image une seule fois, via une connexion sécurisée et sans cookies, puis la conserve avec la tâche. Si ce réglage est désactivé, choisissez « Charger l’image » pour afficher une image.

# Network pane, Pictures section, under its heading.
settings-network-pictures-line = Les images des réponses viennent de vos dossiers, des fichiers d’une tâche et du web.

# Network pane, Pictures section, label of the switch row.
settings-network-pictures-load = Charger les images du web

# Network pane, heading of the Pictures section.
settings-network-pictures-title = Images

# Skills pane, shown when listing the Skills failed, before the reason.
settings-skills-waiting-failed = Impossible de lister les compétences

# Skills pane, shown while the Skills load.
settings-skills-waiting-loading = Lecture des compétences…

# Skills pane, button that starts a new Skill; keep it short.
settings-skills-new = Nouvelle compétence

# Skills pane, heading of the section with the Skills every agent gets.
settings-skills-concierge-title = Compétences Concierge

# Skills pane, heading of the section with the skills each installed agent keeps itself.
settings-skills-harnesses-title = Compétences propres à chaque agent

# Skills pane, button that hides a refusal message; keep it short.
settings-skills-dismiss = Ignorer

# Skills pane, under a Skill's description when the Machine has several Accounts. { $account } is the Account's name.
settings-skills-in-account = Dans { $account }

# Skills pane, tooltip of the button that moves a Skill to another Account.
settings-skills-move = Déplacer vers un compte…

# Skills pane, tooltip of the button that edits a Skill.
settings-skills-edit = Modifier

# Skills pane, tooltip of the button that deletes a Skill. The dots mean a question follows.
settings-skills-delete = Supprimer…

# Skills pane, the editor's line under its title. name: and description: are the SKILL.md front matter keys, which stay as they are.
settings-skills-editor-line = Contenu intégral du fichier SKILL.md. Dans l’en-tête, le champ name: donne le nom de la compétence et le champ description: indique quand l’agent doit l’utiliser.

# Skills pane, the editor's label before the Account picker.
settings-skills-account = Compte

# Skills pane, editor button that saves the Skill; keep it short.
settings-skills-save = Enregistrer

# Skills pane, editor button that closes the editor without saving; keep it short.
settings-skills-cancel = Annuler

# Skills pane, the confirm button of the dialog that deletes a Skill; keep it short.
settings-skills-delete-confirm = Supprimer

# Storage pane, shown when measuring failed, before the reason.
settings-storage-waiting-failed = Impossible de mesurer ce que Concierge garde sur le disque

# Storage pane, shown while the daemon measures.
settings-storage-waiting-loading = Mesure de ce que Concierge garde sur le disque…

# Storage pane, label of the measure-again button while it measures; keep it short.
settings-storage-measuring = Mesure…

# Storage pane, label of the button that measures again; keep it short.
settings-storage-refresh = Actualiser

# Storage pane, button that hides the notices after a move to the trash; keep it short.
settings-storage-dismiss = Ignorer

# Storage pane, warning heading over the files the daemon kept. { $what } is a count with its noun, such as "2 files".
settings-storage-stayed = Éléments conservés sur place ({ $what }) :

# Storage pane, the cleanup row's description when no deleted Task has files left.
settings-storage-nothing-to-clean = Rien à nettoyer.

# Storage pane, button that opens the question about cleaning up deleted Tasks; keep it short.
settings-storage-clean-up = Nettoyer…

# Storage pane, label of the cleanup row.
settings-storage-deleted-files = Fichiers des tâches supprimées

# Storage pane, heading of the cleanup section.
settings-storage-cleanup-title = Nettoyer les tâches supprimées

# Storage pane, button that opens the question about removing every orphan; keep it short.
settings-storage-remove-all = Tout retirer…

# Storage pane, title of the question about removing every orphan.
settings-storage-remove-orphans-title = Retirer tous les orphelins ?

# Storage pane, heading of the orphans section.
settings-storage-orphans-title = Orphelins

# Storage pane, heading of the speech model section.
settings-storage-speech-title = Modèles vocaux

# Storage pane, title of the question about cleaning up deleted Tasks.
settings-storage-cleanup-question = Nettoyer les tâches supprimées ?

# Storage pane, tooltip of the button that opens a file or folder.
settings-storage-open = Ouvrir

# Storage pane, tooltip of the button that shows a file or folder in the file manager.
settings-storage-show = Afficher dans le gestionnaire de fichiers

# Storage pane, tooltip of the button that moves a file or folder to the trash.
settings-storage-move-to-trash = Déplacer vers la corbeille

# Storage pane, title of the question before moving one file or folder to the trash. { $name } is its name.
settings-storage-move-question = Déplacer « { $name } » vers la corbeille ?

# Storage pane, button that opens the question about deleting the picked Tasks; keep it short.
settings-storage-delete = Supprimer…

# Storage pane, heading of the totals section.
settings-storage-on-disk = Sur le disque

# Storage pane, small text after the total size, as in "1.2 GB in total".
settings-storage-in-total = au total

# Storage pane, the confirm button of the question about moving files to the trash; keep it short.
settings-storage-confirm-trash = Déplacer vers la corbeille

# Storage pane, the confirm button of the question about deleting the picked Tasks; keep it short.
settings-storage-confirm-delete = Supprimer

# Storage pane, beside a Task in the delete question when the Task is already deleted.
settings-storage-deleted-already = Déjà supprimée

# Storage pane, under the list in the trash questions. { $summary } is a count and a size, such as "3 items, 2.1 MB".
settings-storage-total = Total : { $summary }

# Storage pane, shown in the Tasks list when the filters match no Task.
settings-storage-no-match = Aucune tâche ne correspond.

# Storage pane, shown in the Tasks list when the Tasks that remain keep no files.
settings-storage-no-files = Aucune tâche ne garde quoi que ce soit sur le disque.

# Storage pane, shown in the Tasks list when there are no Tasks.
settings-storage-no-tasks = Aucune tâche pour l’instant.

# Storage pane, heading of the Tasks section.
settings-storage-tasks-title = Tâches

# Storage pane, label before the sort buttons.
settings-storage-sort-by = Trier par

# Storage pane, button on a deleted Task that removes it from the Sync server.
settings-storage-remove-from-server = Retirer du serveur

# Storage pane, the confirm button of the question about removing a Task from the Sync server; keep it short.
settings-storage-remove = Retirer

# Storage pane, small mark beside a deleted Task's title; keep it short.
settings-storage-deleted = Supprimée

# Storage pane, shown under an open Task that keeps no files.
settings-storage-nothing-on-disk = Rien sur le disque.

# Settings, the line under the Ensemblr Bridge page's title.
settings-view-ensemblr-intro = Permet aux tâches d’ici de démarrer et de piloter des agents dans Ensemblr, et à ces agents de répondre.

# Settings, tooltip of the Back button in the narrow header. (Esc) is the key that does the same.
settings-view-back-tip = Retour (Échap)

# Settings, the word before the section's name in the narrow header; keep it short.
settings-view-title = Réglages

# Settings, the Back button at the top of the section list; keep it short.
settings-view-back = Retour

## Settings, General pane: the Language section (ADR 0212).

# General pane, heading of the Language section.
settings-language-title = Langue

# General pane, the label of the row that picks the language.
settings-language-row = Langue

# General pane, the line under the Language row's label.
settings-language-description = La langue dans laquelle Concierge affiche ses textes.

# General pane, first choice of the language picker: follow the computer's language. Other choices are language names in their own language and are not translated.
settings-language-system = Suivre le système

# General pane, heading of the dictation section.
settings-dictation-title = Dictée

# General pane, label of the row that picks the speech model dictation uses.
settings-dictation-model = Modèle vocal
