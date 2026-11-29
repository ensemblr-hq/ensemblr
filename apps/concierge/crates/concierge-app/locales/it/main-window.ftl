## The main window: its sidebar, title bar, welcome screen, confirmations, notices, and the words the composer's meter and Harness-specific lines use.

# The composer's context meter, to a screen reader and in its tooltip. $percent is a whole number.
main-window-context-window-full = Finestra di contesto al { $percent }%
# The context panel once the window is mostly full. $harness is the Harness's name.
main-window-context-window-compacts = { $harness } comprime la conversazione quando la finestra di contesto si riempie.

# Above the composer when this Machine lacks the Task's Harness: the history reads, nothing can be sent. $harness is the Harness's name.
main-window-harness-missing = L’attività usa { $harness }, che non è installato su questo computer. Installa { $harness } per continuare qui.
# Under a Harness in a picker. $program is the command's name.
main-window-harness-pick-detail = Esegue il comando { $program } su questo computer.
# How the history names a Harness's own pick of a model or thinking level. $harness is the Harness's name.
main-window-harness-default = Predefinito di { $harness }
# The composer's placeholder. $agent is the agent's name.
main-window-harness-ask-anything = Chiedi qualcosa a { $agent }…
# The question card's note field. $agent is the agent's name.
main-window-harness-note-placeholder = Aggiungi una nota per { $agent }
# The welcome line. $agent is the agent's name.
main-window-harness-welcome-question = Su cosa deve lavorare { $agent }?
# The Connectors button's tooltip. $count is already worded, such as "2 Connectors"; $agent is the agent's name.
main-window-harness-connectors-tooltip = { $count } a disposizione di { $agent } in questa attività
# The Outputs panel's Work files heading tooltip. $agent is the agent's name.
main-window-harness-work-files-tooltip = File che { $agent } conserva per sé, come snapshot e log
# The tooltip of "Send without it" in the composer's strip. $agent is the agent's name.
main-window-harness-wont-reach-folder = { $agent } non potrà accedere alla cartella da questo messaggio
# The tooltip of "Send without it" under a message the daemon refused. $agent is the agent's name.
main-window-harness-wont-reach-unmapped = { $agent } non potrà accedere alle cartelle senza un percorso associato su questa macchina

## Notices about the daemon, Claude Code, the tray icon and the keyboard shortcut.

# The reason shown when nothing answers on the daemon's socket. $socket is its path.
main-window-status-nothing-answers = Nessuna risposta da { $socket }
# A notice's headline when the Mac has no menu-bar icon.
main-window-status-menu-bar-missing = Concierge non ha potuto aggiungere l’icona nella barra dei menu.
# A notice's headline when the desktop has no tray icon.
main-window-status-tray-missing = Concierge non ha potuto aggiungere l’icona nell’area di notifica.
# What a missing menu-bar icon means for closing the window, when the Dock icon brings the app back.
main-window-status-tray-mac-returns = Chiudendo la finestra, Concierge resta in esecuzione. Fai clic sull’icona nel Dock per riaprirla. Per uscire, usa il menu dell’icona.
# What a missing menu-bar icon means for closing the window, when nothing brings the app back.
main-window-status-tray-mac-quits = Se chiudi questa finestra, Concierge termina.
# What a missing tray icon means for closing the window on Linux, when the app can be started again.
main-window-status-tray-linux-returns = Chiudendo la finestra, Concierge resta in esecuzione. Avvia di nuovo Concierge per riaprirla. Per uscire, premi Ctrl+Q. Su GNOME, installa e attiva l’estensione AppIndicator per ottenere un’icona nell’area di notifica.
# What a missing tray icon means for closing the window on Linux, when nothing brings the app back.
main-window-status-tray-linux-quits = Se chiudi questa finestra, Concierge termina. Su GNOME, installa e attiva l’estensione AppIndicator, poi riavvia Concierge.
# What to do when the global shortcut couldn't be bound, on the Mac.
main-window-status-hotkey-mac = Puoi ancora aprire il pannello rapido dall’icona nella barra dei menu.
# What to do when the global shortcut couldn't be bound, on Linux. Keep the quoted command as it is.
main-window-status-hotkey-linux = Associa «concierge-app --quick-panel» a un tasto nelle impostazioni della tastiera del desktop.
# A notice's headline when the global keyboard shortcut couldn't be set up.
main-window-status-hotkey-failed = Concierge non ha potuto configurare la scorciatoia da tastiera.
# A notice's headline while the UI reaches the daemon for the first time.
main-window-status-connecting = Connessione…
# A notice's headline while the connection to the daemon is coming back.
main-window-status-reconnecting = Riconnessione…
# A notice's headline when the daemon isn't running.
main-window-status-not-running = Concierge non è in esecuzione in background.
# The notice's detail when the daemon isn't running. $reason says why.
main-window-status-not-running-detail = Seleziona «Riprova» o attendi: Concierge continua a riprovare. ({ $reason })
# A notice's headline when the daemon doesn't answer.
main-window-status-not-responding = Concierge non risponde.
# The notice's detail when the daemon doesn't answer. $reason says why.
main-window-status-not-responding-detail = Riavvia il servizio. Le attività in corso si fermano e riprendono al prossimo messaggio. ({ $reason })
# A notice's headline when the daemon can't be reached for another reason.
main-window-status-cant-reach = Impossibile contattare Concierge in background.
# A notice's headline when the check couldn't tell whether Claude Code is signed in.
main-window-status-claude-unknown = Concierge non ha potuto verificare l’accesso a Claude Code.
# A notice's headline when the installed Claude Code is too old and its version is unknown. $oldest is a version number.
main-window-status-claude-old = Questa versione di Claude Code è precedente a { $oldest }, la versione minima supportata da Concierge.
# A notice's headline when the installed Claude Code is too old. $version and $oldest are version numbers.
main-window-status-claude-old-version = Claude Code { $version } è precedente a { $oldest }, la versione minima supportata da Concierge.
# The notice's detail for an old Claude Code. Keep the quoted command as it is.
main-window-status-claude-update = Aggiorna con «claude update» o con il metodo usato per installarlo, poi ripeti la verifica.
# A notice's headline when a Harness's check couldn't tell whether it is ready. $harness is its name.
main-window-status-harness-unknown = Concierge non ha potuto verificare se { $harness } è pronto.
# A notice's headline when the daemon couldn't be asked about Claude Code.
main-window-status-claude-check-failed = Impossibile verificare Claude Code.

## The line under the Task header while changes wait for the turn at work to end.

# A waiting change, the first or a later one of the line below. $first is "yes" for the line's start, which takes a capital in English. $project is the Project's name.
main-window-waiting-moves = { $first ->
        [yes] Passa a { $project }
       *[no] passa a { $project }
    }
# A waiting change when the Project's name isn't known yet. $first is "yes" for the line's start.
main-window-waiting-moves-unnamed = { $first ->
        [yes] Passa al nuovo progetto
       *[no] passa al nuovo progetto
    }
# A waiting change. $first is "yes" for the line's start. $level is an Access level's name.
main-window-waiting-access-level = { $first ->
        [yes] Passa a { $level }
       *[no] passa a { $level }
    }
# A waiting change. $first is "yes" for the line's start. $grant is a Grant's name.
main-window-waiting-grant = { $first ->
        [yes] Attiva { $grant }
       *[no] attiva { $grant }
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-connectors = { $first ->
        [yes] Applica le nuove impostazioni dei connettori
       *[no] applica le nuove impostazioni dei connettori
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-writable = { $first ->
        [yes] Consente lettura e scrittura in una cartella
       *[no] consente lettura e scrittura in una cartella
    }
# Adds one more waiting change to the earlier ones of the line. $rest is what came before, $next the change.
# Same as English.
main-window-waiting-comma = { $rest }, { $next }
# Joins the waiting changes. $rest is the earlier ones, already joined, $last the final one.
main-window-waiting-and = { $rest } e { $last }
# The line under the Task header. $changes lists what waits, as "Moves into Taxes and switches to Full access".
main-window-waiting-line = { $changes } al termine di questo turno.

# What the sidebar calls a Task that has no title yet.
main-window-untitled-task = Nuova attività

## The Task rows: what a turn did and what the Task is doing now.

# What a turn did to its files, when it only changed some. $count is how many.
main-window-tally-changed = { $count ->
    [one] { $count } file modificato
   *[other] { $count } file modificati
}
# What a turn did to its files, when it only created some. $count is how many.
main-window-tally-created = { $count ->
    [one] { $count } file creato
   *[other] { $count } file creati
}
# What a turn did to its files, when it created some and changed others.
main-window-tally-created-changed = { $created ->
    [one] { $created } file creato
   *[other] { $created } file creati
}, { $changed ->
    [one] { $changed } modificato
   *[other] { $changed } modificati
}
# What the Task is doing, in a word: its message is on its way.
main-window-activity-sending = Invio
# What the Task is doing, in a phrase: it asked a question.
main-window-activity-waiting = In attesa della tua risposta
# What the Task is doing, in a word: the agent is writing its answer.
main-window-activity-writing = Scrittura
# What the Task is doing when several tools run at once. $count is how many.
main-window-activity-running-tools = { $count ->
    [one] Esecuzione di { $count } strumento
   *[other] Esecuzione di { $count } strumenti
}
# What the Task is doing, in a word: the agent is thinking.
main-window-activity-thinking = Ragionamento
# The name a failure gives a tool call whose tool has no name.
main-window-failed-last-tool = Ultima chiamata a uno strumento
# What a failed turn says. $name is the tool's name.
main-window-tool-failed = { $name } non è riuscito
# What a failed turn says, with the reason. $name is the tool's name, $why the first line of its output.
main-window-tool-failed-why = { $name } non è riuscito: { $why }

## The settings list's groups and sections.

# A heading over a group of settings sections.
# Same as English.
main-window-group-app = App
# A heading over a group of settings sections.
main-window-group-tasks = Attività
# A heading over a group of settings sections.
main-window-group-you = Tu
# A heading over a group of settings sections.
main-window-group-help = Aiuto
# A settings section's name in the list; keep it short.
main-window-section-general = Generali
# A settings section's name in the list; keep it short.
main-window-section-hotkeys = Scorciatoie
# A settings section's name in the list; keep it short.
main-window-section-defaults = Predefiniti delle attività
# A settings section's name in the list; keep it short.
# Same as English.
main-window-section-account = Account
# A settings section's name in the list; keep it short.
main-window-section-connectors = Connettori
# A settings section's name in the list; keep it short.
# Same as English.
main-window-section-ensemblr = Ensemblr Bridge
# A settings section's name in the list; keep it short.
main-window-section-skills = Competenze
# A settings section's name in the list; keep it short.
main-window-section-network = Rete
# A settings section's name in the list; keep it short.
main-window-section-storage = Attività e archiviazione
# A settings section's name in the list; keep it short.
main-window-section-diagnostics = Diagnostica
# A settings section's name in the list; keep it short.
main-window-section-about = Informazioni

## The sidebar's foot and the notice banner.

# A Task mark's tooltip while it works.
main-window-mark-working = Al lavoro
# A Task mark's tooltip while it waits for the user.
main-window-mark-needs-you = Richiede attenzione
# A Task mark's tooltip when its last turn failed.
main-window-mark-failed = Non riuscito
# At the foot of the sidebar while the connection to the daemon comes back; keep it short.
main-window-problem-reconnecting = Riconnessione…
# At the foot of the sidebar when the daemon isn't running; keep it short.
main-window-problem-not-running = Concierge non è in esecuzione
# At the foot of the sidebar when the daemon doesn't answer; keep it short.
main-window-problem-not-responding = Concierge non risponde
# At the foot of the sidebar when the daemon can't be reached; keep it short.
main-window-problem-cant-reach = Impossibile raggiungere Concierge
# The Settings button's tooltip. $keys is its keyboard shortcut.
main-window-settings-tip = Impostazioni ({ $keys })
# The tooltip of a notice's close button.
main-window-dismiss = Ignora
# A notice's button; keep it short.
main-window-remedy-try-again = Riprova
# A notice's button; keep it short.
main-window-remedy-check-again = Verifica di nuovo
# A notice's button; keep it short.
main-window-remedy-got-it = Capito
# A notice's button; keep it short.
main-window-remedy-restart-when-idle = Riavvia a fine attività
# A notice's button; keep it short.
main-window-remedy-restart-now = Riavvia ora
# A notice's button; keep it short.
main-window-remedy-cancel = Annulla
# A notice's button; keep it short.
main-window-remedy-restart-service = Riavvia servizio

# A Task mark's label while it waits for the user's answer to a question.
main-window-mark-needs-your-answer = Richiede una risposta
# What a Task says while another Machine is at work on a message from another Account. $by is that Account, $machine the Machine.
main-window-elsewhere-working-on = Elaborazione del messaggio di { $by } su { $machine }
# What a Task says while another Machine is at work on it. $machine is the Machine's name.
main-window-elsewhere-at-work = Al lavoro su { $machine }
# The note under a long tool text that was cut. $count is how many characters are not shown.
main-window-more-characters = { $count ->
    [one] … { $count } altro carattere
   *[other] … altri { $count } caratteri
}

## The sidebar's Automations and the row menus shared by Automations, Projects and Tasks.

# The question when the user leaves the Automation editor with unsaved edits.
main-window-automation-discard-question = Salvare le modifiche all’automazione?
# A button in that question; keep it short.
main-window-automation-keep-editing = Continua a modificare
# A button in that question; keep it short.
main-window-automation-discard = Scarta
# A button in that question; keep it short.
main-window-automation-save = Salva
# The sidebar's placeholder when there are no Automations.
main-window-automations-none = Nessuna automazione
# The sidebar section's heading over the Automations.
main-window-automations-heading = Automazioni
# The sidebar row that starts a new Automation.
main-window-new-automation = Nuova automazione
# A row menu's item that renames the row.
main-window-rename = Rinomina
# A row menu's item that turns an Automation's Trigger off.
main-window-automation-disable = Disattiva
# A row menu's item that turns an Automation's Trigger on.
main-window-automation-enable = Attiva
# A row menu's item that opens the dialog moving a thing to another Account.
main-window-move-to-account = Sposta in un altro account…
# A row menu's item that deletes the row; the question follows.
main-window-delete = Elimina…
# A row menu's submenu that moves a thing into a Project.
main-window-move-to-project = Sposta nel progetto
# The submenu's item that takes a thing out of any Project.
main-window-no-project = Nessun progetto

## The title bar's buttons.

# The tooltip of the title bar's button while the sidebar is shown.
main-window-title-hide-sidebar = Nascondi barra laterale
# The tooltip of the title bar's button while the sidebar is hidden.
main-window-title-show-sidebar = Mostra barra laterale
# The tooltip of the window's minimize button.
main-window-title-minimize = Riduci a icona
# The tooltip of the window's restore button.
main-window-title-restore = Ripristina
# The tooltip of the window's maximize button.
main-window-title-maximize = Ingrandisci
# The tooltip of the window's close button.
main-window-title-close = Chiudi

## The sidebar's Projects.

# The label of the dialog button that confirms a deletion; keep it short.
main-window-confirm-delete = Elimina
# The placeholder of the box a new Project is named in.
main-window-project-name-placeholder = Assegna un nome al progetto
# The sidebar's placeholder when there are no Projects.
main-window-projects-none = Nessun progetto
# The sidebar section's heading over the Projects.
main-window-projects-heading = Progetti
# The tooltip of the button that starts a new Project.
main-window-project-new-tip = Nuovo progetto
# The tooltip of the line under the naming box, which moves the new Project to the next Account. $account is that Account's name.
main-window-project-account-tip = Fai clic per { $account }
# The tooltip of a Project row's button that starts a Task in it.
main-window-project-new-task-tip = Nuova attività nel progetto
# The tooltip of a Project row's menu button.
main-window-project-actions = Azioni del progetto
# The tooltip of a folded Project's chevron.
main-window-project-show-tasks = Mostra le attività
# The tooltip of an open Project's chevron.
main-window-project-fold-tasks = Comprimi le attività
# A Project menu's item that opens the Project.
main-window-project-open = Apri progetto
# A Project menu's item that opens the Project's Connectors.
main-window-project-connectors = Connettori…
# A Project menu's item that opens the Project's Instructions.
main-window-project-instructions = Istruzioni
# A Project menu's item that attaches a Folder.
main-window-project-attach-folder = Allega cartella
# A Project menu's item that attaches a Folder the agent can only read.
main-window-project-attach-folder-read-only = Allega cartella in sola lettura
# A Project menu's item that asks where the Project goes.
main-window-project-move-to = Sposta in…
# A Project row's tooltip when it has no Folders. $name is the Project's name; the name goes on the first line.
main-window-project-tooltip-no-folders = { $name }
    Nessuna cartella
# The tooltip of the arrow beside New Chat.
main-window-new-menu-tip = Altri modi per iniziare
# An item of the menu beside New Chat.
main-window-new-cowork-task = Nuova attività collaborativa
# An item of the menu beside New Chat.
main-window-new-project = Nuovo progetto

## The sidebar's Tasks.

# The sidebar section's heading over the pinned Tasks.
main-window-tasks-pinned = Fissate
# The sidebar's placeholder when there are no Tasks.
main-window-tasks-none = Le tue attività compaiono qui
# The sidebar section's heading over the Tasks.
main-window-tasks-heading = Attività
# A Task menu's item that unpins the Task.
main-window-task-unpin = Non fissare
# A Task menu's item that pins the Task.
main-window-task-pin = Fissa
# A Task menu's item that opens its Project's directory in the file manager.
main-window-task-open-project-directory = Apri cartella del progetto
# The Move to Project submenu's disabled item when there are no Projects.
main-window-task-no-projects = Nessun progetto
# The Move to Project submenu's item that takes the Task out of its Project.
main-window-task-remove-from-project = Rimuovi dal progetto
# The question before deleting a Task. $title is the Task's title.
main-window-task-delete-question = Eliminare «{ $title }»?

## The Setup screen and the welcome screen.

# The Setup screen's title.
main-window-setup-title = Configura Concierge
# The Setup screen's first paragraph.
main-window-setup-intro = Concierge richiede Claude Code, Codex o Pi installato su questo computer e connesso a un account. Configura Claude Code o Codex qui sotto.
# What the Setup screen says while the daemon restarts to use a Harness it found. $harness is the Harness's name.
main-window-setup-restarting = { $harness } rilevato. Concierge sta riavviando il servizio in background per usarlo…
# The line beside the Pi documentation button.
main-window-setup-pi-works = Puoi usare anche Pi. Segui la sua documentazione per configurarlo.
# The button that opens Pi's documentation.
main-window-setup-pi-docs = Documentazione di Pi
# The Setup screen's button that checks the Harnesses again; keep it short.
main-window-setup-check-again = Verifica di nuovo
# The welcome screen's hint under the question.
main-window-welcome-hint = Avvia una chat, lavora in una cartella o riprendi un’attività dalla barra laterale.
# The welcome screen's button that starts a Chat; keep it short.
main-window-welcome-new-chat = Nuova chat
# The welcome screen's button that starts a Cowork task; keep it short.
main-window-welcome-new-cowork = Nuova attività collaborativa
# The title of the pane shown while nothing answers for the daemon.
main-window-offline-title = Concierge non riesce a connettersi al servizio in background
# The line under that title.
main-window-offline-detail = Le chat, le attività e le automazioni ricompariranno non appena il servizio risponderà. Concierge continua a tentare la connessione.
# The pane's button that reaches for the daemon again; keep it short.
main-window-offline-try-again = Riprova

## The sidebar's search.

# The placeholder of the sidebar's search box.
main-window-search-placeholder = Cerca in tutte le attività
# The sidebar section's heading over the search hits.
main-window-search-results = Risultati della ricerca
# The sidebar's placeholder when a search matches nothing.
main-window-search-no-match = Nessuna corrispondenza
# The sidebar's placeholder in an Account group with nothing in it.
main-window-nothing-here = Ancora vuoto
# The tooltip over an Account's heading when the Account syncs. $name is the Account's name, $host the server it syncs through.
main-window-account-syncs-through = { $name }
    Sincronizzazione tramite { $host }

# The line under the new Project's naming box. $account is the Account it will go in.
# Same as English.
main-window-project-in-account = In { $account }

## Notices about an app and a background service of different versions.

# The notice's title when the background service is newer than the app.
main-window-skew-newer-title = Chiudi e riapri Concierge per aggiornarlo.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-newer-detail = La versione dell’app è { $app } e quella del servizio in background è { $daemon }.
# The notice's title when the app was updated under a running background service.
main-window-skew-older-title = Concierge è stato aggiornato. Riavvia il servizio in background per completare l’aggiornamento.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-older-detail = La versione dell’app è { $app }, mentre il servizio esegue ancora la { $daemon }. «Riavvia a fine attività» attende le attività in corso. «Riavvia ora» le interrompe; riprendono al tuo prossimo messaggio.
# The notice's title while the app asks the service to restart.
main-window-skew-asking = Richiesta di riavvio del servizio in background…
# Under the waiting title: when the restart happens.
main-window-skew-waiting-detail = Il servizio si riavvierà appena terminano.
# The notice's title while the service restarts.
main-window-skew-restarting = Riavvio del servizio in background…
# The notice's title when the service couldn't be asked to restart.
main-window-skew-failed = Concierge non ha potuto chiedere al servizio in background di riavviarsi.
# The notice's title while the restart waits for working Tasks. $busy is how many.
main-window-skew-waiting-title = { $busy ->
        [one] Riavvio al termine di 1 attività…
       *[other] Riavvio al termine di { $busy } attività…
    }
# The notice's title when the app is older than a service that speaks another protocol.
main-window-skew-incompatible-newer-title = Aggiorna Concierge per continuare.
# Under that title. $app and $daemon are the two protocol versions.
main-window-skew-incompatible-newer-detail = Riaprilo dopo l’aggiornamento. L’app è meno recente del servizio in background ({ $app } e { $daemon }).
# The notice's title when the service speaks an older protocol than the app.
main-window-skew-incompatible-older-title = Riavvia il servizio per completare l’aggiornamento.
# Under that title.
main-window-skew-incompatible-older-detail = Le attività in corso si fermano e riprendono al tuo prossimo messaggio.
# The notice's title when the protocol versions are equal but the service refuses.
main-window-skew-incompatible-equal-title = Riavvia Concierge per allineare le versioni.

# The header's menu entry for the Task's own scratch folder.
main-window-place-scratch = Bozze
# The header's menu entry for the Project's own folder.
main-window-place-project-directory = Cartella del progetto
