## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Migra da Ensemblr 0.2

# Closes the review.
cutover-close = Chiudi

# Copies the review as a text report.
cutover-copy-report = Copia rapporto

# Button that runs the reviewed plan.
cutover-run = Avvia migrazione

# Leaves a review with nothing left to run.
cutover-done = Fine

# Shown while the old installation is scanned.
cutover-scanning = Verifica dell’installazione esistente…

# Shown while the plan runs.
cutover-applying = Migrazione degli elementi verificati…

# Headline when the plan is ready.
cutover-ready = Pronto per la migrazione

# Explains the ready plan.
cutover-ready-detail = Controlla ogni voce. «Avvia migrazione» applica questo piano. Se l’origine cambia, Ensemblr si ferma prima di scrivere.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Chiudi Ensemblr 0.2 prima di continuare.

# Explains the blocked state.
cutover-blocked-detail = Ensemblr ripeterà il controllo dopo la chiusura della vecchia app e del suo demone.

# Headline when there is nothing to move.
cutover-empty = Niente da migrare

# Explains the empty state.
cutover-empty-detail = Nelle cartelle di Ensemblr 0.2 non ci sono progetti, spazi di lavoro o sessioni riprendibili.

# Headline when the scan failed.
cutover-failed = Ensemblr non ha potuto verificare l’installazione esistente.

# Headline after the plan ran.
cutover-applied = Migrazione completata

# Headline when everything was already moved.
cutover-repeated = Tutto era già presente

# Button that scans again.
cutover-try-again = Verifica di nuovo

# Why a ready plan can't run yet, beside its button.
cutover-only-release = La migrazione richiede una build del canale Release.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = In attesa del demone di Ensemblr.

# How to go back to Ensemblr 0.2 after cutover.
cutover-rollback = I file di Ensemblr 0.2 sono nella posizione originale. Per tornare indietro, chiudi questa versione e riapri la 0.2.

# The place items move from; a product name.
# Same as English.
cutover-source = Ensemblr 0.2

# The place items move to: this Release build; a channel name.
# Same as English.
cutover-destination = Release

# Summary row label.
cutover-projects = Progetti

# Summary row label.
cutover-workspaces = Spazi di lavoro

# Summary row label.
cutover-sessions = Sessioni riprendibili

# Summary row label: items left behind.
cutover-skipped = Rimasti in Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = Non migrati

# A row's verdict before a run: the item will be moved.
cutover-adopt = Da migrare

# A row's verdict once cutover ran.
cutover-adopted = Migrati

# A row's verdict: the item is already here.
cutover-already-present = Già presenti

# The summary's labels, read after their number: "3 will move".
cutover-already-present-count = già presente

cutover-skipped-count = rimasto nella 0.2

# The summary's two rows: what the scan found, and what happens to it.
cutover-found = Trovati

cutover-outcome = Esito

cutover-not-migrated-count = non migrato

# The summary's label for moved items, after a run: "3 moved".
cutover-adopt-count-moved = migrato

# The summary's label for items that will move, before a run: "3 will move".
cutover-adopt-count-will = da migrare

# The noun after a number of Projects in the summary; singular.
cutover-project-one = Progetto

# The noun after a number of Projects in the summary; plural.
cutover-project-other = Progetti

# The noun after a number of Workspaces in the summary; singular.
cutover-workspace-one = Spazio di lavoro

# The noun after a number of Workspaces in the summary; plural.
cutover-workspace-other = Spazi di lavoro

# The noun after a number of resumable Sessions in the summary; singular.
cutover-session-one = sessione riprendibile

# The noun after a number of resumable Sessions in the summary; plural.
cutover-session-other = sessioni riprendibili

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = Migrati { $projects } { $projects ->
        [one] progetto
       *[other] progetti
    }, { $workspaces } { $workspaces ->
        [one] spazio di lavoro
       *[other] spazi di lavoro
    } e { $sessions } { $sessions ->
        [one] sessione riprendibile
       *[other] sessioni riprendibili
    }.

# A kind of data cutover doesn't move.
cutover-not-migrated-board = Colonne e ordine della bacheca
cutover-not-migrated-pins = Spazi di lavoro fissati
cutover-not-migrated-chat-tabs = Schede della chat aperte e relativo ordine
cutover-not-migrated-ui-preferences = Preferenze di finestra e interfaccia

# One kind of data not moved, whose count Ensemblr 0.2 never kept; singular. Shown after a number of kinds.
cutover-not-counted-one = un altro tipo non migrato, quantità sconosciuta

# The same, plural.
cutover-not-counted-other = altri tipi non migrati, quantità sconosciuta

# A row's count when Ensemblr 0.2 kept none.
cutover-observed-unknown = Non conteggiato in Ensemblr 0.2

# A row's count in Ensemblr 0.2. { $count } is a number.
cutover-observed-count = Trovati { $count } in Ensemblr 0.2

# Why an item is left in Ensemblr 0.2.
cutover-skip-unsafe-path = Percorso non sicuro
cutover-skip-missing = Il percorso non esiste più
cutover-skip-not-directory = Serve una cartella
cutover-skip-not-repository = Nessun repository Git supportato
cutover-skip-broken-worktree = Worktree Git danneggiato
cutover-skip-branch-collision = Branch già usato da un altro spazio di lavoro
cutover-skip-session-collision = La sessione appartiene già a un altro spazio di lavoro
cutover-skip-malformed-config = Impossibile leggere la configurazione in sicurezza

# A Harness's name; product names, keep as is.
# Same as English.
cutover-harness-claude-code = Claude Code
# Same as English.
cutover-harness-codex = Codex
# Same as English.
cutover-harness-pi = Pi
cutover-harness-fake = Agente di test

# A skipped item 0.2's files don't name.
cutover-unreadable-item = Elemento illeggibile
