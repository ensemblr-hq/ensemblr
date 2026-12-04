## The shell's words: the title band, History, the empty and error states (phase 7, Builder A).

# The product's name, beside its mark when nothing else is named.
# Same as English.
shell-product = Ensemblr
# What the breadcrumb calls a view that isn't one Workspace. Case: workspace.
shell-view-workspace = Spazio di lavoro
# What the breadcrumb calls a view that isn't one Workspace. Case: board.
shell-view-board = Bacheca
# What the breadcrumb calls a view that isn't one Workspace. Case: history.
shell-view-history = Cronologia
# What the breadcrumb calls a view that isn't one Workspace. Case: linear.
# Same as English.
shell-view-linear = Linear
# What the breadcrumb calls a view that isn't one Workspace. Case: cutover.
shell-view-cutover = Revisione
# What the breadcrumb calls a view that isn't one Workspace. Case: settings.
shell-view-settings = Impostazioni
# What the breadcrumb calls a view that isn't one Workspace. Case: onboarding.
shell-view-onboarding = Configurazione
# A disabled command's tooltip: what it is, and why it can't run now.
# Same as English.
shell-disabled = { $label }: { $reason }
# The Linux title band's menu button.
# Same as English.
shell-main-menu = Menu
# The welcome screen's line under the wordmark, with no Project yet.
shell-welcome-first = Esegui più agenti di programmazione in parallelo, ciascuno nel proprio worktree.
# The line with Projects but no Workspace shown.
shell-welcome-again = Scegli uno spazio di lavoro nella barra laterale o aggiungi un altro progetto.
# The failure's action: connect again now.
shell-retry = Riprova
# The centre when the daemon can't be reached; the app keeps trying.
shell-unreachable = Impossibile raggiungere il demone di Ensemblr.
# Unreachable next.
shell-unreachable-next = Ensemblr continua a riprovare e, finché non cambia nulla, attende sempre più a lungo tra un tentativo e l’altro.
# The button that copies the path a refusal shows, and what it says once it has.
shell-copy-path = Copia percorso
# Path copied.
shell-path-copied = Copiato.
# Said once a command is copied.
shell-copied = Copiato
# The local history couldn't be opened: what the screen says.
shell-history-unreadable = Ensemblr non riesce ad aprire la sua cronologia locale.
# History unreadable next.
shell-history-unreadable-next = Il file del database è danneggiato o illeggibile. Aiuto per il recupero mostra il file: spostalo altrove, poi riprova, ed Ensemblr avvierà una nuova cronologia vuota. I tuoi repository e i loro worktree restano invariati.
# Shows the database file in the file manager.
shell-recovery-help = Aiuto per il recupero
# The disclosure over the log's last lines.
shell-details = Dettagli
# Hide details.
shell-hide-details = Nascondi dettagli
# The buttons beside Retry when the daemon left a log: open it, and copy what the screen says with the log's end, to paste in a report.
shell-open-log = Apri log
# Copy diagnostics.
shell-copy-diagnostics = Copia diagnostica
# Diagnostics copied.
shell-diagnostics-copied = Copiato.
# The no-daemon screen as text: what it says, the log's path and end.
# Same as English.
shell-diagnostics = Log: { $display }
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-reason = Messaggio: { $why }. Risolvi il problema, poi riprova.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-forbidden-place-next = Chiudi Ensemblr, imposta { $dirs } su una cartella dedicata o rimuovi la variabile, poi riapri Ensemblr.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-places-next = Controlla che HOME sia impostata e che { $dirs } contenga un percorso assoluto, poi chiudi e riapri Ensemblr.
# The centre when the daemon speaks another protocol version.
shell-incompatible = Il demone in esecuzione proviene da un’altra versione di Ensemblr.
# Incompatible next.
shell-incompatible-next = Fermalo eseguendo questo comando in un terminale, poi riprova. Ensemblr avvierà il demone della sua stessa versione.
# The command that stops it. The app can't ask it to stop: it refuses this version's handshake.
# Same as English.
shell-stop-old-daemon = pkill -x ensemblr-daemon
# An archived Workspace's changes when it changed nothing.
shell-no-changes = Nessuna modifica
# The button that widens History back to every Project.
shell-every-project = Mostra tutti i progetti
# History with nothing archived.
shell-nothing-archived = Ancora nessun elemento archiviato
# Nothing archived line.
shell-nothing-archived-line = Uno spazio di lavoro archiviato conserva il branch e il lavoro svolto. Puoi ripristinarlo da qui.
shell-lock = Blocca contro l'eliminazione multipla
shell-unlock = Sblocca
shell-locked-no-tick = Bloccato contro l'eliminazione multipla. Sbloccalo per selezionarlo.
# The box over History's rows, with none ticked.
shell-select-all = Seleziona tutto
# The same box once some are ticked.
shell-selected = Selezionati: { $count }
# The button that deletes the ticked Workspaces, after asking.
shell-delete-selected = Elimina { $count }
# Its dialog's title, for more than one; one alone asks as its row's Delete does.
shell-delete-many-title = Eliminare { $count } spazi di lavoro?
# Its body.
shell-delete-many-body = Il lavoro archiviato, i worktree e i branch creati vengono eliminati definitivamente.

# The right panel's tab for the agents; keep it short.
shell-right-panel-tab-agents = Agenti
# The right panel's tab for every file in the Workspace; keep it short.
shell-right-panel-tab-all-files = Tutti i file
# The right panel's tab for the changes; keep it short.
shell-right-panel-tab-changes = Modifiche
# The right panel's tab for the pull request's checks; keep it short.
shell-right-panel-tab-checks = Controlli
# The dock's tab that runs the setup script; keep it short.
shell-dock-tab-setup = Configurazione
# The dock's tab that runs the run script; keep it short.
shell-dock-tab-run = Esecuzione
# The dock's tab for a terminal; keep it short.
shell-dock-tab-terminal = Terminale

# Why the daemon is down, in the no-daemon screen: it is the generic next step.
shell-down-log-says = Il log riporta il motivo. Risolvi il problema, poi riprova.
# The no-daemon screen's headline when the daemon stopped as it started.
shell-down-stopped = Il demone di Ensemblr si è fermato subito dopo l’avvio.
# What to do when Ensemblr couldn't run the daemon at all.
shell-down-not-run = Ensemblr non è riuscito a eseguirlo. Verifica che sia installato, quindi riprova.
# The no-daemon screen's headline when the daemon refused the folder it was given.
shell-down-forbidden-place = Il demone non utilizzerà questa cartella. Appartiene a un altro canale Ensemblr, a Ensemblr 0.2 o a Concierge.
# The no-daemon screen's headline when something else sits where the daemon's socket goes.
shell-down-socket-occupied = Al posto del socket del demone c’è qualcos’altro.
# What to do when something else sits where the daemon's socket goes.
shell-down-socket-occupied-next = Spostalo o eliminalo, poi riprova.
# The no-daemon screen's headline when the daemon couldn't listen on its socket.
shell-down-listen = Il demone non è riuscito a mettersi in ascolto sul suo socket.
# The no-daemon screen's headline when the daemon couldn't prepare one of its folders.
shell-down-directory = Il demone non è riuscito a preparare una delle sue cartelle.
# What to do when the daemon couldn't prepare one of its folders.
shell-down-directory-next = Il log indica la cartella e l’errore. Risolvi il problema, poi riprova.
# The no-daemon screen's headline when the daemon couldn't start watching files.
shell-down-watch = Il demone non è riuscito ad avviare il monitoraggio dei file.
# The no-daemon screen's headline when the daemon couldn't read an environment variable.
shell-down-environment = Il demone non è riuscito a leggere una delle sue variabili d’ambiente.
# What to do when the daemon couldn't read an environment variable.
shell-down-environment-next = Il log indica la variabile. Correggila o rimuovila, poi chiudi e riapri Ensemblr.
# The no-daemon screen's headline when the daemon couldn't work out where to keep its files.
shell-down-places = Il demone non è riuscito a stabilire dove conservare i suoi file.

# A Workspace with no changes against its Base branch, in the title band.
shell-changes-none = Ancora nessuna modifica
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-files = { $files ->
        [one] { $files } file
       *[other] { $files } file
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added = +{ $added } · { $files ->
        [one] { $files } file
       *[other] { $files } file
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-removed = −{ $removed } · { $files ->
        [one] { $files } file
       *[other] { $files } file
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added-removed = +{ $added } −{ $removed } · { $files ->
        [one] { $files } file
       *[other] { $files } file
    }
# History's title line: how many Workspaces are archived.
shell-archived = { $count ->
        [one] { $count } spazio di lavoro archiviato
       *[other] { $count } spazi di lavoro archiviati
    }
# History's title line narrowed to one Project.
shell-archived-in = { $count ->
        [one] { $count } spazio di lavoro archiviato in { $project }
       *[other] { $count } spazi di lavoro archiviati in { $project }
    }
