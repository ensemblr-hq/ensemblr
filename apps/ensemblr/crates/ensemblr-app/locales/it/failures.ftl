## What each daemon failure code says to the user, in a toast or beside the
## control that failed. One message per code.

# What a code a group doesn't expect says; it never shows while the codes are sorted right.
failures-any = Il demone di Ensemblr ha rifiutato la richiesta.

# Toast: the connection to Ensemblr's own daemon dropped.
failures-lost-daemon = Ensemblr ha perso la connessione al demone. Riprova tra poco, quando si sarà riconnesso.
# Toast: a request to another computer could not be routed. "Its entry in the sidebar" is that computer's row.
failures-unroutable = Ensemblr non ha raggiunto il computer. Trovi il motivo nella relativa voce della barra laterale.
# Toast: the running daemon's version differs from the app's.
failures-incompatible = La versione del demone in esecuzione è diversa. Chiudi Ensemblr e ferma il demone per consentire l’avvio della versione corretta.
# Toast: an agent's process started Ensemblr, which turns it away from the daemon's socket.
failures-agent-process = Un agente ha avviato Ensemblr. Gli agenti raggiungono Ensemblr tramite i suoi strumenti di controllo, non tramite il suo socket.
# Toast: the daemon could not be started.
failures-daemon-start = Ensemblr non ha potuto avviare il demone. Trovi il motivo nel log.

# Toast: the Harness refused a request.
failures-refused = L’harness ha rifiutato la richiesta.
failures-command-unavailable = L’harness non ha caricato { $command } di Ensemblr in questa sessione, quindi il messaggio non è stato inviato.
# Toast: a background run's output was cleaned up.
failures-background-run-gone = L’output di questa esecuzione non è più disponibile.
# Toast: clearing a Goal needs the turn to stop first, and it did not in time.
failures-goal-clear-timed-out = Il turno interrotto non si è concluso in tempo per cancellare l’obiettivo.

# Toast: why a read of a file on another computer was refused.
failures-blob-not-found = Il file non c’è più.
failures-blob-outside-reach = Ensemblr non può aprire il file.
failures-blob-changed = Il file è cambiato durante la lettura. Riprova.
failures-blob-too-large = Il file è troppo grande per aprirlo qui.

# Toast: why an upload to another computer was refused. $max is the limit in megabytes.
failures-upload-too-large = Il file supera il limite di { $max } MB per gli allegati.
failures-upload-unknown = Il caricamento non è più disponibile. Allega di nuovo il file.
failures-upload-garbled = Il file è arrivato danneggiato. Prova ad allegarlo di nuovo.
failures-upload-disk = L’altro computer non ha potuto salvare il file.

# Toast: why a folder on another computer couldn't be listed.
failures-folder-not-found = La cartella non esiste.
failures-folder-not-a-folder = Il percorso non è una cartella.
failures-folder-denied = Ensemblr non può leggere questa cartella.

# Why the one-time move from Ensemblr 0.2 was refused.
failures-cutover-wrong-channel = Solo una copia installata di Ensemblr può farlo.
failures-cutover-legacy-running = Chiudi Ensemblr 0.2 e ripeti il controllo.
failures-cutover-stale-plan = I file di Ensemblr 0.2 sono cambiati dopo la revisione. Controllali di nuovo prima di applicare il piano.
failures-cutover-unsafe-source = Il percorso della cartella di Ensemblr 0.2 non è sicuro. Scegli un’altra cartella.
failures-cutover-scan = Ensemblr non ha potuto verificare l’installazione 0.2. Trovi il motivo nel log del demone.
failures-cutover-apply = Ensemblr non ha potuto completare l’aggiunta. I file della versione 0.2 restano al loro posto. Per i dettagli, consulta il registro del demone.

# Toast: a request the daemon couldn't take.
failures-request-invalid = Il demone non ha accettato la richiesta. Aggiorna insieme app e demone.
failures-internal = Si è verificato un errore nel demone. Trovi i dettagli nel log.
failures-unknown-project = Il progetto non c’è più.
failures-unknown-workspace = Lo spazio di lavoro non c’è più.
failures-workspace-busy = Lo spazio di lavoro è impegnato in un’altra operazione. Riprova quando termina.
failures-no-live-workspace = Lo spazio di lavoro non ha un worktree.
failures-already-archived = Lo spazio di lavoro è già archiviato.
failures-not-archived = Lo spazio di lavoro non è archiviato.
failures-not-merged = La pull request o richiesta di merge di quello spazio di lavoro non è stata ancora unita, quindi non c’è nulla da cui continuare.
# Toast: $files names up to three files, then how many more.
failures-uncommitted-overwrite = Continuando sovrascriveresti le modifiche senza commit a { $files }. Fai un commit o scartale, poi riprova.
failures-capture-failed = Impossibile conservare il lavoro dello spazio di lavoro. Nessun elemento è stato rimosso.
failures-project-has-locked-workspaces = Il progetto contiene ancora spazi di lavoro archiviati e bloccati ({ $count }).
failures-workspace-locked = Questo spazio di lavoro archiviato è bloccato.
failures-project-has-workspaces = { $count ->
    [one] Il progetto ha ancora { $count } spazio di lavoro attivo.
   *[other] Il progetto ha ancora { $count } spazi di lavoro attivi.
}

# Part of a sentence naming changed files, when none are known.
failures-files-none = alcuni file
# Two or three files: $first is the comma-joined leading files, $last the final one.
failures-files-and = { $first } e { $last }
# More files than are named: $shown is the comma-joined files, $rest how many more.
failures-files-more = { $shown } e altri { $rest }

# Toast: a place on disk that doesn't suit. $path is a path.
failures-not-a-repository = { $path } non è un repository Git.
failures-not-repository-root = Apri la directory principale del checkout: { $root }.
failures-path-exists = { $path } esiste già.
failures-settings-unparseable = { $path } non è valido.
failures-forbidden-place = { $path } appartiene a Ensemblr 0.2 o a Concierge.
failures-forge-cli-unavailable = { $forge ->
    [gitlab] La CLI di GitLab (glab) non è installata o richiede l’accesso.
   *[other] La CLI di GitHub (gh) non è installata o richiede l’accesso.
}
failures-forge-cli-failed = { $forge ->
    [gitlab] Errore della CLI di GitLab. Esegui glab auth status per vedere il motivo.
   *[other] Errore della CLI di GitHub. Esegui gh auth status per vedere il motivo.
}

failures-git-failed = Il comando git non è riuscito. Trovi l’output nel log del demone.
failures-branch-not-found = Il branch { $branch } non esiste.
failures-branch-checked-out-workspace = { $branch } è già attivo in un altro spazio di lavoro.
failures-branch-checked-out-root = { $branch } è attivo nella cartella del progetto. Passa a un altro branch in quella cartella, oppure crea un nuovo branch da questo.
failures-branch-checked-out-elsewhere = { $branch } è attivo in { $path }. Passa a un altro branch, rimuovi il worktree oppure crea un nuovo branch da questo.
failures-branch-exists = Esiste già un branch { $branch }.
failures-branch-pinned = { $branch } è stato creato fuori da questo spazio di lavoro e mantiene il suo nome.
failures-invalid-branch-name = { $branch } non è un nome di branch valido.
failures-base-branch-missing = Il progetto non ha un branch di base da cui partire.
failures-pull-request-not-found = La pull request o richiesta di merge n. { $number } non esiste.
failures-fork-asks = Questa richiesta proviene da un repository che non è tuo. Ensemblr chiede conferma prima di eseguirne il codice.
failures-issue-not-found = L’issue n. { $number } non esiste.
failures-issue-not-open = L’issue n. { $number } non è più aperta e senza assegnatario in questo repository.
failures-not-nameable = Hai scelto tu il nome di questo spazio di lavoro, quindi gli agenti non lo modificano.

# Toast: why a name was refused.
failures-name-empty = Inserisci un nome.
failures-name-too-long = Il nome supera il limite di 64 caratteri.
failures-name-leading-dot = Il nome non può iniziare con un punto.
failures-name-disallowed = Usa lettere, cifre, spazi, punti, trattini e trattini bassi nel nome.

# Toast: agents and their chats.
failures-chat-closed = La chat è chiusa.
# $model is a model name.
failures-unknown-model = Nessun agente esegue il modello { $model }.
# $harness is a Harness's name.
failures-harness-unavailable = { $harness } non è disponibile.
failures-chat-not-running = La chat non è in esecuzione.
failures-model-on-other-harness = { $model } funziona con { $harness }.
failures-branch-unsupported = { $harness } non può creare un ramo della chat.
failures-branch-point-missing = Non c’è un prompt da cui creare il ramo.
failures-harness-timed-out = { $harness } non ha risposto in tempo. Riprova.
failures-no-reset-waiting = Non si sa quando si ripristinerà il limite di richieste.
failures-update-in-progress = Ensemblr sta installando un aggiornamento. Riprova a inviare il messaggio tra poco.
failures-turn-running = Attendi che l’agente finisca il turno.
failures-unknown-prompt = La domanda ha già ricevuto una risposta.
failures-invalid-reply = Le risposte non corrispondono alle domande.

# The composer's strip when a Harness refused a change to a Session setting, with the value asked for.
failures-change-refused-value = { $harness } non ha accettato { $setting ->
    [model] il modello
   *[thinking] il livello di ragionamento
} { $value }.
# The same, when the value isn't known.
failures-change-refused = { $harness } non ha accettato la modifica { $setting ->
    [model] del modello
   *[thinking] del livello di ragionamento
}.

failures-move-moving = Questo Workspace è in fase di spostamento.
failures-move-refused = Non è stato possibile spostare il Workspace.
failures-fleet-not-joined = Questo computer non fa parte di una Fleet.
failures-fleet-keyring = Il portachiavi di questo computer non può conservare la sua chiave della Fleet.
failures-fleet-unknown-member = La Fleet non ha un membro del genere.
