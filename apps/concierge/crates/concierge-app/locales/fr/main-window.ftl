## The main window: its sidebar, title bar, welcome screen, confirmations, notices, and the words the composer's meter and Harness-specific lines use.

# The composer's context meter, to a screen reader and in its tooltip. $percent is a whole number.
main-window-context-window-full = Fenêtre de contexte pleine à { $percent } %
# The context panel once the window is mostly full. $harness is the Harness's name.
main-window-context-window-compacts = { $harness } compacte la conversation quand la fenêtre se remplit.

# Above the composer when this Machine lacks the Task's Harness: the history reads, nothing can be sent. $harness is the Harness's name.
main-window-harness-missing = Cette tâche s’exécute sur { $harness }, qui n’est pas installé sur cet ordinateur. Installez { $harness } pour la poursuivre ici.
# Under a Harness in a picker. $program is the command's name.
main-window-harness-pick-detail = Lance la commande { $program } sur cet ordinateur.
# How the history names a Harness's own pick of a model or thinking level. $harness is the Harness's name.
main-window-harness-default = Valeur par défaut de { $harness }
# The composer's placeholder. $agent is the agent's name.
main-window-harness-ask-anything = Demandez n’importe quoi à { $agent }…
# The question card's note field. $agent is the agent's name.
main-window-harness-note-placeholder = Ajouter une note pour { $agent }
# The welcome line. $agent is the agent's name.
main-window-harness-welcome-question = Sur quoi { $agent } doit-il travailler ?
# The Connectors button's tooltip. $count is already worded, such as "2 Connectors"; $agent is the agent's name.
main-window-harness-connectors-tooltip = { $count } que { $agent } peut utiliser dans cette tâche
# The Outputs panel's Work files heading tooltip. $agent is the agent's name.
main-window-harness-work-files-tooltip = Fichiers que { $agent } garde pour lui, comme les instantanés et les journaux
# The tooltip of "Send without it" in the composer's strip. $agent is the agent's name.
main-window-harness-wont-reach-folder = { $agent } n’atteindra pas le dossier de ce message
# The tooltip of "Send without it" under a message the daemon refused. $agent is the agent's name.
main-window-harness-wont-reach-unmapped = { $agent } n’atteindra pas les dossiers que cette machine n’a pas liés

## Notices about the daemon, Claude Code, the tray icon and the keyboard shortcut.

# The reason shown when nothing answers on the daemon's socket. $socket is its path.
main-window-status-nothing-answers = Rien ne répond sur { $socket }
# A notice's headline when the Mac has no menu-bar icon.
main-window-status-menu-bar-missing = Concierge n’a pas pu ajouter son icône à la barre des menus.
# A notice's headline when the desktop has no tray icon.
main-window-status-tray-missing = Concierge n’a pas pu ajouter son icône à la zone de notification.
# What a missing menu-bar icon means for closing the window, when the Dock icon brings the app back.
main-window-status-tray-mac-returns = Fermer cette fenêtre laisse Concierge actif. Cliquez sur son icône du Dock pour rouvrir la fenêtre, et quittez-le depuis le menu de cette icône.
# What a missing menu-bar icon means for closing the window, when nothing brings the app back.
main-window-status-tray-mac-quits = Fermer cette fenêtre quitte Concierge.
# What a missing tray icon means for closing the window on Linux, when the app can be started again.
main-window-status-tray-linux-returns = Fermer cette fenêtre laisse Concierge actif. Relancez Concierge pour rouvrir cette fenêtre, et quittez-le avec Ctrl+Q. Sous GNOME, installez et activez l’extension AppIndicator pour obtenir une icône de zone de notification.
# What a missing tray icon means for closing the window on Linux, when nothing brings the app back.
main-window-status-tray-linux-quits = Fermer cette fenêtre quitte Concierge. Sous GNOME, installez et activez l’extension AppIndicator, puis relancez Concierge.
# What to do when the global shortcut couldn't be bound, on the Mac.
main-window-status-hotkey-mac = Le panneau rapide s’ouvre toujours depuis l’icône de la barre des menus.
# What to do when the global shortcut couldn't be bound, on Linux. Keep the quoted command as it is.
main-window-status-hotkey-linux = Associez « concierge-app --quick-panel » à une touche dans les réglages clavier de votre bureau.
# A notice's headline when the global keyboard shortcut couldn't be set up.
main-window-status-hotkey-failed = Concierge n’a pas pu configurer son raccourci clavier.
# A notice's headline while the UI reaches the daemon for the first time.
main-window-status-connecting = Connexion…
# A notice's headline while the connection to the daemon is coming back.
main-window-status-reconnecting = Reconnexion…
# A notice's headline when the daemon isn't running.
main-window-status-not-running = Concierge ne tourne pas en arrière-plan.
# The notice's detail when the daemon isn't running. $reason says why.
main-window-status-not-running-detail = Choisissez « Réessayer », ou patientez : Concierge continue d’essayer. ({ $reason })
# A notice's headline when the daemon doesn't answer.
main-window-status-not-responding = Concierge ne répond pas.
# The notice's detail when the daemon doesn't answer. $reason says why.
main-window-status-not-responding-detail = Redémarrez le service pour corriger cela. Les tâches en cours s’arrêtent et reprennent à votre prochain message. ({ $reason })
# A notice's headline when the daemon can't be reached for another reason.
main-window-status-cant-reach = Impossible de joindre Concierge en arrière-plan.
# A notice's headline when the check couldn't tell whether Claude Code is signed in.
main-window-status-claude-unknown = Concierge n’a pas pu savoir si Claude Code est connecté.
# A notice's headline when the installed Claude Code is too old and its version is unknown. $oldest is a version number.
main-window-status-claude-old = Ce Claude Code est antérieur à { $oldest }, la plus ancienne version que Concierge prend en charge.
# A notice's headline when the installed Claude Code is too old. $version and $oldest are version numbers.
main-window-status-claude-old-version = Claude Code { $version } est antérieur à { $oldest }, la plus ancienne version que Concierge prend en charge.
# The notice's detail for an old Claude Code. Keep the quoted command as it is.
main-window-status-claude-update = Mettez-le à jour avec « claude update », ou comme vous l’avez installé, puis vérifiez de nouveau.
# A notice's headline when a Harness's check couldn't tell whether it is ready. $harness is its name.
main-window-status-harness-unknown = Concierge n’a pas pu savoir si { $harness } est prêt.
# A notice's headline when the daemon couldn't be asked about Claude Code.
main-window-status-claude-check-failed = Impossible de vérifier Claude Code.

## The line under the Task header while changes wait for the turn at work to end.

# A waiting change, the first or a later one of the line below. $first is "yes" for the line's start, which takes a capital in English. $project is the Project's name.
main-window-waiting-moves = { $first ->
        [yes] Passe dans { $project }
       *[no] passe dans { $project }
    }
# A waiting change when the Project's name isn't known yet. $first is "yes" for the line's start.
main-window-waiting-moves-unnamed = { $first ->
        [yes] Passe dans son nouveau projet
       *[no] passe dans son nouveau projet
    }
# A waiting change. $first is "yes" for the line's start. $level is an Access level's name.
main-window-waiting-access-level = { $first ->
        [yes] Passe à « { $level } »
       *[no] passe à « { $level } »
    }
# A waiting change. $first is "yes" for the line's start. $grant is a Grant's name.
main-window-waiting-grant = { $first ->
        [yes] Active « { $grant } »
       *[no] active « { $grant } »
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-connectors = { $first ->
        [yes] Applique les nouveaux réglages des connecteurs
       *[no] applique les nouveaux réglages des connecteurs
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-writable = { $first ->
        [yes] Passe un dossier en lecture et écriture
       *[no] passe un dossier en lecture et écriture
    }
# Adds one more waiting change to the earlier ones of the line. $rest is what came before, $next the change.
# Same as English.
main-window-waiting-comma = { $rest }, { $next }
# Joins the waiting changes. $rest is the earlier ones, already joined, $last the final one.
main-window-waiting-and = { $rest } et { $last }
# The line under the Task header. $changes lists what waits, as "Moves into Taxes and switches to Full access".
main-window-waiting-line = { $changes } à la fin de ce tour.

# What the sidebar calls a Task that has no title yet.
main-window-untitled-task = Nouvelle tâche

## The Task rows: what a turn did and what the Task is doing now.

# What a turn did to its files, when it only changed some. $count is how many.
main-window-tally-changed = { $count ->
    [one] { $count } fichier modifié
   *[other] { $count } fichiers modifiés
}
# What a turn did to its files, when it only created some. $count is how many.
main-window-tally-created = { $count ->
    [one] { $count } fichier créé
   *[other] { $count } fichiers créés
}
# What a turn did to its files, when it created some and changed others.
main-window-tally-created-changed = { $created ->
    [one] { $created } fichier créé, { $changed } modifiés
   *[other] { $created } fichiers créés, { $changed } modifiés
}
# What the Task is doing, in a word: its message is on its way.
main-window-activity-sending = Envoi
# What the Task is doing, in a phrase: it asked a question.
main-window-activity-waiting = En attente de votre réponse
# What the Task is doing, in a word: the agent is writing its answer.
main-window-activity-writing = Écriture
# What the Task is doing when several tools run at once. $count is how many.
main-window-activity-running-tools = { $count ->
    [one] { $count } outil en cours
   *[other] { $count } outils en cours
}
# What the Task is doing, in a word: the agent is thinking.
main-window-activity-thinking = Réflexion
# The name a failure gives a tool call whose tool has no name.
main-window-failed-last-tool = Le dernier appel d’outil
# What a failed turn says. $name is the tool's name.
main-window-tool-failed = { $name } a échoué
# What a failed turn says, with the reason. $name is the tool's name, $why the first line of its output.
main-window-tool-failed-why = { $name } a échoué : { $why }

## The settings list's groups and sections.

# A heading over a group of settings sections.
# Same as English.
main-window-group-app = App
# A heading over a group of settings sections.
main-window-group-tasks = Tâches
# A heading over a group of settings sections.
main-window-group-you = Vous
# A heading over a group of settings sections.
main-window-group-help = Aide
# A settings section's name in the list; keep it short.
main-window-section-general = Général
# A settings section's name in the list; keep it short.
main-window-section-hotkeys = Raccourcis
# A settings section's name in the list; keep it short.
main-window-section-defaults = Valeurs par défaut des nouvelles tâches
# A settings section's name in the list; keep it short.
main-window-section-account = Compte
# A settings section's name in the list; keep it short.
main-window-section-connectors = Connecteurs
# A settings section's name in the list; keep it short.
# Same as English.
main-window-section-ensemblr = Ensemblr Bridge
# A settings section's name in the list; keep it short.
main-window-section-skills = Compétences
# A settings section's name in the list; keep it short.
main-window-section-network = Réseau
# A settings section's name in the list; keep it short.
main-window-section-storage = Tâches et stockage
# A settings section's name in the list; keep it short.
main-window-section-diagnostics = Diagnostic
# A settings section's name in the list; keep it short.
main-window-section-about = À propos

## The sidebar's foot and the notice banner.

# A Task mark's tooltip while it works.
main-window-mark-working = En cours
# A Task mark's tooltip while it waits for the user.
main-window-mark-needs-you = A besoin de vous
# A Task mark's tooltip when its last turn failed.
main-window-mark-failed = Échec
# At the foot of the sidebar while the connection to the daemon comes back; keep it short.
main-window-problem-reconnecting = Reconnexion…
# At the foot of the sidebar when the daemon isn't running; keep it short.
main-window-problem-not-running = Concierge ne tourne pas
# At the foot of the sidebar when the daemon doesn't answer; keep it short.
main-window-problem-not-responding = Concierge ne répond pas
# At the foot of the sidebar when the daemon can't be reached; keep it short.
main-window-problem-cant-reach = Concierge injoignable
# The Settings button's tooltip. $keys is its keyboard shortcut.
main-window-settings-tip = Réglages ({ $keys })
# The tooltip of a notice's close button.
main-window-dismiss = Ignorer
# A notice's button; keep it short.
main-window-remedy-try-again = Réessayer
# A notice's button; keep it short.
main-window-remedy-check-again = Revérifier
# A notice's button; keep it short.
main-window-remedy-got-it = Compris
# A notice's button; keep it short.
main-window-remedy-restart-when-idle = Redémarrer au repos
# A notice's button; keep it short.
main-window-remedy-restart-now = Redémarrer maintenant
# A notice's button; keep it short.
main-window-remedy-cancel = Annuler
# A notice's button; keep it short.
main-window-remedy-restart-service = Redémarrer le service

# A Task mark's label while it waits for the user's answer to a question.
main-window-mark-needs-your-answer = Attend votre réponse
# What a Task says while another Machine is at work on a message from another Account. $by is that Account, $machine the Machine.
main-window-elsewhere-working-on = Traite le message de { $by } sur { $machine }
# What a Task says while another Machine is at work on it. $machine is the Machine's name.
main-window-elsewhere-at-work = En cours sur { $machine }
# The note under a long tool text that was cut. $count is how many characters are not shown.
main-window-more-characters = { $count ->
    [one] … { $count } caractère de plus
   *[other] … { $count } caractères de plus
}

## The sidebar's Automations and the row menus shared by Automations, Projects and Tasks.

# The question when the user leaves the Automation editor with unsaved edits.
main-window-automation-discard-question = Enregistrer les modifications de cette automatisation ?
# A button in that question; keep it short.
main-window-automation-keep-editing = Continuer à modifier
# A button in that question; keep it short.
main-window-automation-discard = Abandonner
# A button in that question; keep it short.
main-window-automation-save = Enregistrer
# The sidebar's placeholder when there are no Automations.
main-window-automations-none = Aucune automatisation pour l’instant
# The sidebar section's heading over the Automations.
main-window-automations-heading = Automatisations
# The sidebar row that starts a new Automation.
main-window-new-automation = Nouvelle automatisation
# A row menu's item that renames the row.
main-window-rename = Renommer
# A row menu's item that turns an Automation's Trigger off.
main-window-automation-disable = Désactiver
# A row menu's item that turns an Automation's Trigger on.
main-window-automation-enable = Activer
# A row menu's item that opens the dialog moving a thing to another Account.
main-window-move-to-account = Déplacer vers un compte…
# A row menu's item that deletes the row; the question follows.
main-window-delete = Supprimer…
# A row menu's submenu that moves a thing into a Project.
main-window-move-to-project = Déplacer vers un projet
# The submenu's item that takes a thing out of any Project.
main-window-no-project = Aucun projet

## The title bar's buttons.

# The tooltip of the title bar's button while the sidebar is shown.
main-window-title-hide-sidebar = Masquer la barre latérale
# The tooltip of the title bar's button while the sidebar is hidden.
main-window-title-show-sidebar = Afficher la barre latérale
# The tooltip of the window's minimize button.
main-window-title-minimize = Réduire
# The tooltip of the window's restore button.
main-window-title-restore = Restaurer
# The tooltip of the window's maximize button.
main-window-title-maximize = Agrandir
# The tooltip of the window's close button.
main-window-title-close = Fermer

## The sidebar's Projects.

# The label of the dialog button that confirms a deletion; keep it short.
main-window-confirm-delete = Supprimer
# The placeholder of the box a new Project is named in.
main-window-project-name-placeholder = Nommer le projet
# The sidebar's placeholder when there are no Projects.
main-window-projects-none = Aucun projet pour l’instant
# The sidebar section's heading over the Projects.
main-window-projects-heading = Projets
# The tooltip of the button that starts a new Project.
main-window-project-new-tip = Nouveau projet
# The tooltip of the line under the naming box, which moves the new Project to the next Account. $account is that Account's name.
main-window-project-account-tip = Cliquez pour { $account }
# The tooltip of a Project row's button that starts a Task in it.
main-window-project-new-task-tip = Nouvelle tâche dans ce projet
# The tooltip of a Project row's menu button.
main-window-project-actions = Actions du projet
# The tooltip of a folded Project's chevron.
main-window-project-show-tasks = Afficher ses tâches
# The tooltip of an open Project's chevron.
main-window-project-fold-tasks = Replier ses tâches
# A Project menu's item that opens the Project.
main-window-project-open = Ouvrir le projet
# A Project menu's item that opens the Project's Connectors.
main-window-project-connectors = Connecteurs…
# A Project menu's item that opens the Project's Instructions.
# Same as English.
main-window-project-instructions = Instructions
# A Project menu's item that attaches a Folder.
main-window-project-attach-folder = Joindre un dossier
# A Project menu's item that attaches a Folder the agent can only read.
main-window-project-attach-folder-read-only = Joindre un dossier en lecture seule
# A Project menu's item that asks where the Project goes.
main-window-project-move-to = Déplacer vers…
# A Project row's tooltip when it has no Folders. $name is the Project's name; the name goes on the first line.
main-window-project-tooltip-no-folders = { $name }
    Pas encore de dossier
# The tooltip of the arrow beside New Chat.
main-window-new-menu-tip = Autres façons de démarrer
# An item of the menu beside New Chat.
main-window-new-cowork-task = Nouvelle tâche collaborative
# An item of the menu beside New Chat.
main-window-new-project = Nouveau projet

## The sidebar's Tasks.

# The sidebar section's heading over the pinned Tasks.
main-window-tasks-pinned = Épinglées
# The sidebar's placeholder when there are no Tasks.
main-window-tasks-none = Vos tâches apparaissent ici
# The sidebar section's heading over the Tasks.
main-window-tasks-heading = Tâches
# A Task menu's item that unpins the Task.
main-window-task-unpin = Désépingler
# A Task menu's item that pins the Task.
main-window-task-pin = Épingler
# A Task menu's item that opens its Project's directory in the file manager.
main-window-task-open-project-directory = Ouvrir le dossier du projet
# The Move to Project submenu's disabled item when there are no Projects.
main-window-task-no-projects = Aucun projet pour l’instant
# The Move to Project submenu's item that takes the Task out of its Project.
main-window-task-remove-from-project = Retirer du projet
# The question before deleting a Task. $title is the Task's title.
main-window-task-delete-question = Supprimer « { $title } » ?

## The Setup screen and the welcome screen.

# The Setup screen's title.
main-window-setup-title = Configurer Concierge
# The Setup screen's first paragraph.
main-window-setup-intro = Concierge a besoin que Claude Code, Codex ou Pi soit installé et connecté sur cet ordinateur. Configurez Claude Code ou Codex ci-dessous.
# What the Setup screen says while the daemon restarts to use a Harness it found. $harness is the Harness's name.
main-window-setup-restarting = { $harness } trouvé. Concierge redémarre son service d’arrière-plan pour l’utiliser…
# The line beside the Pi documentation button.
main-window-setup-pi-works = Pi fonctionne aussi. Configurez-le d’après sa documentation.
# The button that opens Pi's documentation.
main-window-setup-pi-docs = Documentation de Pi
# The Setup screen's button that checks the Harnesses again; keep it short.
main-window-setup-check-again = Revérifier
# The welcome screen's hint under the question.
main-window-welcome-hint = Démarrez une discussion, travaillez dans l’un de vos dossiers, ou reprenez une tâche depuis la barre latérale.
# The welcome screen's button that starts a Chat; keep it short.
main-window-welcome-new-chat = Nouvelle discussion
# The welcome screen's button that starts a Cowork task; keep it short.
main-window-welcome-new-cowork = Nouvelle tâche collaborative
# The title of the pane shown while nothing answers for the daemon.
main-window-offline-title = Concierge ne parvient pas à joindre son service d’arrière-plan
# The line under that title.
main-window-offline-detail = Vos discussions, tâches et automatisations reviennent dès qu’il répond. Concierge continue d’essayer.
# The pane's button that reaches for the daemon again; keep it short.
main-window-offline-try-again = Réessayer

## The sidebar's search.

# The placeholder of the sidebar's search box.
main-window-search-placeholder = Rechercher dans toutes les tâches
# The sidebar section's heading over the search hits.
main-window-search-results = Résultats de recherche
# The sidebar's placeholder when a search matches nothing.
main-window-search-no-match = Aucun résultat
# The sidebar's placeholder in an Account group with nothing in it.
main-window-nothing-here = Rien ici pour l’instant
# The tooltip over an Account's heading when the Account syncs. $name is the Account's name, $host the server it syncs through.
main-window-account-syncs-through = { $name }
    Se synchronise via { $host }

# The line under the new Project's naming box. $account is the Account it will go in.
main-window-project-in-account = Dans { $account }

# The notice's title when the background service is newer than the app.
main-window-skew-newer-title = Quittez Concierge puis rouvrez-le pour le mettre à jour.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-newer-detail = Version de l’app : { $app }. Version du service d’arrière-plan : { $daemon }.
# The notice's title when the app was updated under a running background service.
main-window-skew-older-title = Concierge a été mis à jour. Redémarrez son service d’arrière-plan pour terminer.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-older-detail = L’app est en version { $app } et le service utilise encore la version { $daemon }. Un redémarrage différé laisse les tâches en cours se terminer. Un redémarrage immédiat les arrête. Elles reprendront à votre prochain message.
# The notice's title while the app asks the service to restart.
main-window-skew-asking = Demande de redémarrage du service d’arrière-plan…
# Under the waiting title: when the restart happens.
main-window-skew-waiting-detail = Le service redémarrera dès la fin des tâches en cours.
# The notice's title while the service restarts.
main-window-skew-restarting = Redémarrage du service d’arrière-plan…
# The notice's title when the service couldn't be asked to restart.
main-window-skew-failed = Concierge n’a pas pu demander à son service d’arrière-plan de redémarrer.
# The notice's title while the restart waits for working Tasks. $busy is how many.
main-window-skew-waiting-title = { $busy ->
        [one] Redémarrage après la fin de la tâche en cours…
       *[other] Redémarrage après la fin des { $busy } tâches en cours…
    }
# The notice's title when the app is older than a service that speaks another protocol.
main-window-skew-incompatible-newer-title = Mettez Concierge à jour pour continuer.
# Under that title. $app and $daemon are the two protocol versions.
main-window-skew-incompatible-newer-detail = Rouvrez ensuite Concierge. L’app (protocole { $app }) est plus ancienne que son service d’arrière-plan (protocole { $daemon }).
# The notice's title when the service speaks an older protocol than the app.
main-window-skew-incompatible-older-title = Redémarrez le service pour terminer la mise à jour.
# Under that title.
main-window-skew-incompatible-older-detail = Les tâches en cours s’arrêteront et reprendront à votre prochain message.
# The notice's title when the protocol versions are equal but the service refuses.
main-window-skew-incompatible-equal-title = Redémarrez Concierge pour que les versions correspondent.

# The header's menu entry for the Task's own scratch folder.
main-window-place-scratch = Brouillon
# The header's menu entry for the Project's own folder.
main-window-place-project-directory = Dossier du projet
