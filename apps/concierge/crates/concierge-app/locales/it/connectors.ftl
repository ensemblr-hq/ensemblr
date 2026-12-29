## Connectors: Settings' section, the Task's popover, a Project's and an Automation's list, and the Ensemblr Bridge.

# Settings' Connectors section, the line under its title.
connectors-intro = I connettori forniscono strumenti alle attività. Un connettore consentito funziona a ogni livello di accesso.

# Settings, under the defaults' title: what the three settings do.
connectors-defaults-line = Si applica a tutte le attività, salvo impostazioni diverse nell’attività, nel progetto o nell’automazione.

# Settings, before any Claude Code session has reported its servers.
connectors-empty = I connettori compaiono qui dopo l’avvio di un’attività, quando il suo agente li ha elencati.

# Settings, on a computer without Claude Code.
connectors-no-claude-code = I connettori di Claude Code e di claude.ai sono disattivati qui perché Claude Code non è installato su questo computer. Installalo per usarli.

# Under a Program on this computer that isn't Off.
connectors-program-warning = Si esegue su questo computer con i tuoi permessi. Le attività possono usarlo per accedere ai tuoi file a ogni livello di accesso.

# Under a Connector that needs signing in. The command stays as it is.
connectors-sign-in = Accedi con `/mcp` in Claude Code.

# Under a Codex app that needs signing in. The command stays as it is.
connectors-codex-sign-in = Accedi a Codex con `codex login`.

# Shown when Concierge's background service is older than the app.
connectors-unsupported = Il servizio in background di Concierge è meno recente dell’app. Riavvialo per vedere i connettori qui.

# The row for every Connector a scope doesn't name.
connectors-others = Altri connettori

# The Task's Connectors popover, under the list. $agent is Claude Code or Codex.
connectors-task-note = Aprire di più i connettori aspetta la fine del turno; ogni altra modifica arresta subito { $agent } in questa attività. Il prossimo messaggio lo riavvia.

# The Automation editor's Connectors section.
connectors-automation-line = Si applica a ogni esecuzione. Disattiva «Altri connettori» per limitare l’esecuzione a quelli necessari.

# A Project's Connectors list, under its title.
connectors-project-line = Si applica a tutte le attività del progetto, salvo impostazioni diverse nella singola attività. Le modifiche si applicano al prossimo avvio dell’agente.

# Tooltip on the Allowed choice.
connectors-hint-allowed = L’agente lo usa secondo la modalità di approvazione dell’attività

# Tooltip on the Ask first choice.
connectors-hint-ask-first = Chiede conferma a ogni chiamata, anche in modalità automatica

# Tooltip on the Off choice.
connectors-hint-off = L’agente non può usarlo

# Where a Connector comes from, quiet text on its row. $plugin is the plugin's name.
connectors-origin-plugin = Plugin { $plugin }

# Under a Connector that didn't start.
connectors-couldnt-connect = Connessione non riuscita. Concierge riproverà alla prossima attività.

# A Connector's status, next to a dot.
connectors-status-connected = Connesso

# A Connector's status, next to a dot.
connectors-status-needs-sign-in = Richiede l’accesso

# A Connector's status, next to a dot.
connectors-status-didnt-start = Avvio non riuscito

# A Connector's status, next to a dot.
connectors-status-starting = Avvio in corso

# A Connector's status when the Codex app turned it off.
connectors-status-off-in-codex = Disattivato in Codex

# A Connector's status when Claude Code turned it off.
connectors-status-off-in-claude-code = Disattivato in Claude Code

# How many tools a Connector offers, on its row. $count is a number.
connectors-tools = { $count ->
    [0] Nessuno strumento
    [one] 1 strumento
   *[other] { $count } strumenti
}

# Where a Program runs, on its row. $location is a command, shown in code.
connectors-location-runs = Esegue `{ $location }`

# Where an online service or app is, on its row. $location is a URL, shown in code.
connectors-location-at = Su `{ $location }`

# Tag on a tool that only reads.
connectors-hint-read-only = Sola lettura

# Tag on a tool that can delete things.
connectors-hint-can-delete = Può eliminare

# How many Connectors a Task gets, in the Task's header button. $count is a number.
connectors-count = { $count ->
    [0] Nessun connettore
    [one] 1 connettore
   *[other] { $count } connettori
}

# The first choice of a Connector's setting picker.
connectors-default = Predefinito

# A Connector's picker button while it follows the default. $setting is Allowed, Ask first or Off.
connectors-default-shown = Predefinito · { $setting }

# Under the Default choice. $setting is Allowed, Ask first or Off.
connectors-default-detail = Usa l’impostazione predefinita, ora { $setting }

# The Other Connectors row, under its title.
connectors-others-line = Tutti i connettori assenti dall’elenco qui sopra, anche quelli aggiunti in seguito.

# Other Connectors' first choice.
connectors-follow-default = Usa l’impostazione predefinita

# Under the first choice of Other Connectors.
connectors-follow-default-detail = Per ciascuno vale l’impostazione predefinita, come in assenza di questo elenco

# Under the Off choice of Other Connectors.
connectors-off-others-detail = Solo i connettori qui sopra, esclusi quelli aggiunti in seguito

# Title of a Project's Connectors dialog. $name is the Project's name.
connectors-project-title = Connettori per «{ $name }»

# Title of the Task header's Connectors popover.
connectors-task-title = Connettori per questa attività

# Button in that popover; opens Settings. Keep it short.
connectors-defaults-button = Predefiniti…

# Tooltip on that button.
connectors-defaults-tip = Apri la sezione «Connettori» nelle impostazioni

# Button that restarts Concierge's background service.
connectors-restart-service = Riavvia servizio

# Tooltip on that button.
connectors-restart-service-tip = Riavvia il servizio in background di Concierge al termine delle attività in corso

## The Ensemblr Bridge Connector.

# The Bridge row, while it is Off.
connectors-ensemblr-off-unless = Disattivato finché non lo attivi.

# The Bridge row, while it isn't Off.
connectors-ensemblr-warning = Avvia e guida gli agenti di Ensemblr su questo computer senza sandbox. Un’attività può usarlo per modificare i repository a ogni livello di accesso.

# Label of the Bridge Task picker.
connectors-ensemblr-bridge-label = Destinazione dei messaggi di Ensemblr

# Under the picker while a Task takes the messages.
connectors-ensemblr-bridge-hint = I messaggi degli agenti Ensemblr vanno all’attività che ha avviato o guidato per ultima l’albero di sessioni dell’agente. L’attività Bridge riceve solo il resto, quando è libera, e avvia il turno successivo.

# Under the Bridge Task picker while that Task's Ensemblr Connector is Off.
connectors-ensemblr-bridge-off = Il connettore Ensemblr è disattivato per questa attività, quindi non riceve messaggi. Finché non lo attivi, diventano notifiche in Ensemblr.

# Above the Composer while Ensemblr waits for the user to confirm a write.
connectors-ensemblr-confirming = Ensemblr chiede conferma. Apri Ensemblr per rispondere.

# Under the picker while no Task takes the messages.
connectors-ensemblr-no-bridge-hint = I messaggi degli agenti Ensemblr vanno all’attività che ha avviato o guidato per ultima l’albero di sessioni dell’agente. Senza un’attività Bridge, un messaggio che nessuno riceve viene salvato in Ensemblr come notifica.

# The picker's choice of no Task.
connectors-ensemblr-none = Nessuna

# Under that choice.
connectors-ensemblr-none-detail = Disattiva solo l’alternativa per i messaggi che nessuna attività riceve

# The picker's button for a Task this computer doesn't list.
connectors-ensemblr-unknown-task = Un’attività fuori dall’elenco

# Starts the notice when a pick is refused.
connectors-ensemblr-bridge-refused = Impossibile cambiare la destinazione dei messaggi di Ensemblr

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-running = Ensemblr è in esecuzione

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-running = Ensemblr non è in esecuzione

# Status of the Ensemblr Bridge in Settings. $ensemblr and $concierge are version numbers.
connectors-ensemblr-version-mismatch = Le versioni di Ensemblr { $ensemblr } e Concierge { $concierge } devono coincidere. Aggiorna entrambe le app.

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-answering = Ensemblr non ha risposto

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-untrusted = Ensemblr è bloccato per motivi di sicurezza

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-running = In esecuzione

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-not-running = Non in esecuzione

## The composer's Ensemblr Bridge button and its menu.

# The menu's text under its title.
connectors-bridge-about = In questa attività Claude può avviare e guidare gli agenti Ensemblr nei soli progetti Ensemblr che colleghi qui.

# The menu's setting label.
connectors-bridge-setting-label = Per questa attività

# The menu, while the Task links Projects and the Bridge is Off.
connectors-bridge-off-with-links = Ensemblr Bridge è disattivato per questa attività. Claude non può ancora accedere ai progetti.

# The button's text beside the e: the first Project and how many more. $first is a name, $count a number.
# Same as English.
connectors-bridge-label-more = { $first } +{ $count }

# The button's text while the Bridge is Off. $label is a name, or a name and a count.
connectors-bridge-label-off = { $label } · Disattivato

# Tooltip on the button when the Task links nothing. $no_links is the sentence about linking a Project.
# Same as English.
connectors-bridge-tip-no-links = Ensemblr Bridge. { $no_links }

# Tooltip while the Bridge is Off. $names lists Projects.
connectors-bridge-tip-off = Ensemblr Bridge è disattivato per questa attività. Attivalo per accedere a { $names }.

connectors-bridge-tip-pending = Collegata a { $names }.

# Tooltip while Ensemblr isn't running. $word says how Ensemblr is; $names lists Projects.
connectors-bridge-tip-not-running = { $word }. All’avvio, l’attività potrà accedere a { $names }.

# Tooltip while every call asks first. $names lists Projects.
connectors-bridge-tip-ask-first = In questa attività Claude può lavorare in { $names } tramite Ensemblr dopo averti chiesto conferma.

# Tooltip while the Bridge is on. $names lists Projects.
connectors-bridge-tip-on = In questa attività Claude può lavorare in { $names } tramite Ensemblr.

# Two or three Project names. $first is a comma-separated list, $last the final name.
connectors-bridge-names-few = { $first } e { $last }

# More than three Project names. $shown is a comma-separated list, $count the rest.
connectors-bridge-names-more = { $shown } e altri { $count }

## Linking Ensemblr Projects to a Concierge Project or Task.

# Title of the Project screen's section.
connectors-links-section-title = Progetti Ensemblr

# Under that title.
connectors-links-project-line = Tutte le attività del progetto possono accedere a questi progetti Ensemblr tramite Ensemblr Bridge, oltre a quelli che collegano direttamente.

# Tag on a linked Project this computer doesn't have.
connectors-links-not-here = Non su questo computer

# Tooltip on a Project linked by the Task's own Project.
connectors-links-from-project = Collegato dal progetto dell’attività. Modificalo da lì.

# Quiet tag on such a row. Keep it short.
connectors-links-from-project-note = Dal progetto

# What a Task's row both it and its Project link says after its name.
connectors-links-both-note = Attività e progetto

# Shown when nothing is linked.
connectors-links-no-links = Collega un progetto Ensemblr per usarlo.

# Shown when Ensemblr has no Projects.
connectors-links-no-projects = Ensemblr non ha ancora progetti.

# Shown while the list loads.
connectors-links-loading = Lettura dei progetti Ensemblr…

# Starts the notice when reading the list failed.
connectors-links-couldnt-read = Impossibile leggere i progetti Ensemblr

# Retry button after a failed read. Keep it short.
connectors-links-try-again = Riprova

# The tip of the button that reads Ensemblr's Projects again, to find one added since.
connectors-links-refresh = Aggiorna i progetti Ensemblr

# Starts the notice when a change was refused.
connectors-links-refused = Impossibile modificare i progetti Ensemblr collegati

# Placeholder of the search field.
connectors-links-search = Collega un progetto Ensemblr…

# Shown when a search finds nothing.
connectors-links-no-match = Nessun altro progetto Ensemblr corrispondente.

# Tooltip on a linked Project's remove button.
connectors-links-unlink = Scollega

# Screen reader label of that button. $name is the Project's name.
connectors-links-unlink-named = Scollega { $name }

# The tip of the remove button on such a row.
connectors-links-unlink-own = Rimuovi il collegamento dell’attività. Il collegamento del progetto resterà.

# The accessible name of that button.
connectors-links-unlink-own-named = Rimuovi il collegamento di questa attività a { $name }

# Under the offered Projects when more match. $count is a number.
connectors-links-more = { $count ->
    [one] 1 altro. Digita per trovarlo.
   *[other] Altri { $count }. Digita per trovarli.
}

# Why no new link can be picked while Ensemblr and Concierge versions differ. $word says how Ensemblr is.
connectors-links-unavailable-mismatch = { $word }. Poi potrai collegare un altro progetto.

# Why no new link can be picked while Ensemblr is blocked. $word says how Ensemblr is.
connectors-links-unavailable-untrusted = { $word }. Il motivo è indicato nelle impostazioni.

# Why no new link can be picked while Ensemblr is closed or silent. $word says how Ensemblr is.
connectors-links-unavailable-open-it = { $word }. Aprilo per collegare un altro progetto.

# A Connector's kind: a service reached over the internet. Keep it short.
connectors-kind-online-service = Servizio online

# A Connector's kind: an app installed on this computer. Keep it short.
connectors-kind-app-on-this-computer = App su questo computer

# A Connector's kind: a program that runs on this computer. Keep it short.
connectors-kind-program-on-this-computer = Programma su questo computer
