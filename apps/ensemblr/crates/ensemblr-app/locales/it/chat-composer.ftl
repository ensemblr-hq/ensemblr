## The composer: placeholders, the send key hint, the tray, the queue, the popups, the model picker and the context gauge.

# The empty field, in a draft tab and a Session's alike.
# $forge is github, gitlab or other; the field names the Project's own request kind.
chat-composer-placeholder = { $forge ->
    [github] Scrivi all’agente. @ per file o chat, # per issue o pull request, / per i comandi, ! per una shell
    [gitlab] Scrivi all’agente. @ per file o chat, # per issue o richieste di merge, / per i comandi, ! per una shell
   *[other] Scrivi all’agente. @ per file o chat, # per issue, pull request o richieste di merge, / per i comandi, ! per una shell
}

# The line in the box while the draft is a `!` shell command.
chat-composer-shell-cue = Si apre un nuovo terminale nel dock. L’agente ne segue l’esecuzione.

# Send's tooltip while the draft is a `!` shell command.
chat-composer-run-in-dock = Esegui nel dock

# Send with a `!` and no command after it.
chat-composer-shell-empty = Scrivi un comando dopo ! e invialo.

# The composer's accessible name.
chat-composer-field = Messaggio

# The Send button.
chat-composer-send = Invia

# The Stop button.
chat-composer-stop = Ferma

# Stop's tooltip.
chat-composer-stop-tooltip = Ferma il turno

# The attach button's tooltip.
chat-composer-attach = Allega file

# A tray item's remove button.
chat-composer-remove = Rimuovi

# An attachment chip's tooltip while the daemon stores it.
chat-composer-still-attaching = Si apre dopo il caricamento dell’allegato

# The opened tray's way back to two rows.
chat-composer-fewer-attachments = Mostra meno

# The tooltip on the problem strip's close button.
chat-composer-dismiss = Ignora

# A token's mark while the daemon stores it.
chat-composer-storing = Caricamento allegati…

# The `#` popup with neither Linear nor GitHub to ask.
chat-composer-no-tracker = Nessun tracker di issue collegato

# The `#` popup when no issue or pull request matches.
chat-composer-no-issues = Nessuna issue, pull request o richiesta di merge corrispondente

# The `#` popup while the daemon looks for issues and pull requests.
chat-composer-listing-issues = Ricerca di issue, pull request e richieste di merge…

# The `/` popup when what was typed matches none.
chat-composer-no-commands = Nessun comando con / corrispondente

# The `/` popup when the agent listed none to match.
chat-composer-none-listed = L’agente non ha fornito comandi con /

# The `/` popup while the daemon looks up the agent's commands.
chat-composer-listing-commands = Ricerca dei comandi con /…

# The `@` popup with nothing to list.
chat-composer-no-files = Nessun file corrispondente

# The `@` popup when the search failed.
chat-composer-search-failed = Impossibile cercare nei file

# The `@` popup while the index is still being built and nothing matched yet.
chat-composer-indexing-none = Indicizzazione in corso. Ancora nessuna corrispondenza

# The `@` popup while the index is still being built.
chat-composer-indexing = Indicizzazione in corso. Potrebbero esserci altri risultati

# The `@` popup past the index's cap.
chat-composer-capped = Il worktree è indicizzato solo in parte

# Why something couldn't go to the daemon.
chat-composer-not-connected = Demone disconnesso. Il messaggio non è partito.

# Send while an attachment is still on its way.
chat-composer-still-storing = Attendi il caricamento degli allegati, poi invia.

# A file on this computer that couldn't be read to send to another one.
chat-composer-unreadable = Impossibile leggere il file per inviarlo.

# A folder dropped on a chat whose Workspace is on another computer.
chat-composer-folder-remote = Non puoi allegare una cartella di questo computer a uno spazio di lavoro su un altro computer. Allega i file o scegli una cartella su quel computer.

# A pasted picture that couldn't be kept.
chat-composer-picture-unkept = Impossibile conservare l’immagine incollata.
# An attachment refused while its Workspace moves to another Environment.
chat-composer-switching = Non puoi allegare nulla mentre lo spazio di lavoro cambia ambiente. Riprova quando avrà finito.

# Edit on a queued message that has already left the queue.
chat-composer-queued-gone = Questo messaggio non è più in coda. La bozza resta invariata.

# A message refused because the Workspace blocks follow-ups.
chat-composer-blocked = C’è un turno in corso. I messaggi successivi aspettano che finisca. Riprova dopo o usa «Invia ora».

# Retry or Edit prompt on a turn whose prompt the window no longer holds.
chat-composer-prompt-gone = Il prompt di quel turno non è caricato. Scorri fino al prompt e riprova.

# The Continue recovery button label.
chat-composer-continue = Continua

# The strip's word on a queue a stop or a failure held.
chat-composer-parked = In attesa perché il turno si è fermato. «Riprendi» invia i messaggi in ordine.

# Resume.
chat-composer-resume = Riprendi

# A queued message's buttons.
chat-composer-edit-queued = Modifica

# Send a queued message at once, out of its turn.
chat-composer-send-queued-now = Invia ora

# A queued message's grip.
chat-composer-drag-queued = Trascina per riordinare

# The model picker's button when the tab runs on the Harness's default.
chat-composer-default-model = Modello predefinito

# The model picker's accessible name.
chat-composer-pick-model = Scegli modello

# The catalogue not there yet.
chat-composer-no-models = I modelli si caricano quando risponde il demone

# The gauge's popover title.
chat-composer-context = Finestra di contesto

# The gauge of a window that was never measured.
chat-composer-not-measured = Non ancora misurata

# Before an empty chat's suggested summaries of the Workspace's earlier chats.
chat-composer-earlier-chats = Chat precedenti

# An attachment chip's tooltip: what a click on it opens. $name is the attachment.
chat-composer-open-attachment = Apri { $name }
# A folder chip's tooltip: a click shows it in the file manager.
chat-composer-reveal-attachment = Mostra { $name } nel gestore file
# A Linear issue chip's tooltip: a click opens it in the Issues view.
chat-composer-open-in-linear = Apri { $name } in Linear
# A GitHub issue or pull request chip's tooltip.
chat-composer-open-in-browser = Apri { $name } nel browser
# A Session chip's tooltip: a click brings its tab to the front.
chat-composer-show-chat = Vai a { $name }
# A terminal chip's tooltip: a click shows it in the Dock.
chat-composer-show-terminal = Mostra { $name } nel dock
# The tray's count of the cards past its two rows; keep it short.
chat-composer-more-attachments = +{ $count } altri
# A `#` row's tag for an issue that is closed. $forge is github, gitlab or other; GitHub and GitLab are product names.
chat-composer-issue-closed-tag = { $forge ->
    [github] Issue GitHub chiusa
    [gitlab] Issue GitLab chiusa
   *[other] Issue chiusa
}

# A `#` row's tag for a Linear issue when its organization has no name; Linear is a product name.
# Same as English.
chat-composer-linear = Linear
# A `#` row's tag for a Linear issue: its organization, a dot and its state as its team names it.
# Same as English.
chat-composer-linear-tag = { $organization } · { $state }
# A `#` row's tag for a pull request, which says its state in words as its mark does in shape.
chat-composer-pull-request = { $forge ->
    [gitlab] Richiesta di merge
   *[other] Pull request
}
chat-composer-pull-request-draft = { $forge ->
    [gitlab] Bozza di richiesta di merge
   *[other] Bozza di pull request
}
chat-composer-pull-request-merged = { $forge ->
    [gitlab] Richiesta di merge unita
   *[other] Pull request unita
}
chat-composer-pull-request-closed = { $forge ->
    [gitlab] Richiesta di merge chiusa
   *[other] Pull request chiusa
}
# An `@` row's tag for another Session: what it is in its delegation tree, and whether its tab is closed.
# Same as English.
chat-composer-tag-chat = Chat
chat-composer-tag-chat-closed = Chat chiusa
chat-composer-tag-manager = Coordinatore
chat-composer-tag-manager-closed = Coordinatore chiuso
chat-composer-tag-leaf = Agente di secondo livello
chat-composer-tag-leaf-closed = Agente di secondo livello chiuso

# The queue's strip, over its messages. $count is how many.
chat-composer-queued = { $count ->
    [one] { $count } messaggio in coda
   *[other] { $count } messaggi in coda
}
# Why another Harness's model is disabled once a Session has sent. $model is the model.
chat-composer-other-harness = Avvia una nuova chat per usare { $model }

# A thinking level's name.
chat-composer-level-low = Basso
chat-composer-level-medium = Medio
chat-composer-level-high = Alto
chat-composer-level-xhigh = Molto alto
chat-composer-level-max = Massimo

# The send key's hint when Enter sends.
chat-composer-send-hint-enter = ↵ invia · ⇧↵ a capo
# The send key's hint when the secondary key sends. $key is the key glyph, ⌘↵ or Ctrl+↵.
chat-composer-send-hint-mod-enter = { $key } invia · ↵ a capo

# Send's tooltip when a plain click starts a turn.
chat-composer-send-does-start = Invia
# Send's tooltip when a plain click steers the running turn.
chat-composer-send-does-steer = Invia nel turno in corso. Metti in coda con ⌥↵
# Send's tooltip when a plain click queues the message.
chat-composer-send-does-queue = Metti in coda dopo questo turno. Invia ora con ⌘⇧↵
# Send's tooltip when follow-ups wait for the turn.
chat-composer-send-does-refuse = I messaggi successivi aspettano la fine del turno. Invia ora con ⌘⇧↵

# Tokens used of the window's, in the gauge's popover. $used and $window are formatted counts.
chat-composer-tokens = { $used } di { $window }
# The share used, as the gauge's button shows it; keep it short.
# Same as English.
chat-composer-percent = { $percent }%
# The share used, in the gauge's popover.
chat-composer-percent-used = { $percent }% usato
# The gauge's tooltip and accessible name when the window was never measured.
chat-composer-gauge-unmeasured = Finestra di contesto: non ancora misurata
# The gauge's tooltip and accessible name. $percent is the share used.
chat-composer-gauge = Finestra di contesto: { $percent }% usato
# A suggested summary's tooltip. $title is its whole title, $ago how old it is.
chat-composer-attach-summary = Allega il riepilogo di «{ $title }», salvato { $ago }

# Send's tooltip. $does is what a click does, $hint the key hint.
# Same as English.
chat-composer-send-tip = { $does } · { $hint }
# A problem strip's sentence with the Harness's reason after it. $sentence has no final full stop.
# Same as English.
chat-composer-with-reason = { $sentence }: { $reason }
chat-composer-open-in-kaneo = Apri { $name } in Kaneo
chat-composer-open-in-issues = Apri { $name } nella vista Issue
