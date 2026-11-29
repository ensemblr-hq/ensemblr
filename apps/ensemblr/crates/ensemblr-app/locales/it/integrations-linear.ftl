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
integrations-linear-refresh = Ricarica issue da Linear
# The search box's placeholder: what it searches.
integrations-linear-search = Cerca per titolo o numero
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = Ricerca in Linear…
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
integrations-linear-disconnect-body = Il token e le issue in cache verranno rimossi da questa macchina.
# Confirm disconnect.
integrations-linear-confirm-disconnect = Conferma disconnessione
# Reconnect.
integrations-linear-reconnect = Riconnetti
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = Modifica issue
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = Apri in Linear
# Loading.
integrations-linear-loading = Caricamento delle issue Linear…
# Empty.
integrations-linear-empty = Nessuna issue Linear corrisponde ai filtri.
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
integrations-linear-accounts-line = Organizzazioni connesse su questa macchina.
# Not connected.
integrations-linear-not-connected = Nessun account Linear connesso.
# All organizations.
integrations-linear-all-organizations = Tutte le organizzazioni
# Organization.
integrations-linear-organization = Organizzazione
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
# The sign-in row's name.
integrations-linear-sign-in = Accesso a Linear
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = Annulla accesso
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = Accesso come { $viewer } · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = Accesso come { $viewer } · { $state }. { $why }
