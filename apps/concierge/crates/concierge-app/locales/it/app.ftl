## The app shell: the tray icon, and the notices the app raises when a request fails.

# The tray menu's first item: brings the Main window forward.
app-tray-open = Apri Concierge
# The tray menu's item that opens the Quick panel.
app-tray-quick-panel = Pannello rapido
# The tray menu's item that starts a new Chat.
app-tray-new-chat = Nuova chat
# The tray menu's item that opens Settings.
app-tray-settings = Impostazioni…
# The tray menu's last item: the only way to end the app (it keeps running with its windows closed).
app-tray-quit = Esci
# The tray icon's tooltip while Tasks wait for the user to allow something or answer.
app-tray-waiting = { $count ->
    [one] Un’attività richiede la tua attenzione
   *[other] { $count } attività richiedono la tua attenzione
}

# The error notice or empty-state line when a request has no daemon to go to.
app-cant-reach-concierge-in-the-background = Impossibile contattare Concierge in background.

# The notice when a Task is started while another is still being started.
app-concierge-is-already-starting-a-task = Concierge sta già avviando un’attività.

# The start of a failure notice: starting a new Chat failed. A reason follows it.
app-couldnt-start-a-chat = Impossibile avviare una chat

# The start of a failure notice: starting a Cowork task failed. A reason follows it.
app-couldnt-start-a-cowork-task = Impossibile avviare un’attività collaborativa

# The start of a failure notice: starting a Task in a Project failed. A reason follows it.
app-couldnt-start-a-task = Impossibile avviare un’attività

# A failure notice: what failed (a sentence without its full stop, one of the "Couldn't ..." messages), then the reason from the daemon.
app-failed-try-again = { $failure }. Riprova. ({ $error })

# The start of a failure notice: saving an Automation failed. A reason follows it.
app-couldnt-save-the-automation = Impossibile salvare l’automazione

# The start of a failure notice: turning an Automation on failed. A reason follows it.
app-couldnt-enable-the-automation = Impossibile attivare l’automazione

# The start of a failure notice: turning an Automation off failed. A reason follows it.
app-couldnt-disable-the-automation = Impossibile disattivare l’automazione

# The start of a failure notice: renaming an Automation failed. A reason follows it.
app-couldnt-rename-the-automation = Impossibile rinominare l’automazione

# The start of a failure notice: moving an Automation failed. A reason follows it.
app-couldnt-move-the-automation = Impossibile spostare l’automazione

# The start of a failure notice: deleting an Automation failed. A reason follows it.
app-couldnt-delete-the-automation = Impossibile eliminare l’automazione

# The start of a failure notice: starting a Run of an Automation failed. A reason follows it.
app-couldnt-start-a-run = Impossibile avviare un’esecuzione

# The start of a failure notice: making a new secret for an Automation's trigger failed. A reason follows it.
app-couldnt-make-a-new-secret = Impossibile creare un nuovo segreto

# The notice when the Task's Project is gone from the daemon, so its folder can't be opened.
app-this-task-isnt-in-a-project-any = Questa attività non appartiene più a un progetto.

# The start of a failure notice: opening a folder in the file manager failed. A reason follows it.
app-couldnt-open-the-file-manager = Impossibile aprire il gestore file

# The start of a failure notice: opening a file failed. A reason follows it.
app-couldnt-open-the-file = Impossibile aprire il file

# The start of a failure notice: showing a file in its folder failed. A reason follows it.
app-couldnt-show-the-file-in-its-folder = Impossibile mostrare il file nella sua cartella

# The notice when a file the user asked to open is gone. `name` is its file name.
app-file-gone = { $name } non è più sul disco. Potrebbe essere stato spostato o eliminato.

# What the picker says about a Share for a Task the daemon doesn't have. `task` is its id.
app-no-such-task = Concierge non trova l’attività { $task }. Scegline un’altra.

# The reason shown when Settings can't open the global shortcuts' settings because the shortcut service isn't running. Lowercase: it follows a lead-in.
app-global-shortcuts-not-running = le scorciatoie globali non sono attive

# The start of a failure notice: restarting the daemon's service failed. A reason follows it.
app-couldnt-restart-the-service = Impossibile riavviare il servizio

# The notice when a file chosen as a Skill couldn't be added. `name` is its file name, `reason` why.
app-couldnt-add-skill = Impossibile aggiungere { $name } alle competenze. ({ $reason })

# Why a chosen file isn't added as a Skill. Lowercase: it follows a lead-in.
app-skill-too-big = è troppo grande per essere una competenza

# The start of a failure notice: renaming a Task failed. A reason follows it.
app-couldnt-rename-the-task = Impossibile rinominare l’attività

# The start of a failure notice: pinning a Task failed. A reason follows it.
app-couldnt-pin-the-task = Impossibile fissare l’attività

# The start of a failure notice: unpinning a Task failed. A reason follows it.
app-couldnt-unpin-the-task = Impossibile togliere l’attività da quelle fissate

# The start of a failure notice: moving a Task failed. A reason follows it.
app-couldnt-move-the-task = Impossibile spostare l’attività

# The start of a failure notice: deleting a Task failed. A reason follows it.
app-couldnt-delete-the-task = Impossibile eliminare l’attività

# The start of a failure notice: creating a Project failed. A reason follows it.
app-couldnt-create-the-project = Impossibile creare il progetto

# The start of a failure notice: renaming a Project failed. A reason follows it.
app-couldnt-rename-the-project = Impossibile rinominare il progetto

# The start of a failure notice: deleting a Project failed. A reason follows it.
app-couldnt-delete-the-project = Impossibile eliminare il progetto

# The start of a failure notice: moving a Project failed. A reason follows it.
app-couldnt-move-the-project = Impossibile spostare il progetto

# The start of a failure notice: attaching a Folder to a Project failed. A reason follows it.
app-couldnt-attach-the-folder = Impossibile allegare la cartella

# The start of a failure notice: detaching a Folder from a Project failed. A reason follows it.
app-couldnt-detach-the-folder = Impossibile scollegare la cartella

# The start of a failure notice: mapping a Folder to a place on this computer failed. A reason follows it.
app-couldnt-map-the-folder = Impossibile associare il percorso della cartella

# The start of a failure notice: forgetting where a Folder is on this computer failed. A reason follows it.
app-couldnt-forget-where-the-folder-is = Impossibile dimenticare il percorso della cartella

# The start of a failure notice: opening a Project's Instructions failed. A reason follows it.
app-couldnt-open-the-instructions = Impossibile aprire le istruzioni

# The notice when something is asked of Concierge before its setup is finished.
app-concierge-isnt-set-up-yet-finish-on = Concierge non è ancora configurato. Completa prima la schermata di configurazione.

# The start of a failure notice: starting the install of Claude Code failed. A reason follows it.
app-couldnt-start-installing = Impossibile avviare l’installazione

# The start of a failure notice: stopping the install of Claude Code failed. A reason follows it.
app-couldnt-stop-installing = Impossibile interrompere l’installazione

# The start of a failure notice: starting Claude's sign-in failed. A reason follows it.
app-couldnt-start-signing-in = Impossibile avviare l’accesso

# The start of a failure notice: cancelling Claude's sign-in failed. A reason follows it.
app-couldnt-cancel-signing-in = Impossibile annullare l’accesso

# The name of the global shortcut that opens or closes the Quick panel, in the desktop's own shortcut settings.
app-open-or-close-the-concierge-quick-panel = Apri o chiudi il pannello rapido di Concierge

# The name of the global shortcut that sends the copied text to Concierge (macOS), in the desktop's shortcut settings.
app-send-copied-text-to-concierge = Invia a Concierge il testo copiato

# The name of the global shortcut that sends the selected text to Concierge (Linux), in the desktop's shortcut settings.
app-send-selection-to-concierge = Invia a Concierge la selezione

# Why the daemon can't start: the app's code signature was refused. Shown in Settings after a lead-in.
app-bad-signature = macOS non accetta la firma di questa copia. Reinstalla Concierge

# A refusal from macOS's background-service manager. `said` is the system's description, `code` its error code to look up.
app-service-error = { $said } (errore SMAppService { $code })

# Why the daemon can't start from an app without its launch agent. Shown in Settings after a lead-in.
app-missing-part = manca un componente di questa copia di Concierge. Reinstallala

# Why the daemon doesn't start while the user has its launch agent turned off. `where` names the macOS settings page.
app-agent-turned-off = Concierge non può funzionare in background. Consentilo in { $where }

# Shown when a pasted picture can't be kept (Linux). The two names are environment variables and stay as written.
app-nowhere-for-pictures-linux = XDG_CACHE_HOME e HOME non sono impostate. Non è possibile salvare l’immagine incollata.

# Shown when a pasted picture can't be kept (macOS). HOME is an environment variable and stays as written.
app-nowhere-for-pictures-macos = HOME non è impostata. Non è possibile salvare l’immagine incollata.

# Shown when a picture can't be copied because the desktop has no clipboard Concierge can reach.
app-no-clipboard = Impossibile copiare l’immagine negli appunti. Il desktop non offre il controllo dati di Wayland né X11.

# What the Automation form says once a save went through.
app-saved = Salvato.

# What the Automation form says once Run now started a Run on this computer.
app-started-a-run-it-shows-under-runs = Esecuzione avviata. La trovi in «Esecuzioni».

# What the Automation form says once its trigger's secret was replaced.
app-made-a-new-secret-the-old-one = Nuovo segreto creato. Il precedente non è più valido.

# What the Automation editor says when there is nowhere to write the prompt file.
app-concierge-cant-find-your-cache-directory-so = Concierge non trova la cartella della cache e non può aprire il prompt nell’editor.

# The start of a failure notice: opening an Automation's prompt in the user's editor failed. A reason follows it.
app-couldnt-open-the-prompt-in-your-editor = Impossibile aprire il prompt nell’editor

# What the Automation editor says once it took in a save from the user's editor.
app-took-in-the-prompt-you-saved-in = Prompt caricato dall’editor. Seleziona «Salva» per conservarlo.

app-couldnt-read-the-prompt-you-saved = Impossibile leggere il prompt salvato nel tuo editor

# The notice when the composer's @ file search failed. `error` says why.
app-couldnt-look-for-files = Impossibile cercare i file. ({ $error })

# The start of a failure notice: sending the user's answer to a Computer use request failed. A reason follows it.
app-couldnt-send-your-answer = Impossibile inviare la risposta

# The start of a failure notice: stopping a Computer use session failed. A reason follows it.
app-couldnt-stop-computer-use = Impossibile interrompere l’uso del computer

# The start of a failure notice: starting a Computer use session failed. A reason follows it.
app-couldnt-start-computer-use = Impossibile avviare l’uso del computer

# What "Couldn't change ..." names when several Connectors were changed at once. Lowercase: it sits inside a sentence.
app-the-connectors = i connettori

# The notice when saving a Connector's setting failed. `subject` is the Connector's name, or "the Connectors"; `error` says why.
app-couldnt-change-connectors = Impossibile modificare { $subject }. Riprova. ({ $error })

# The notice when reading Ensemblr's Projects failed. `what` is the sentence saying it, `error` why.
# Same as English.
app-links-read-failed = { $what }. ({ $error })

# The folder chooser's confirm button (it attaches the chosen Folder).
app-attach = Allega

# What the UI says when the folder chooser can't open on Linux. The portal package names stay as written.
app-no-file-chooser-linux = Concierge non riesce ad aprire la finestra di selezione dei file. Installa un portale desktop XDG che la supporta, ad esempio xdg-desktop-portal-gtk o xdg-desktop-portal-kde.

# What the UI says when the folder chooser can't open on macOS.
app-no-file-chooser-macos = Concierge non riesce ad aprire la finestra di selezione dei file.

# What a picture's placeholder says when the daemon couldn't be asked about it.
app-couldnt-ask-for-it-it-shows-once = Impossibile richiederla. Apparirà quando Concierge tornerà disponibile.

# Why a picture isn't shown: it is outside the Task's Folders.
app-picture-its-outside-this-tasks-folders = Si trova fuori dalle cartelle di questa attività.

# Why a picture isn't shown: loading pictures from the web is off.
app-picture-pictures-from-the-web-are-off-in = Le immagini dal web sono disattivate nelle impostazioni.

# Why a picture isn't shown: its web address isn't https.
app-picture-its-address-isnt-secure-so-it-wasnt = L’immagine non è stata caricata perché il suo indirizzo non è sicuro.

# Why a picture isn't shown: the Task's Access level can't reach the web.
app-picture-this-tasks-access-level-doesnt-reach-the = Il livello di accesso di questa attività non consente di raggiungere il web.

# Why a picture isn't shown: the file doesn't exist.
app-picture-theres-no-such-file = Il file non esiste.

# Why a picture isn't shown: the file is over the size limit.
app-picture-its-larger-than-10-mb = Supera i 10 MB.

# Why a picture isn't shown: the file isn't an image.
app-picture-it-isnt-a-picture = Il file non è un’immagine.

# Why a picture isn't shown: the address didn't answer.
app-picture-couldnt-reach-it = Impossibile raggiungere l’immagine.

# Why a picture isn't shown: its address is on the local network, which answers can't reach.
app-picture-local-address = Si trova sulla rete locale del computer, che le risposte non possono raggiungere.

# What the dialog says when the Accounts pane was busy at its last step.
app-another-request-about-the-accounts-is-running = È in corso un’altra richiesta relativa agli account. Riprova tra poco.

# The notice when deleting a Memory file failed. `name` is the file's name, `error` why.
app-couldnt-delete-memory-file = Impossibile eliminare { $name }. Riprova. ({ $error })

# The start of a failure notice: changing the Task's model failed. A reason follows it.
app-couldnt-change-the-model = Impossibile cambiare il modello

# The start of a failure notice: changing the Task's thinking level failed. A reason follows it.
app-couldnt-change-the-thinking-level = Impossibile cambiare il livello di ragionamento

# The start of a failure notice: changing the Task's agent (Harness) failed. A reason follows it.
app-couldnt-change-the-agent-for-this-task = Impossibile cambiare l’agente di questa attività

# The start of a failure notice: changing which Account a Task syncs to failed. A reason follows it.
app-couldnt-change-where-this-task-syncs = Impossibile cambiare la destinazione di sincronizzazione dell’attività

# The start of a failure notice: changing the Task's Access level; `access` is the level's name failed. A reason follows it.
app-couldnt-change-access = Impossibile impostare il livello di accesso su { $access }

# The start of a failure notice: turning a Grant on for a Task failed. A reason follows it.
app-couldnt-switch-grant-on = Impossibile attivare { $grant }

# The start of a failure notice: turning a Grant off for a Task failed. A reason follows it.
app-couldnt-switch-grant-off = Impossibile disattivare { $grant }

# The open panel's button when Open with… asks which app to use.
app-open = Apri

# What the Share picker says when there is nothing to send.
app-theres-nothing-to-share = Non c’è niente da condividere.

# What the Share picker says when the shortcut found no selected text and the clipboard is empty.
app-no-text-is-selected-and-the-clipboard = Non hai selezionato testo e gli appunti sono vuoti.

# Notice when the AppImage couldn't install itself as the app started. { $reason } is the system's own error, in English.
app-couldnt-set-up-start-at-login = Concierge non è riuscito a configurarsi per l’avvio all’accesso. Per riprovare, esegui l’AppImage con --install in un terminale. ({ $reason })
