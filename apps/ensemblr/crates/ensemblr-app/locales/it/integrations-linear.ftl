## Linear's view, account and failure words.

# What `failure` says. Case: linear-client-id-missing.
integrations-linear-failure-linear-client-id-missing = Questa build non ha un’app Linear configurata.
# What `failure` says. Case: linear-not-connected.
integrations-linear-failure-linear-not-connected = Connetti Linear per vedere le issue.
# What `failure` says. Case: linear-reconnect-required.
integrations-linear-failure-linear-reconnect-required = Accedi di nuovo a questo account Linear.
# What `failure` says. Case: linear-ambiguous-account.
integrations-linear-failure-linear-ambiguous-account = Più organizzazioni hanno quell’issue. Scegli un’organizzazione.
# What `failure` says.
integrations-linear-failure-linear-not-found = L’issue { $issue } non esiste in Linear.
# What `failure` says. Case: linear-rate-limited.
integrations-linear-failure-linear-rate-limited = Linear sta limitando le richieste. Riprova tra poco.
# What `failure` says. Case: linear-permission-denied.
integrations-linear-failure-linear-permission-denied = Linear ha rifiutato la modifica.
# What `failure` says. Case: linear-unreachable.
integrations-linear-failure-linear-unreachable = Impossibile raggiungere Linear.
# What `failure` says. Case: linear-sign-in-timed-out.
integrations-linear-failure-linear-sign-in-timed-out = Tempo scaduto per l’accesso a Linear.
# What `failure` says. Case: linear-sign-in-denied.
integrations-linear-failure-linear-sign-in-denied = Accesso a Linear negato.
# What `failure` says. Case: linear-sign-in-canceled.
integrations-linear-failure-linear-sign-in-canceled = Accesso a Linear annullato.
# What `failure` says. Case: linear-sign-in-ports-busy.
integrations-linear-failure-linear-sign-in-ports-busy = Non c’è una porta locale libera per il callback di accesso a Linear.
# What `failure` says. Case: linear-asset-host-refused.
integrations-linear-failure-linear-asset-host-refused = L’immagine proviene da un host diverso da quello di caricamento di Linear.
# Why an organization's issues didn't load, as the clause after its name. Case: reconnect-required.
integrations-linear-why-reconnect-required = accedi di nuovo nelle impostazioni
# Why an organization's issues didn't load, as the clause after its name. Case: rate-limited.
integrations-linear-why-rate-limited = Linear sta limitando le richieste
# Why an organization's issues didn't load, as the clause after its name. Case: permission-denied.
integrations-linear-why-permission-denied = Linear ha negato l’accesso
# Why an organization's issues didn't load, as the clause after its name. Case: unreachable.
integrations-linear-why-unreachable = impossibile raggiungere Linear
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
# Same as English.
integrations-linear-narrowed-account = { $organization } ({ $why })
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed = Impossibile caricare nuove issue da { $who }. Sono visibili quelle già caricate.
# Loads the list again after some organizations failed.
integrations-linear-retry = Riprova
# What `notice` says. Case: linear-narrowed.
integrations-linear-notice-linear-narrowed = Impossibile caricare nuove issue da tutte le organizzazioni. Sono visibili quelle già caricate.
# What `notice` says. Case: linear-revoke-failed.
integrations-linear-notice-linear-revoke-failed = L’account è stato rimosso da qui, ma Linear non ha confermato la revoca.
# What `notice` says. Case: linear-close-out-skipped.
integrations-linear-notice-linear-close-out-skipped = L’issue collegata è rimasta dov’era perché la sua organizzazione qui non è connessa.
# Issues.
integrations-linear-issues = Issue
# Reset filters.
integrations-linear-reset-filters = Azzera filtri
# Refresh's tooltip: what it reloads.
integrations-linear-refresh = Ricarica issue
# The search box's placeholder: what it searches.
integrations-linear-search = Cerca per titolo o numero
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = Ricerca delle issue…
# The empty search's way out.
integrations-linear-clear-search = Cancella ricerca
# The list's words when `query` matches no issue.
integrations-linear-no-match = Nessuna issue corrisponde a «{ $query }».
# Connect.
integrations-linear-connect = Connetti Linear
# Disconnect.
integrations-linear-disconnect = Disconnetti
# The question before a Linear organization is disconnected.
integrations-linear-disconnect-title = Disconnettere questa organizzazione Linear?
# What disconnecting removes.
integrations-linear-disconnect-body = Il token e le issue in cache verranno rimossi da questo computer.
# Reconnect.
integrations-linear-reconnect = Riconnetti
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = Modifica issue
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = Apri in Linear
# Loading.
integrations-linear-loading = Caricamento delle issue…
# Empty.
integrations-linear-empty = Nessuna issue corrisponde ai filtri.
# Above the open issue when it replaces the list in a narrow window.
integrations-linear-back = Torna alle issue
# Pick.
integrations-linear-pick = Scegli un’issue per leggerne i dettagli.
# Comments.
integrations-linear-comments = Commenti
# Description.
integrations-linear-description = Descrizione
# Priority.
integrations-linear-priority = Priorità
# Accounts.
# Same as English.
integrations-linear-accounts = Linear
# Accounts line.
integrations-linear-accounts-line = Organizzazioni connesse. Scegli in { settings-rows-repository } › { settings-pane-issues } quali issue appartengono a un repository.
# The connect row's name while no account is listed.
integrations-linear-not-connected = Nessun account Linear connesso
# All organizations.
integrations-linear-all-organizations = Tutte le organizzazioni
# Organization.
# All teams.
integrations-linear-all-teams = Tutti i team
# Team.
# Same as English.
integrations-linear-team = Team
# Any assignee.
integrations-linear-any-assignee = Qualsiasi assegnatario
# Assigned to me.
integrations-linear-assigned-to-me = Assegnate a me
# Unassigned.
integrations-linear-unassigned = Non assegnate
# State.
integrations-linear-state = Stato
# The state filter with none chosen.
integrations-linear-all-states = Tutti gli stati
# A workflow type's name, where Linear's own state name isn't known. Case: triage.
# Same as English.
integrations-linear-state-triage = Triage
# A workflow type's name, where Linear's own state name isn't known. Case: backlog.
# Same as English.
integrations-linear-state-backlog = Backlog
# A workflow type's name, where Linear's own state name isn't known. Case: unstarted.
integrations-linear-state-unstarted = Da iniziare
# A workflow type's name, where Linear's own state name isn't known. Case: started.
integrations-linear-state-started = In corso
# A workflow type's name, where Linear's own state name isn't known. Case: completed.
integrations-linear-state-completed = Completate
# A workflow type's name, where Linear's own state name isn't known. Case: canceled.
integrations-linear-state-canceled = Annullate
# A workflow type's name, where Linear's own state name isn't known. Case: open.
integrations-linear-state-open = Aperte
# Assignee.
integrations-linear-assignee = Assegnatario
# No states.
integrations-linear-no-states = Nessuno stato noto
# Title.
integrations-linear-title = Titolo
# Writes the title and the description, then leaves editing.
integrations-linear-save = Salva
# Leaves editing, dropping what wasn't saved.
integrations-linear-cancel = Annulla
# The issue window's label. Case: window.
integrations-linear-scope-window = Recenti
# The issue window's label. Case: started.
integrations-linear-scope-started = In corso
# The issue window's label. Case: unstarted.
integrations-linear-scope-unstarted = Da iniziare
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-urgent = Urgente
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-high = Alta
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-medium = Media
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-low = Bassa
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-no-priority = Nessuna priorità
# An issue with no description.
integrations-linear-no-description = Nessuna descrizione.
# No comments.
integrations-linear-no-comments = Ancora nessun commento.
# An issue in no Linear project.
integrations-linear-no-project = Nessun progetto Linear
# Why Connect Linear is off with no OAuth app.
integrations-linear-no-client-id = Questa build non ha un’app Linear con cui accedere. Imposta l’ID client dell’app OAuth di Linear in app.linear.clientId in config.json.
# The Connect button while the sign-in starts.
integrations-linear-starting = Avvio in corso…
# Why Connect Linear is off with no secret store.
integrations-linear-store-first = Scegli prima un archivio dei segreti qui sopra.
# An organization whose token lapsed.
integrations-linear-reconnect-required = Riconnessione richiesta
# An account that signs in fine.
integrations-linear-connected = Connesso
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = Annulla accesso
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = Accesso come { $viewer } · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = Accesso come { $viewer } · { $state }. { $why }
# The Settings row's title: Linear's Work on issue → Custom script opening an issue here.
integrations-linear-script-title = Lavora su una issue da Linear
# The row's words while Linear's coding tools file is read.
integrations-linear-script-checking = Lettura del file degli strumenti di codice di Linear…
# The row's words when Linear's file has no Work on issue command.
integrations-linear-script-missing = Configura Work on issue → Custom script di Linear per aprire una issue qui, in un nuovo spazio di lavoro con la issue in una bozza.
# The row's words when Linear's file runs this install.
integrations-linear-script-ensemblr = Script installato.
# The row's words when Linear's file runs an Ensemblr at another path.
integrations-linear-script-other-ensemblr = Custom script di Linear esegue un Ensemblr in { $path }. Aggiornalo per eseguire questo.
# The row's words when Linear's file runs another program's command.
integrations-linear-script-other = Custom script di Linear esegue { $path }. Sostituiscilo per aprire le issue qui.
# The row's words when Linear's file can't be read as JSON.
integrations-linear-script-unreadable = Il file degli strumenti di codice di Linear in { $path } non è JSON leggibile, quindi Ensemblr lo lascia com'è. Correggilo o rimuovilo, poi riapri le Impostazioni.
# The note that Custom script is also a switch in Linear's settings.
integrations-linear-script-turn-on = Attiva Custom script nelle impostazioni di Linear.
# The link to Linear's coding tools settings.
integrations-linear-script-open-linear = Apri le impostazioni di Linear
# The row's button when Linear's file has no entry.
integrations-linear-script-set-up = Configura
# The row's button when the entry runs an Ensemblr at another path.
integrations-linear-script-update = Aggiorna
# The row's button when the entry runs another command, and the confirmation's button.
integrations-linear-script-replace = Sostituisci
# The row's button while the file is written.
integrations-linear-script-working = Scrittura…
# The question before another command is replaced.
integrations-linear-script-replace-title = Sostituire il custom script di Linear?
# What replacing copies first and what it keeps.
integrations-linear-script-replace-body = Custom script di Linear esegue { $path }. Ensemblr copia prima il file di Linear in coding-tools.json.bak e poi cambia solo il comando Work on issue; il resto del file resta com'è.
# A toast: no connected organization has the issue Linear passed.
integrations-linear-script-refused-not-found = Nessuna organizzazione Linear connessa ha { $identifier }.
# A toast: the issue is in more than one connected organization.
integrations-linear-script-refused-ambiguous = Più di un'organizzazione Linear connessa ha { $identifier }. Nella vista Issue, scegli l’organizzazione della issue, poi «{ integrations-linear-new-workspace }».
# A toast: no Project fits the issue.
integrations-linear-script-refused-no-project = Nessun progetto corrisponde a { $identifier }. Scegli in Linear una cartella di un progetto che accetta la issue, oppure aggiungi il suo team o progetto in Impostazioni › { settings-rows-repository } › { settings-pane-issues }.
# A toast: several Projects fit the issue, named.
integrations-linear-script-refused-several-projects = { $identifier } corrisponde a più progetti: { $projects }. Scegli in Linear una cartella di uno di essi.
# A toast: several Projects fit the issue.
integrations-linear-script-refused-several-projects-unnamed = { $identifier } corrisponde a più progetti. Scegli in Linear una cartella di uno di essi.
# A toast: Linear's coding tools file can't be read and was left alone.
integrations-linear-script-refused-unreadable = Ensemblr non riesce a leggere il file degli strumenti di codice di Linear in { $path } e l'ha lasciato com'era.
# A toast: another program's command is in Linear's file and was left alone.
integrations-linear-script-refused-other-command = Custom script di Linear esegue { $path }, quindi Ensemblr l'ha lasciato com'era. Sostituiscilo da Impostazioni › Integrazioni › Linear.

integrations-linear-open-integrations = Apri integrazioni
integrations-linear-new-workspace = Nuovo spazio di lavoro
# The Issues view's button when a live Workspace already holds the issue.
integrations-linear-open-workspace = Apri spazio di lavoro
integrations-linear-apply-immediately = Le modifiche si applicano subito
integrations-linear-open-in-view = Apri nella vista Issue
integrations-linear-open-in-browser = Apri nel browser
integrations-linear-another-organization = Un’altra organizzazione
integrations-linear-waiting-for-organization = Seleziona { $organization } nel browser per riconnetterla.
integrations-issues-view-refused-project = Seleziona uno spazio di lavoro in un progetto che accetta { $identifier }, poi riprova qui. In Impostazioni › { settings-rows-repository } › { settings-pane-issues } scegli quali issue accetta un progetto.
integrations-issues-view-refused-several-projects = { $identifier } corrisponde a più progetti: { $projects }. Seleziona uno spazio di lavoro in uno di essi, poi riprova qui.

integrations-linear-waiting = In attesa della flotta

integrations-linear-waiting-line = Linear ha rifiutato questo accesso e una macchina della flotta che potrebbe averne uno più recente non ha risposto.

integrations-linear-connect-again = Connetti di nuovo

integrations-linear-why-waiting = è in attesa della flotta

integrations-linear-disconnect-body-fleet = Il token e le issue in cache verranno rimossi da tutte le macchine della flotta.
integrations-linear-state-closed = Chiusa
integrations-issues-all-repositories = Tutti i repository
integrations-issues-all-containers = Tutti i team e i repository
integrations-issues-capped-one = { $repository } mostra le 100 issue aperte aggiornate più di recente. La ricerca trova le altre.
integrations-issues-capped-many = { $count ->
    [one] { $count } repository mostra solo le 100 issue aperte aggiornate più di recente. La ricerca trova le altre.
   *[other] { $count } repository mostrano solo le 100 issue aperte aggiornate più di recente. La ricerca trova le altre.
}
integrations-issues-read-only = Non puoi modificare questa issue.
integrations-issues-picture = Immagine
integrations-issues-repositories = { $count ->
    [one] { $count } repository
   *[other] { $count } repository
}
integrations-issues-saving = Salvataggio…
integrations-issues-stale = La connessione si è interrotta, quindi la issue non si può modificare finché non viene riletta. Quello che hai scritto resta.
integrations-issues-replaced = Ora al suo indirizzo c’è un’altra issue, quindi questa non si può aprire né modificare qui.
integrations-issues-switched = Hai cambiato account da quando hai aperto questa issue. Torna a quello di prima per modificarla, oppure riaprila.
integrations-issues-switched-editing = Hai cambiato account da quando hai aperto questa issue. Torna a quello di prima per salvare la bozza, oppure premi Annulla per ricominciare.
integrations-issues-search-capped-one = { $repository } ha più risultati di quelli mostrati. Aggiungi parole per restringere la ricerca.
integrations-issues-search-capped-many = { $count ->
    [one] { $count } repository ha più risultati di quelli mostrati. Aggiungi parole per restringere la ricerca.
   *[other] { $count } repository hanno più risultati di quelli mostrati. Aggiungi parole per restringere la ricerca.
}
integrations-issues-conflict-title = Qualcun altro ha cambiato il titolo. La tua bozza resta e, se salvi di nuovo, sostituisce la sua.
integrations-issues-conflict-description = Qualcun altro ha cambiato la descrizione. La tua bozza resta e, se salvi di nuovo, sostituisce la sua.
integrations-issues-conflict-both = Qualcun altro ha cambiato titolo e descrizione. La tua bozza resta e, se salvi di nuovo, sostituisce le sue modifiche.
integrations-issues-current-title = { $forge ->
    [gitlab] Titolo attuale su GitLab
   *[other] Titolo attuale su GitHub
}
integrations-issues-current-description = { $forge ->
    [gitlab] Descrizione attuale su GitLab
   *[other] Descrizione attuale su GitHub
}
integrations-issues-dropped = { $field ->
    [title] Il nuovo titolo non è stato accettato.
    [description] La nuova descrizione non è stata accettata.
    [state] Il cambio di stato non è stato accettato.
   *[assignee] Il cambio degli assegnatari non è stato accettato.
}
integrations-issues-failure-unknown-repository = Questa issue non appartiene al repository di nessun progetto qui.
integrations-issues-failure-not-found = La issue non c’è più.
integrations-issues-failure-not-an-issue = Questa non è una issue.
integrations-issues-failure-denied = Non hai il permesso di modificare questa issue.
integrations-issues-failure-sign-in-changed = Hai cambiato account da quando hai aperto questa issue.
integrations-issues-failure-unread-missing = { $forge ->
    [gitlab] glab non è installato.
   *[other] gh non è installato.
}
integrations-issues-failure-unread-signed-out = { $forge ->
    [gitlab] glab non ha eseguito l’accesso.
   *[other] gh non ha eseguito l’accesso.
}
integrations-issues-failure-unread-limited = { $forge ->
    [gitlab] GitLab sta limitando le richieste. Riprova più tardi.
   *[other] GitHub sta limitando le richieste. Riprova più tardi.
}
integrations-issues-failure-unread-failed = { $forge ->
    [gitlab] glab non è riuscito. Il suo registro dice perché.
   *[other] gh non è riuscito. Il suo registro dice perché.
}
