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
cutover-applying = Aggiunta in corso…

# Headline when the plan is ready.
cutover-ready = Pronto per l’aggiunta

# Explains the ready plan.
cutover-ready-detail = Controlla il piano prima di applicarlo. Se cambia qualcosa, esamina il nuovo piano prima di continuare.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 è ancora in esecuzione

# Explains the blocked state.
cutover-blocked-detail = Chiudi Ensemblr 0.2 e ripeti il controllo.

# Headline when there is nothing to move.
cutover-empty = Niente da aggiungere

# Explains the empty state.
cutover-empty-detail = Puoi applicare il piano per terminare la revisione di questa cartella.

# Headline when the scan failed.
cutover-failed = Ensemblr non ha potuto completare la revisione

# Headline after the plan ran.
cutover-applied = Revisione completata

# Headline when everything was already moved.
cutover-repeated = Non sono stati acquisiti nuovi progetti, spazi di lavoro o sessioni.

# Button that scans again.
cutover-try-again = Verifica di nuovo

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Solo una copia installata di Ensemblr può farlo.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = In attesa del demone di Ensemblr.

# Summary row label.
cutover-projects = Progetti

# Summary row label.
cutover-workspaces = Spazi di lavoro

# Summary row label.
cutover-sessions = Sessioni riprendibili

# Summary row label: items left behind.
cutover-skipped = Rimasti in Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = Non ripreso

# A row's verdict before a run: the item will be moved.
cutover-adopt = Verrà aggiunto

# A row's verdict once cutover ran.
cutover-adopted = Aggiunto

# A row's verdict: the item is already here.
cutover-already-present = Già presenti

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = Aggiunti { $projects } { $projects ->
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

# Heading for confirming the suggested root folder.
cutover-root-title = Conferma la cartella radice

# Why the folder needs confirmation.
cutover-root-detail = Conferma la cartella usata da Ensemblr 0.2. Se ne scegli un’altra, la versione 0.2 continuerà a usare quella precedente.

# Explains why the folder picker is unavailable.
cutover-environment-root = Una variabile d’ambiente imposta questa cartella.

# What Apply changes and what to close before continuing.
cutover-before-apply = Le modifiche iniziano quando scegli Applica. Ensemblr lascia intatti il database della versione 0.2 e i file degli spazi di lavoro. Chiudi Ensemblr 0.2 prima di continuare.

# Explains which root Ensemblr uses after Apply.
cutover-root-after-apply = Dopo aver applicato il piano, Ensemblr userà questa cartella come cartella radice, anche se non c’è nulla da importare.
cutover-fixed-root-recovery = Ensemblr non può usare questa cartella radice. Cambia la variabile d’ambiente che la imposta e riavvia Ensemblr e il suo demone.

# Confirms the proposed folder and checks it.
cutover-confirm-root = Conferma cartella

# Opens the folder picker.
cutover-change-root = Scegli un’altra cartella

# Returns to the root selection step.
cutover-review-root = Cambia cartella

# The proposed folder does not exist.
cutover-root-missing = Ensemblr non ha trovato questa cartella. Ripristinala prima di confermarla.

# The confirmed folder was replaced during Apply.
cutover-root-changed = La cartella è stata sostituita durante l’applicazione del piano.

# Some evidence about the old installation could not be read.
cutover-evidence = Ensemblr non ha potuto controllare una parte dell’installazione 0.2. Conferma la cartella per verificare cosa si può acquisire.

# Recovery when some of the requested changes may already be in place.
cutover-review-again = Alcune modifiche potrebbero essere già state applicate. Puoi ripetere il controllo ed esaminare un nuovo piano in sicurezza.
cutover-root-interrupted = Alcune modifiche potrebbero essere già state applicate. Conferma la cartella e controlla il nuovo piano. Chiudi Ensemblr 0.2 prima di continuare. Il suo database e i file delle tue aree di lavoro restano intatti.

# Opens the confirmation for turning off future offers.
cutover-decline = Non proporre più

# Heading of the permanent decline confirmation.
cutover-decline-title = Non proporre più questa revisione?

# Explains how to open the review manually after declining.
cutover-decline-detail = Puoi ancora aprirla dal menu dell’app o dalla palette dei comandi con «Migra da Ensemblr 0.2…».

# Turns off future offers.
cutover-decline-confirm = Non proporre più

# Closes the permanent decline confirmation.
cutover-cancel = Annulla

# Heading of the settings section.
cutover-settings = Impostazioni

# The same settings file is already in use.
cutover-settings-shared = Entrambe le versioni usano lo stesso file delle impostazioni. Le impostazioni attuali sono già in uso.
cutover-settings-source = File delle impostazioni di Ensemblr 0.2
cutover-settings-destination = File delle impostazioni di questa versione

# Explains why imported executable settings need review.
cutover-settings-run-later = Script, comandi e percorsi di eseguibili importati possono essere usati più avanti per avviare programmi. Controlla i valori prima di applicare il piano.

# Heading for settings that will be imported.
cutover-settings-imported = Impostazioni da importare

# Heading for settings already set in the destination.
cutover-settings-kept = Impostazioni già definite

# Heading for settings the plan will skip.
cutover-settings-skipped = Impostazioni da ignorare

# A managed setting needs separate setup.
cutover-settings-managed = Impostazione gestita. Configurala separatamente in questa versione.

# This version cannot use the value.
cutover-settings-invalid = Questa versione non può usare questo valore.

# An existing setting conflicts with the proposed value.
cutover-settings-conflict = In conflitto con un’impostazione già in uso.

# Counts of Projects, Workspaces and resumable Sessions found.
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

# Counts by outcome before or after Apply.
cutover-outcome-summary = { $adopt } { $tense ->
        [applied] { $adopt ->
            [one] aggiunto
           *[other] aggiunti
        }
       *[review] da aggiungere
    } · { $present } { $present ->
        [one] già presente
       *[other] già presenti
    } · { $skipped } { $skipped ->
        [one] rimasto nella 0.2
       *[other] rimasti nella 0.2
    } · { $omitted } { $omitted ->
        [one] non ripreso
       *[other] non ripresi
    }{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } altro tipo non ripreso, quantità sconosciuta
       *[other] { " · " }{ $unknown } altri tipi non ripresi, quantità sconosciuta
    }

# Heading for settings imported by Apply.
cutover-settings-imported-done = Impostazioni importate

# Heading for settings skipped by Apply.
cutover-settings-skipped-done = Impostazioni ignorate
