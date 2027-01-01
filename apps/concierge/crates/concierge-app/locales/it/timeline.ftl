## A Task's timeline: its status words, tool lines, Subagents, outputs and the Task view's header and controls.

# What a Subagent's card says when Claude gave it no description.
timeline-subagent-undescribed = Sottoagente
# How many Subagents are running, in words.
timeline-subagents-running = { $count ->
    [one] { $count } sottoagente in esecuzione
   *[other] { $count } sottoagenti in esecuzione
}

# The line under a file's name: what the Task did to it.
timeline-file-created = Creato
# The line under a file's name: what the Task did to it.
timeline-file-changed = Modificato
# The line under a file's name when the file isn't there any more.
timeline-file-missing = Mancante

# The heading of the Work files section. $count is how many files there are.
timeline-work-files-heading = File di lavoro ({ $count })

## The screen of a deleted Task.

# What the screen of a deleted Task says.
timeline-task-deleted = Questa attività è stata eliminata
# The button on that screen, which closes the Task; keep it short.
timeline-deleted-back = Indietro

## The Outputs panel and its toggle.

# The tooltip of the header icon that shows the Outputs panel.
timeline-outputs-show = Mostra output
# The tooltip of the header icon that hides the Outputs panel.
timeline-outputs-hide = Nascondi output
# The header icon's label while the panel is hidden. $count is how many Outputs there are.
timeline-outputs-toggle-count = Output { $count }
# The tooltip of an Output that lives on another Machine. $machine is its name, $path the file's path there.
timeline-output-on-machine-path = Su { $machine }: { $path }
# The line under the name of an Output that lives on another Machine. $machine is its name.
timeline-output-on-machine = Su { $machine }

## The Task view's timeline lines.

# The label of a printed command's output when the command has no name.
timeline-command-output = Output del comando
# A notice's link; keep it short.
timeline-open-network-settings = Apri impostazioni di rete
# A notice's link; keep it short.
timeline-open-connectors = Apri connettori
# A notice's link that picks a stopped turn up again; keep it short.
timeline-continue = Continua
# The heading when the user declined to answer questions. $agent is the agent's name, $count how many questions it asked.
timeline-declined-questions = { $count ->
    [one] Hai scelto di non rispondere alla domanda di { $agent }
   *[other] Hai scelto di non rispondere alle domande di { $agent }
}
# The word on an approval line the user allowed.
timeline-approval-allowed = Consentito
# The word on an approval line the user denied.
timeline-approval-denied = Negato
# The word on an approval line that was withdrawn before the user answered.
timeline-approval-withdrawn = Ritirato

## A Subagent's card, and a message that waits or was refused.

# What a Subagent's card says when it was stopped before it reported.
timeline-subagent-stopped = Si è interrotto prima di fornire un risultato.
# What a Subagent's card says while it has no result.
timeline-subagent-no-result = Nessun risultato per ora.
# What the card of a Subagent that Concierge started says until it writes or does anything.
timeline-subagent-starting = Avvio in corso…
# What a held message says it waits for. $machine is the Machine's name.
timeline-held-for-machine = In attesa che { $machine } finisca
# What a held message says when it waits for a Machine the Task didn't name.
timeline-held-other-machine = In attesa che l’altra macchina finisca
# What a message held for this Task's own turn says.
timeline-held-here = In attesa che l’attività si liberi
# What a refused message says. $reason is why the daemon refused it.
timeline-not-sent = Non inviato: { $reason }
# A refused message's button; keep it short.
timeline-retry = Riprova
# A refused message's button that sends it without the Folders this Machine hasn't mapped; keep it short.
timeline-send-without-it = Invia senza cartelle
# A refused message's button that puts it back in the message box; keep it short.
timeline-edit = Modifica
# The tooltip of that button.
timeline-edit-tip = Riportalo nel campo di composizione

## A failed turn.

# Under a failed turn: what to do next. Case: signing in helps.
timeline-failure-next-sign-in = Accedi, poi invia di nuovo il messaggio.
# Case: Pi, which is signed in from its own program. Keep pi and /login as they are.
timeline-failure-next-pi = Esegui pi in un terminale, digita /login e invia di nuovo il messaggio.
# Case: it failed on another Machine, where signing in has to happen. $agent is the agent's name.
timeline-failure-next-elsewhere = Accedi a { $agent } sulla macchina su cui è stato eseguito.
# Case: a rate limit or billing.
timeline-failure-next-plan = Controlla il piano e la fatturazione, poi continua.
# Case: the message itself was declined.
timeline-failure-next-change = Modifica il messaggio e invialo di nuovo.
# Case: sending the message again may work.
timeline-failure-next-again = Invia di nuovo il messaggio.
# Case: the provider blocked the account. Details is the toggle under this line.
timeline-failure-next-blocked = Il motivo indicato dal provider è in Dettagli. Invia di nuovo il messaggio quando il problema è risolto.
# Case: the provider is down.
timeline-failure-next-wait = Invia di nuovo il messaggio tra poco.
# Case: the account may not use the model.
timeline-failure-next-model = Scegli un altro modello, poi invia di nuovo il messaggio.
# Case: the conversation is too long.
timeline-failure-next-context = Accorcia il messaggio o inizia una nuova chat.
# Case: a limit, or the agent cancelled. Continue is the button under this line.
timeline-failure-next-continue = «Continua» riprende da dove si era fermato.

## The permission card's buttons.

# The permission card's note while the Task is held back. $held is the reason without its final full stop.
timeline-permission-held = { $held }. Rispondi alla fine della sessione.
# The permission card's button that denies the call; keep it short.
timeline-permission-deny = Nega
# The permission card's button that allows this one call, beside a lasting allow; keep it short.
timeline-permission-allow-once = Consenti una volta
# The permission card's button that allows the call; keep it short.
timeline-permission-allow = Consenti

## The Task view's menus, header and footer.

# A right-click menu's item that copies the selected text; keep it short.
timeline-menu-copy = Copia
# A right-click menu's item that selects all the text; keep it short.
timeline-menu-select-all = Seleziona tutto
# The tooltip of the button in the Task header that opens its Access level, Approval mode and Grants.
timeline-reach-tip = Livello di accesso, modalità di approvazione e autorizzazioni
# When an Approval mode stops to ask, in a few words; starts lowercase and follows the Access level's name.
timeline-approval-ask = chiede prima di agire
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-auto = chiede prima di eliminare definitivamente
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-never-ask = chiede solo per i connettori
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-ask-line = Chiede prima di agire
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-auto-line = Chiede prima di eliminare definitivamente
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-never-ask-line = Chiede solo per i connettori
# The error above the composer when the agent stopped. $agent is its name, $reason says why without a final full stop.
timeline-agent-stopped = { $agent } si è fermato: { $reason }. Il prossimo messaggio lo riavvierà.
# Who a Task was shared by when the name isn't known.
timeline-the-owner = Il proprietario
# The empty Task's invitation. $agent is the agent's name.
timeline-say-what-you-need = Scrivi ciò di cui hai bisogno. { $agent } si avvia al primo messaggio.
# The history's line when the Task's Approval mode changed. $mode is its name.
timeline-notice-approval-mode = Modalità di approvazione cambiata in { $mode }.
# The history's line when the Task's model changed. $model is its name.
timeline-notice-model = Modello cambiato in { $model }.
# The history's line when the Task's thinking level changed. $level is its name.
timeline-notice-thinking-level = Livello di ragionamento cambiato in { $level }.
# The history's line when the Task's Access level changed. $access is its name.
timeline-notice-access-level = Livello di accesso cambiato in { $access }.
# The history's line when a Folder was attached read and write. $path is the Folder's path.
timeline-notice-folder-attached = Cartella { $path } collegata.
# The history's line when a Folder was attached read only. $path is the Folder's path.
timeline-notice-folder-attached-read-only = Cartella { $path } collegata, sola lettura.
# The history's line when a Folder was made read only. $path is the Folder's path.
timeline-notice-folder-made-read-only = Cartella { $path } impostata in sola lettura.
# The history's line when a Folder was made read and write. $path is the Folder's path.
timeline-notice-folder-made-read-write = Cartella { $path } impostata in lettura e scrittura.
# The history's line when a Folder was detached. $path is the Folder's path.
timeline-notice-folder-detached = Cartella { $path } scollegata.
# The history's line when the Task was archived.
timeline-notice-archived = Archiviata.
# The history's line when the Task came back from the archive.
timeline-notice-unarchived = Ripristinata dall'archivio.
# The history's line when the user stopped a turn.
timeline-notice-stopped = Interrotto.
