## The composer: its buttons, popups, strips, the model picker's words, and the dialogs that move things between Accounts.

# The composer button that opens the file chooser. Tooltip.
composer-attach-files = Allega file
# The Remove button on an Attachment chip. Tooltip.
composer-attachment-remove = Rimuovi allegato
# The composer's Stop button, while a turn runs. Tooltip and accessibility label.
composer-stop = Interrompi
# The composer's Send button. Accessibility label; the tooltip is the send key.
composer-send = Invia

# What the empty field says: $agent is the Harness's agent name, such as Claude. Keep it on one line.
composer-placeholder = Chiedi a { $agent } quello che vuoi. Digita / per i comandi o @ per i file.

# Shown when a directory is dropped on the composer.
composer-attachments-no-folders = Una cartella non può essere inviata con un messaggio. Allegala all’attività con il + sotto il riquadro di scrittura.

# Shown when a directory is dropped on the Quick panel, which has no button that attaches a Folder.
composer-attachments-no-folders-quick = Una cartella non può essere inviata con un messaggio. Apri un’attività nella finestra principale e allegala lì.

# Shown when more files are added than a message takes. $max is the limit.
composer-attachments-too-many = Puoi aggiungere al massimo { $max } allegati per messaggio.

## The "/" and "@" popups.

# The tag on a slash command that only works in Claude Code's terminal; keep it short.
composer-popup-terminal-only = Solo terminale
# The file popup, while the first search runs.
composer-popup-searching = Ricerca dei file…
# The file popup, when nothing matched.
composer-popup-no-files = Nessun file
# What the "@" popup calls where a file was found; keep it short.
composer-place-folder = Cartella
composer-place-project = Progetto
composer-place-scratch = Bozze
# Same as English.
composer-place-output = Output
composer-place-home = Cartella personale

## The model picker.

# What the model picker says for a model or thinking level left to the Harness when it can't name it.
composer-model-default = Predefinito
# The model button's tooltip before the Harness has started and listed its models. $agent is the Harness's agent name.
composer-model-tip-empty = I modelli compaiono dopo l’avvio di { $agent }
# The model button's tooltip once models are listed.
composer-model-tip = Modello e livello di ragionamento dell’attività a partire dal prossimo messaggio
# The picker's empty state. $agent is the Harness's agent name.
composer-model-empty = I modelli compaiono dopo l’avvio di { $agent }.
# Why another Harness's models can't be picked once the Task has sent. $harness is the Harness's name.
composer-model-held = Avvia una nuova attività per usare { $harness }
# The picker's footer menu heading for the Task's Access level.
composer-footer-access = Livello di accesso
# The picker's footer menu heading for the Task's Approval mode.
composer-footer-approval = Modalità di approvazione

## The context window meter.

# The meter popover's title.
composer-context-title = Finestra di contesto
# How much of the context window is used. $percent is a whole number.
composer-context-used = { $percent }% in uso

## The Folders this Machine hasn't mapped, above the composer.

# What the strip says when the daemon refused a message for Folders it can't name here.
composer-unmapped-refused = Una cartella non è su questa macchina.
# The strip's button that sends the message anyway, when one Folder is unmapped.
composer-unmapped-send-without-one = Invia senza cartella
# The same button when several Folders are unmapped.
composer-unmapped-send-without-many = Invia senza cartelle
# The button that asks for the directory a Folder is in here, when several Folders are listed. $name is the Folder's name.
composer-unmapped-map-named = Associa { $name }…
# The same button when one Folder is listed.
composer-unmapped-map = Associa percorso…
# That button's tooltip for a Folder attached on another Machine. $machine is that Machine's name, $path where it sits.
composer-unmapped-attached-on = Allegata su { $machine } come { $path }

## The voice button's status line.

# A failed dictation's button that tries again.
composer-voice-retry = Riprova
# A failed dictation's button that downloads the speech model again.
composer-voice-redownload = Scarica di nuovo

## The Ensemblr Bridge strip.

# The button that opens Settings' Ensemblr Bridge section; keep it short.
composer-bridge-defaults = Predefiniti…
# That button's tooltip.
composer-bridge-defaults-tip = Apri la sezione «Ensemblr Bridge» nelle impostazioni

## Where a Task syncs: the Account chip and its menu, and the sign-out and move dialogs.

# The line under This Machine only in a picker.
composer-placement-this-machine-detail = Rimane su questa macchina. Non viene inviato a un server di sincronizzazione.
# What a group, a picker or a mark calls a thing whose Account this Machine has left.
composer-placement-unknown-account = Un altro account
# The composer's Account chip tooltip, after the Account's name and detail.
composer-placement-chip-tooltip = Dove si sincronizza questa attività. Scegli prima dell’invio.
# The name of the place for things that never sync.
composer-placement-this-machine-only = Solo su questa macchina
# The line under an Account this Machine has left, in a picker.
composer-placement-account-gone = Questa macchina non è più connessa a quell’account.
# The line under an Account that has an Alias. $email is its address, $host its server.
composer-placement-detail-alias = { $email } su { $host }
# The line under an Account in a picker. $host is its server.
composer-placement-detail-syncs = Sincronizzazione tramite { $host }

# A count in the sign-out line.
composer-placement-count-project = { $count ->
    [one] 1 progetto
   *[other] { $count } progetti
}
composer-placement-count-task = { $count ->
    [one] 1 attività
   *[other] { $count } attività
}
composer-placement-count-automation = { $count ->
    [one] 1 automazione
   *[other] { $count } automazioni
}
composer-placement-count-skill = { $count ->
    [one] 1 competenza
   *[other] { $count } competenze
}
# Joins the counts in the sign-out line. $rest is the earlier counts, already separated by commas.
composer-placement-list-end = { $rest } e { $last }

# The sign-out dialog's line when nothing of the Account is here.
composer-placement-leaving-none = Questa macchina non contiene dati dell’account.
# What signing out removes. $list is the counts, such as "2 Projects and 1 Task". The Sync server keeps them.
composer-placement-leaving-kept = Verranno rimossi da questa macchina: { $list }. Il server di sincronizzazione li conserva. Per ripristinarli, accedi di nuovo con la chiave di recupero.
# The same when a Project is among them.
composer-placement-leaving-kept-projects = Verranno rimossi da questa macchina: { $list }. Il server di sincronizzazione li conserva. Per ripristinarli, accedi di nuovo con la chiave di recupero. I progetti portano con sé attività, memoria e automazioni.
# What signing out removes when this is the Account's last Machine, so the server keeps nothing.
composer-placement-leaving-last = Verranno rimossi da questa macchina: { $list }.
# The same when a Project is among them.
composer-placement-leaving-last-projects = Verranno rimossi da questa macchina: { $list }. I progetti portano con sé attività, memoria e automazioni.

# The warning when this Machine is the Account's last.
composer-placement-last-machine = Questa è l’ultima macchina dell’account. Se esci, il server di sincronizzazione eliminerà l’account e tutti i suoi dati. L’operazione è irreversibile.
# The warning when the server's list of Machines hasn't been read.
composer-placement-last-machine-maybe = Questa potrebbe essere l’ultima macchina dell’account. Il server di sincronizzazione non ha fornito l’elenco delle macchine. Se è l’ultima ed esci, il server eliminerà l’account e tutti i suoi dati. L’operazione è irreversibile.
# The sign-out dialog's title. $account is the Account's address.
composer-placement-sign-out-question = Uscire da { $account }?
# The sign-out dialog's title once the sign-out failed.
composer-placement-sign-out-failed = Impossibile uscire da { $account }
# The sign-out dialog's checkbox, followed by a picker of where to move things.
composer-placement-move-first = Spostali prima in
# The sign-out dialog's body while it counts what leaves.
composer-placement-counting = Conteggio dei dati da rimuovere da questa macchina…
# The sign-out dialog's button while things move. $done is the one being moved, $total how many.
composer-placement-signing-progress = Spostamento di { $done } su { $total }…
# The sign-out dialog's button while it signs out.
composer-placement-signing-out = Disconnessione…
# The sign-out dialog's button when this is the Account's last Machine.
composer-placement-sign-out-delete = Esci ed elimina l’account
# The sign-out dialog's button.
composer-placement-sign-out = Esci

# The move dialog's line for a Project: what moves with it. Nothing is removed from a server.
composer-placement-move-project = Attività, istruzioni, memoria e automazioni vengono spostate con il progetto.
# The same for a Project that syncs through $host, whose first copy is removed.
composer-placement-move-project-removed = Attività, istruzioni, memoria e automazioni vengono spostate con il progetto. Il progetto verrà eliminato definitivamente da { $host }.
# The move dialog's line for an Automation.
composer-placement-move-automation = Le esecuzioni vengono spostate con l’automazione.
# The same for an Automation that syncs through $host.
composer-placement-move-automation-removed = Le esecuzioni vengono spostate con l’automazione. L’automazione verrà eliminata definitivamente da { $host }.
# The move dialog's line for a Task or a Skill that syncs through $host.
composer-placement-move-removed = Verrà eliminato definitivamente da { $host }.
# The move dialog's title. $name is the thing's name.
composer-placement-move-question = Sposta «{ $name }»
# The move dialog's title once the move failed.
composer-placement-move-failed = Impossibile spostare «{ $name }»
# The move dialog's label before the picker of where to move to.
composer-placement-move-to = Sposta in
# The move dialog's button while it moves.
composer-placement-moving = Spostamento…
# The move dialog's button after a refusal.
composer-placement-move-retry = Riprova
# The move dialog's button.
composer-placement-move = Sposta

# The strip above the composer for a message that takes files from another Account's things to the Task's server. $count is the number of files, $from picks the source (machine, others or account), $name is the Account's name, $host the server.
composer-placement-reach = Questo messaggio porta su { $host } { $count ->
    [one] un file
   *[other] { $count } file
} { $from ->
    [machine] { $count ->
        [one] conservato
       *[other] conservati
    } solo su questa macchina
    [others] di altri account
   *[account] di { $name }
}.

## The Quick panel, the file right-click menu and the daemon start notices.

# Quick panel, Account picker button tooltip. $account is the Account the next click moves to.
composer-quick-account-tip = Dove si sincronizza questa chat. Fai clic per { $account }.

# Quick panel, line under the box while no Harness is set up.
composer-quick-setup-missing = Concierge non è ancora configurato.

# Quick panel, button beside that line; opens Concierge's Setup screen. Keep it short.
composer-quick-setup-open = Apri Concierge

# Quick panel, button that moves the Chat to the Main window. Keep it short.
composer-quick-pop-out = Apri in Concierge

# Quick panel, the agent's name before the daemon names a Harness; the subject of the sentences below.
composer-quick-agent-generic = L’agente

# Quick panel, working line while the agent has not answered yet. $agent is its name.
composer-quick-thinking = { $agent } sta ragionando…

# Quick panel, card title when the Chat waits for a permission. $agent is its name.
composer-quick-permission-title = { $agent } ha bisogno di un’autorizzazione per proseguire

# Quick panel, the card's explanation.
composer-quick-permission-why = Rispondi nella finestra principale.

# Quick panel, the card's button; opens the permission in the Main window.
composer-quick-permission-review = Rivedi l’autorizzazione

# File menu, item that opens the file.
composer-menu-open = Apri

# File menu, item that shows the file in the file manager.
composer-menu-show-in-folder = Mostra nella cartella

# File menu, item that asks which app opens the file.
composer-menu-open-with = Apri con…

# File menu, item that puts the file's path on the clipboard.
composer-menu-copy-path = Copia percorso

# File menu, item that puts the picture on the clipboard.
composer-menu-copy-image = Copia immagine

# File menu, item that makes a SKILL.md a new Skill.
composer-menu-add-to-skills = Aggiungi alle competenze…

# File menu, greyed-out line when the file is gone.
composer-menu-missing = Il file non è più sul disco

# Error notice when copying a picture fails. $reason is the system's reason.
composer-menu-copy-image-failed = Impossibile copiare l’immagine. Riprova. ({ $reason })

# Settings note under Restart on macOS: what restarting goes through.
composer-parts-service-restarts-launchd = Riavvia l’agente launchd del demone.

# Settings note under Restart on Linux: what restarting goes through.
composer-parts-service-restarts-systemd = Riavvia l’unità utente systemd del demone.

# Notice title when the app could not start the daemon.
composer-parts-service-failed-title = Impossibile avviare Concierge in background.

# Notice detail. $reason is why it failed.
composer-parts-service-failed-detail = Seleziona «Riprova» o attendi: Concierge continua a riprovare. ({ $reason })

# Notice title when the daemon starts but keeps stopping.
composer-parts-service-stopping-title = Concierge continua a interrompersi in background.

# Notice detail. $log says where to look: a file path on macOS, a command on Linux.
composer-parts-service-stopping-detail = Seleziona «Riprova». Se continua a interrompersi, il log potrebbe indicarne il motivo: { $log }.

# Notice title while the app starts the daemon.
composer-parts-service-starting = Avvio di Concierge…

# Shown in the history when Edit can't put a message back. $held is how many Attachments the message box holds, $most how many a message takes.
composer-too-many-attachments = Il campo di composizione contiene { $held } allegati. Un messaggio ne ammette al massimo { $most }. Rimuovine alcuni, poi scegli di nuovo «Modifica».
