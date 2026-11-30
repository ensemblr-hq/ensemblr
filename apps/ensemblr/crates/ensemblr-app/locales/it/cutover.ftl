## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Migra da Ensemblr 0.2

# Closes the review.
cutover-close = Non ora

# Copies the review as a text report.
cutover-copy-report = Copia rapporto

# Button that runs the reviewed plan.
cutover-run = Applica

# Leaves a review with nothing left to run.
cutover-done = Fine

# Shown while the old installation is scanned.
cutover-scanning = Verifica dell’installazione esistente…

# Shown while the plan runs.
cutover-applying = Migrazione degli elementi verificati…

# Headline when the plan is ready.
cutover-ready = Pronto per la migrazione

# Explains the ready plan.
cutover-ready-detail = Controlla il piano prima di applicarlo. Se cambia qualcosa, esamina il nuovo piano prima di continuare.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 è ancora in esecuzione

# Explains the blocked state.
cutover-blocked-detail = Chiudi Ensemblr 0.2 e arresta il suo demone, poi controlla di nuovo.

# Headline when there is nothing to move.
cutover-empty = Niente da migrare

# Explains the empty state.
cutover-empty-detail = Puoi applicare il piano per terminare la revisione di questa cartella.

# Headline when the scan failed.
cutover-failed = Ensemblr non ha potuto completare la revisione

# Headline after the plan ran.
cutover-applied = Migrazione completata

# Headline when everything was already moved.
cutover-repeated = Non sono stati acquisiti nuovi progetti, spazi di lavoro o sessioni.

# Button that scans again.
cutover-try-again = Verifica di nuovo

# Why a ready plan can't run yet, beside its button.
cutover-only-release = La migrazione richiede una build del canale Release.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = In attesa del demone di Ensemblr.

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

cutover-root-title = Conferma la cartella degli spazi di lavoro

cutover-root-detail = Conferma la cartella usata da Ensemblr 0.2. Se ne scegli un’altra, la versione 0.2 continuerà a usare quella precedente.

cutover-environment-root = Una variabile d’ambiente imposta questa cartella.

cutover-before-apply = Le modifiche iniziano quando scegli Applica. Ensemblr lascia intatti il database della versione 0.2 e i file degli spazi di lavoro. Chiudi la versione 0.2 e arresta il suo demone prima di continuare.

cutover-linux-settings = Su Linux, entrambe le versioni di Ensemblr usano lo stesso file di configurazione.

cutover-confirm-root = Conferma cartella

cutover-change-root = Scegli un’altra cartella

cutover-review-root = Cambia cartella

cutover-root-missing = Ensemblr non ha trovato questa cartella. Ripristinala prima di confermarla.

cutover-root-changed = La cartella è stata sostituita durante l’applicazione del piano. Confermala di nuovo ed esamina il nuovo piano.

cutover-evidence = Ensemblr non ha potuto controllare una parte dell’installazione 0.2. Conferma la cartella per verificare cosa si può acquisire.

cutover-review-again = Alcune modifiche potrebbero essere già state applicate. Puoi ripetere il controllo ed esaminare un nuovo piano in sicurezza.

cutover-decline = Non proporre più

cutover-decline-title = Non proporre più questa revisione?

cutover-decline-detail = Puoi ancora aprirla dal menu dell’app o dalla tavolozza dei comandi con «Migra da Ensemblr 0.2…».

cutover-decline-confirm = Non proporre più

cutover-cancel = Annulla

cutover-settings = Impostazioni

cutover-settings-shared = Le impostazioni esistenti sono già in uso.

cutover-settings-run-later = Script, comandi e percorsi di eseguibili importati possono essere usati più avanti per avviare programmi. Controlla i valori prima di applicare il piano.

cutover-settings-imported = Impostazioni da importare

cutover-settings-kept = Impostazioni già definite

cutover-settings-skipped = Impostazioni da ignorare

cutover-settings-managed = Impostazione gestita. Configurala separatamente in questa versione.

cutover-settings-invalid = Questa versione non può usare questo valore.

cutover-settings-conflict = In conflitto con un’impostazione già in uso.

cutover-found-summary = { $projects } { $projects ->
        [one] Progetto
       *[other] Progetti
    } · { $workspaces } { $workspaces ->
        [one] Spazio di lavoro
       *[other] Spazi di lavoro
    } · { $sessions } { $sessions ->
        [one] sessione riprendibile
       *[other] sessioni riprendibili
    }

cutover-outcome-summary = { $adopt } { $tense ->
        [applied] { $adopt ->
            [one] migrato
           *[other] migrati
        }
       *[review] da migrare
    } · { $present } { $present ->
        [one] già presente
       *[other] già presenti
    } · { $skipped } { $skipped ->
        [one] rimasto nella 0.2
       *[other] rimasti nella 0.2
    } · { $omitted } { $omitted ->
        [one] non migrato
       *[other] non migrati
    }{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } altro tipo non migrato, quantità sconosciuta
       *[other] { " · " }{ $unknown } altri tipi non migrati, quantità sconosciuta
    }

cutover-settings-imported-done = Impostazioni importate

cutover-settings-skipped-done = Impostazioni ignorate
