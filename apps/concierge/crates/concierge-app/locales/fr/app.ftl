## The app shell: the tray icon, and the notices the app raises when a request fails.

# The tray menu's first item: brings the Main window forward.
app-tray-open = Ouvrir Concierge
# The tray menu's item that opens the Quick panel.
app-tray-quick-panel = Panneau rapide
# The tray menu's item that starts a new Chat.
app-tray-new-chat = Nouvelle discussion
# The tray menu's item that opens Settings.
app-tray-settings = Réglages…
# The tray menu's last item: the only way to end the app (it keeps running with its windows closed).
app-tray-quit = Quitter
# The tray icon's tooltip while Tasks wait for the user to allow something or answer.
app-tray-waiting = { $count ->
    [one] Une tâche a besoin de vous
   *[other] { $count } tâches ont besoin de vous
}

# The error notice or empty-state line when a request has no daemon to go to.
app-cant-reach-concierge-in-the-background = Impossible de joindre Concierge en arrière-plan.

# The notice when a Task is started while another is still being started.
app-concierge-is-already-starting-a-task = Concierge démarre déjà une tâche.

# The start of a failure notice: starting a new Chat failed. A reason follows it.
app-couldnt-start-a-chat = Impossible de démarrer une discussion

# The start of a failure notice: starting a Cowork task failed. A reason follows it.
app-couldnt-start-a-cowork-task = Impossible de démarrer une tâche collaborative

# The start of a failure notice: starting a Task in a Project failed. A reason follows it.
app-couldnt-start-a-task = Impossible de démarrer une tâche

# A failure notice: what failed (a sentence without its full stop, one of the "Couldn't ..." messages), then the reason from the daemon.
app-failed-try-again = { $failure }. Réessayez. ({ $error })

# The start of a failure notice: saving an Automation failed. A reason follows it.
app-couldnt-save-the-automation = Impossible d’enregistrer l’automatisation

# The start of a failure notice: turning an Automation on failed. A reason follows it.
app-couldnt-enable-the-automation = Impossible d’activer l’automatisation

# The start of a failure notice: turning an Automation off failed. A reason follows it.
app-couldnt-disable-the-automation = Impossible de désactiver l’automatisation

# The start of a failure notice: renaming an Automation failed. A reason follows it.
app-couldnt-rename-the-automation = Impossible de renommer l’automatisation

# The start of a failure notice: moving an Automation failed. A reason follows it.
app-couldnt-move-the-automation = Impossible de déplacer l’automatisation

# The start of a failure notice: deleting an Automation failed. A reason follows it.
app-couldnt-delete-the-automation = Impossible de supprimer l’automatisation

# The start of a failure notice: starting a Run of an Automation failed. A reason follows it.
app-couldnt-start-a-run = Impossible de démarrer une exécution

# The start of a failure notice: making a new secret for an Automation's trigger failed. A reason follows it.
app-couldnt-make-a-new-secret = Impossible de créer un nouveau secret

# The notice when the Task's Project is gone from the daemon, so its folder can't be opened.
app-this-task-isnt-in-a-project-any = Cette tâche n’est plus dans un projet.

# The start of a failure notice: opening a folder in the file manager failed. A reason follows it.
app-couldnt-open-the-file-manager = Impossible d’ouvrir le gestionnaire de fichiers

# The start of a failure notice: opening a file failed. A reason follows it.
app-couldnt-open-the-file = Impossible d’ouvrir le fichier

# The start of a failure notice: showing a file in its folder failed. A reason follows it.
app-couldnt-show-the-file-in-its-folder = Impossible d’afficher le fichier dans son dossier

# The notice when a file the user asked to open is gone. `name` is its file name.
app-file-gone = { $name } n’est plus sur le disque. Il a peut-être été déplacé ou supprimé.

# What the picker says about a Share for a Task the daemon doesn't have. `task` is its id.
app-no-such-task = Concierge n’a pas de tâche { $task } ; choisissez-en une autre.

# The reason shown when Settings can't open the global shortcuts' settings because the shortcut service isn't running. Lowercase: it follows a lead-in.
app-global-shortcuts-not-running = les raccourcis globaux ne sont pas actifs

# The start of a failure notice: restarting the daemon's service failed. A reason follows it.
app-couldnt-restart-the-service = Impossible de redémarrer le service

# The notice when a file chosen as a Skill couldn't be added. `name` is its file name, `reason` why.
app-couldnt-add-skill = Impossible d’ajouter { $name } aux compétences. ({ $reason })

# Why a chosen file isn't added as a Skill. Lowercase: it follows a lead-in.
app-skill-too-big = il est trop volumineux pour être une compétence

# The start of a failure notice: renaming a Task failed. A reason follows it.
app-couldnt-rename-the-task = Impossible de renommer la tâche

# The start of a failure notice: pinning a Task failed. A reason follows it.
app-couldnt-pin-the-task = Impossible d’épingler la tâche

# The start of a failure notice: unpinning a Task failed. A reason follows it.
app-couldnt-unpin-the-task = Impossible de désépingler la tâche

# The start of a failure notice: moving a Task failed. A reason follows it.
app-couldnt-move-the-task = Impossible de déplacer la tâche

# The start of a failure notice: deleting a Task failed. A reason follows it.
app-couldnt-delete-the-task = Impossible de supprimer la tâche

# The start of a failure notice: creating a Project failed. A reason follows it.
app-couldnt-create-the-project = Impossible de créer le projet

# The start of a failure notice: renaming a Project failed. A reason follows it.
app-couldnt-rename-the-project = Impossible de renommer le projet

# The start of a failure notice: deleting a Project failed. A reason follows it.
app-couldnt-delete-the-project = Impossible de supprimer le projet

# The start of a failure notice: moving a Project failed. A reason follows it.
app-couldnt-move-the-project = Impossible de déplacer le projet

# The start of a failure notice: attaching a Folder to a Project failed. A reason follows it.
app-couldnt-attach-the-folder = Impossible de joindre le dossier

# The start of a failure notice: detaching a Folder from a Project failed. A reason follows it.
app-couldnt-detach-the-folder = Impossible de détacher le dossier

# The start of a failure notice: mapping a Folder to a place on this computer failed. A reason follows it.
app-couldnt-map-the-folder = Impossible de lier le dossier

# The start of a failure notice: forgetting where a Folder is on this computer failed. A reason follows it.
app-couldnt-forget-where-the-folder-is = Impossible d’oublier l’emplacement du dossier

# The start of a failure notice: opening a Project's Instructions failed. A reason follows it.
app-couldnt-open-the-instructions = Impossible d’ouvrir les instructions

# The notice when something is asked of Concierge before its setup is finished.
app-concierge-isnt-set-up-yet-finish-on = Concierge n’est pas encore configuré. Terminez d’abord sur l’écran de configuration.

# The start of a failure notice: starting the install of Claude Code failed. A reason follows it.
app-couldnt-start-installing = Impossible de démarrer l’installation

# The start of a failure notice: stopping the install of Claude Code failed. A reason follows it.
app-couldnt-stop-installing = Impossible d’arrêter l’installation

# The start of a failure notice: starting Claude's sign-in failed. A reason follows it.
app-couldnt-start-signing-in = Impossible de démarrer la connexion

# The start of a failure notice: cancelling Claude's sign-in failed. A reason follows it.
app-couldnt-cancel-signing-in = Impossible d’annuler la connexion

# The name of the global shortcut that opens or closes the Quick panel, in the desktop's own shortcut settings.
app-open-or-close-the-concierge-quick-panel = Ouvrir ou fermer le panneau rapide de Concierge

# The name of the global shortcut that sends the copied text to Concierge (macOS), in the desktop's shortcut settings.
app-send-copied-text-to-concierge = Envoyer le texte copié à Concierge

# The name of the global shortcut that sends the selected text to Concierge (Linux), in the desktop's shortcut settings.
app-send-selection-to-concierge = Envoyer la sélection à Concierge

# Why the daemon can't start: the app's code signature was refused. Shown in Settings after a lead-in.
app-bad-signature = macOS n’accepte pas la signature de cette copie ; réinstallez Concierge

# A refusal from macOS's background-service manager. `said` is the system's description, `code` its error code to look up.
app-service-error = { $said } (erreur SMAppService { $code })

# Why the daemon can't start from an app without its launch agent. Shown in Settings after a lead-in.
app-missing-part = il manque un élément à cette copie de Concierge ; réinstallez-le

# Why the daemon doesn't start while the user has its launch agent turned off. `where` names the macOS settings page.
app-agent-turned-off = Concierge n’est pas autorisé à s’exécuter en arrière-plan ; activez-le dans { $where }

# Shown when a pasted picture can't be kept (Linux). The two names are environment variables and stay as written.
app-nowhere-for-pictures-linux = Ni XDG_CACHE_HOME ni HOME ne sont définis : il n’y a nulle part où garder une image collée.

# Shown when a pasted picture can't be kept (macOS). HOME is an environment variable and stays as written.
app-nowhere-for-pictures-macos = HOME n’est pas défini : il n’y a nulle part où garder une image collée.

# Shown when a picture can't be copied because the desktop has no clipboard Concierge can reach.
app-no-clipboard = Pas de presse-papiers où copier l’image : le bureau n’offre ni Wayland data control ni X11.

# What the Automation form says once a save went through.
app-saved = Enregistré.

# What the Automation form says once Run now started a Run on this computer.
app-started-a-run-it-shows-under-runs = Exécution démarrée. Elle apparaît sous « Exécutions ».

# What the Automation form says once its trigger's secret was replaced.
app-made-a-new-secret-the-old-one = Nouveau secret créé. L’ancien ne fonctionne plus.

# What the Automation editor says when there is nowhere to write the prompt file.
app-concierge-cant-find-your-cache-directory-so = Concierge ne trouve pas votre dossier de cache : il ne peut donc pas ouvrir le prompt dans votre éditeur.

# The start of a failure notice: opening an Automation's prompt in the user's editor failed. A reason follows it.
app-couldnt-open-the-prompt-in-your-editor = Impossible d’ouvrir le prompt dans votre éditeur

# What the Automation editor says once it took in a save from the user's editor.
app-took-in-the-prompt-you-saved-in = Le prompt enregistré dans votre éditeur a été repris. « Enregistrer » le conserve.

app-couldnt-read-the-prompt-you-saved = Impossible de lire le prompt enregistré dans votre éditeur

# The notice when the composer's @ file search failed. `error` says why.
app-couldnt-look-for-files = Impossible de chercher des fichiers. ({ $error })

# The start of a failure notice: sending the user's answer to a Computer use request failed. A reason follows it.
app-couldnt-send-your-answer = Impossible d’envoyer votre réponse

# The start of a failure notice: stopping a Computer use session failed. A reason follows it.
app-couldnt-stop-computer-use = Impossible d’arrêter l’utilisation de l’ordinateur

# The start of a failure notice: starting a Computer use session failed. A reason follows it.
app-couldnt-start-computer-use = Impossible de démarrer l’utilisation de l’ordinateur

# What "Couldn't change ..." names when several Connectors were changed at once. Lowercase: it sits inside a sentence.
app-the-connectors = les connecteurs

# The notice when saving a Connector's setting failed. `subject` is the Connector's name, or "the Connectors"; `error` says why.
app-couldnt-change-connectors = Impossible de modifier { $subject }. Réessayez. ({ $error })

# The notice when reading Ensemblr's Projects failed. `what` is the sentence saying it, `error` why.
app-links-read-failed = { $what }. ({ $error })

# The folder chooser's confirm button (it attaches the chosen Folder).
app-attach = Joindre

# What the UI says when the folder chooser can't open on Linux. The portal package names stay as written.
app-no-file-chooser-linux = Concierge n’a pas pu ouvrir de sélecteur de fichiers. Installez un portail de bureau XDG qui en propose un, comme xdg-desktop-portal-gtk ou xdg-desktop-portal-kde.

# What the UI says when the folder chooser can't open on macOS.
app-no-file-chooser-macos = Concierge n’a pas pu ouvrir de sélecteur de fichiers.

# What a picture's placeholder says when the daemon couldn't be asked about it.
app-couldnt-ask-for-it-it-shows-once = Impossible de la demander. Elle s’affichera au retour de Concierge.

# Why a picture isn't shown: it is outside the Task's Folders.
app-picture-its-outside-this-tasks-folders = Elle est hors des dossiers de cette tâche.

# Why a picture isn't shown: loading pictures from the web is off.
app-picture-pictures-from-the-web-are-off-in = Les images du web sont désactivées dans les réglages.

# Why a picture isn't shown: its web address isn't https.
app-picture-its-address-isnt-secure-so-it-wasnt = Son adresse n’est pas sécurisée : elle n’a pas été chargée.

# Why a picture isn't shown: the Task's Access level can't reach the web.
app-picture-this-tasks-access-level-doesnt-reach-the = Le niveau d’accès de cette tâche ne permet pas d’accéder au web.

# Why a picture isn't shown: the file doesn't exist.
app-picture-theres-no-such-file = Ce fichier n’existe pas.

# Why a picture isn't shown: the file is over the size limit.
app-picture-its-larger-than-10-mb = Elle dépasse 10 Mo.

# Why a picture isn't shown: the file isn't an image.
app-picture-it-isnt-a-picture = Ce n’est pas une image.

# Why a picture isn't shown: the address didn't answer.
app-picture-couldnt-reach-it = Impossible de l’atteindre.

# Why a picture isn't shown: its address is on the local network, which answers can't reach.
app-picture-local-address = Elle se trouve sur le réseau de cet ordinateur, que les réponses ne peuvent pas atteindre.

# What the dialog says when the Accounts pane was busy at its last step.
app-another-request-about-the-accounts-is-running = Une autre requête sur les comptes est en cours. Réessayez dans un instant.

# The notice when deleting a Memory file failed. `name` is the file's name, `error` why.
app-couldnt-delete-memory-file = Impossible de supprimer { $name }. Réessayez. ({ $error })

# The start of a failure notice: changing the Task's model failed. A reason follows it.
app-couldnt-change-the-model = Impossible de changer le modèle

# The start of a failure notice: changing the Task's thinking level failed. A reason follows it.
app-couldnt-change-the-thinking-level = Impossible de changer le niveau de réflexion

# The start of a failure notice: changing the Task's agent (Harness) failed. A reason follows it.
app-couldnt-change-the-agent-for-this-task = Impossible de changer l’agent de cette tâche

# The start of a failure notice: changing which Account a Task syncs to failed. A reason follows it.
app-couldnt-change-where-this-task-syncs = Impossible de changer la destination de synchronisation de cette tâche

# The start of a failure notice: changing the Task's Access level; `access` is the level's name failed. A reason follows it.
app-couldnt-change-access = Impossible de passer le niveau d’accès à « { $access } »

# The start of a failure notice: turning a Grant on for a Task failed. A reason follows it.
app-couldnt-switch-grant-on = Impossible d’activer « { $grant } »

# The start of a failure notice: turning a Grant off for a Task failed. A reason follows it.
app-couldnt-switch-grant-off = Impossible de désactiver « { $grant } »

# The open panel's button when Open with… asks which app to use.
app-open = Ouvrir

# What the Share picker says when there is nothing to send.
app-theres-nothing-to-share = Il n’y a rien à partager.

# What the Share picker says when the shortcut found no selected text and the clipboard is empty.
app-no-text-is-selected-and-the-clipboard = Aucun texte n’est sélectionné, et le presse-papiers n’en contient pas.

# Notice when the AppImage couldn't install itself as the app started. { $reason } is the system's own error, in English.
app-couldnt-set-up-start-at-login = Concierge n’a pas pu se configurer pour s’ouvrir à la connexion. Pour réessayer, lancez l’AppImage avec --install dans un terminal. ({ $reason })
