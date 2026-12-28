## Issue pickup in Repository → Scripts (ADR 0275): its rows, its Add and Edit dialog, the ready marker's menu and a run's record. Tracker names, branches, Workspace names, spans and file names stay as written.

# The section's title.
pickup-title = Presa in carico delle issue
# What the section is for.
pickup-intro = Avvia agenti per le issue pronte.
pickup-empty = Questo progetto non prende in carico issue.
pickup-loading = Lettura delle prese in carico…
# Button that opens the dialog for a new pickup.
pickup-add = Aggiungi presa in carico
pickup-edit = Modifica
# Menu item of a row.
pickup-remove = Rimuovi…
# Menu item on a pickup the Workspace removes: puts the block back.
pickup-keep = Mantieni
# Button that opens the menu of statuses and labels.
pickup-choose = Scegli
# Tooltip of a row's ⋯ button.
pickup-more = Altro
# A refused write: somebody else changed settings.toml meanwhile.
pickup-file-changed = Il file è cambiato dopo la lettura, quindi non è stato salvato nulla. Ripeti la modifica.
pickup-file-unwritable = Non è stato salvato nulla. Scrivendo si perderebbe qualcosa in settings.toml, quindi modifica direttamente il file.

# The card of teams and projects whose issues are picked up.
pickup-scope-title = Issue da
pickup-scope-linear-teams = Team Linear
pickup-scope-linear-teams-hint = Determina anche quali issue Linear mostra qui il backlog.
pickup-scope-linear-teams-all = Tutti i team di questi progetti
pickup-scope-linear-projects = Progetti Linear
pickup-scope-linear-projects-all = Tutti i progetti di questi team
pickup-scope-kaneo-projects = Progetti Kaneo
# A list of teams or projects with nothing in it. $tracker is Linear or Kaneo.
pickup-scope-none = Nessuno: le issue di { $tracker } non vengono prese in carico
pickup-scope-add-team = Aggiungi team
pickup-scope-add-linear-project = Aggiungi progetto Linear
pickup-scope-add-kaneo-project = Aggiungi progetto Kaneo
# Tooltip of a chip's × button. $name is the team or project.
pickup-scope-remove-tip = Rimuovi { $name }
# Under a list that the Workspace changes. $entries is the list on the base branch.
pickup-scope-merged = Sul branch di base: { $entries }
pickup-scope-merged-none = Sul branch di base: nessuno
# Under a list of the file that isn't used, because the user picked links for the tracker in Repository → Issues. $tracker is Linear or Kaneo.
pickup-scope-picked = Non usato: vale invece la scelta fatta per { $tracker } in { settings-pane-issues }.
pickup-scope-from-app = Scelto in { settings-pane-issues }.
# Tooltip of a chip no connected account knows.
pickup-scope-unknown = Nessun account connesso conosce questo elemento.
# Same as English.
pickup-scope-repository = Repository

# Before the ready status or label of a row, which follows it.
pickup-row-marked = Issue contrassegnate
# $active is how many picked-up Sessions are at work, $limit how many are allowed.
pickup-row-at-work = { $active } su { $limit } al lavoro
# $limit is the most Sessions at once, 1 to 10.
pickup-row-at-most = Al massimo { $limit } alla volta
pickup-row-batched = Una sessione per tutte le issue pronte
pickup-row-unbatched = Una sessione per ogni issue
# $ago is a span such as 4m. $started and $left are counts of issues.
pickup-row-latest = Ultima volta { $ago } fa: { $started } avviate, { $left } escluse
# $ago is a span such as 4m.
pickup-row-latest-none = Ultima volta { $ago } fa: nessuna issue era pronta
pickup-row-latest-checked = Ultima volta { $ago } fa: controllata l’archiviazione
pickup-row-changed = Lo stato o il prompt è cambiato dall'attivazione. Controlla e riattiva la presa in carico.
# Under a pickup that is off because what is picked under Repository → Issues is no longer what it was when the user turned it on.
pickup-row-links-changed = La scelta fatta in { settings-pane-issues } è cambiata dall'attivazione. Controllala e riattiva la presa in carico.
pickup-repository-changed = All'attivazione le issue arrivavano da { $approved }. Ora arrivano da { $now }. Riattiva la presa in carico per usarlo.
pickup-repository-gone = All'attivazione le issue arrivavano da { $approved }. Ora non viene letto nessun repository. Riattiva la presa in carico.
pickup-repository-new = All'attivazione non veniva letto nessun repository. Ora le issue arrivano da { $now }. Riattiva la presa in carico per usarlo.
pickup-row-not-merged = Merge non eseguito
# Over the keys the Workspace changes. $branch is the Workspace's branch.
pickup-row-after-merge = Dopo il merge di { $branch }:
# A pickup the Workspace removes. $branch is its branch.
pickup-row-removed = { $branch } la rimuove. Continua a essere eseguita fino al merge.
# Tooltip of the switch of a pickup that isn't merged.
pickup-row-switch-not-merged = Esegui prima il merge: viene eseguito solo ciò che è sul branch di base.

pickup-skip-linear = Le issue Linear non vengono prese in carico: indica almeno un team o un progetto.
pickup-skip-kaneo = Le issue Kaneo non vengono prese in carico: indica almeno un progetto.
# $tracker is Linear or Kaneo. The pick made in Repository → Issues is damaged on that Machine.
pickup-skip-links-unreadable = Le issue di { $tracker } non vengono prese in carico: non è possibile leggere la scelta fatta in { settings-pane-issues }.
# $key is a Linear team's key.
pickup-skip-team-ambiguous = { $key } identifica un team in più organizzazioni Linear, quindi viene ignorato. Scegli il team corretto dall'elenco.
# $key is a Kaneo project's key.
pickup-skip-project-ambiguous = { $key } identifica un progetto in più organizzazioni Kaneo, quindi viene ignorato. Scegli il progetto corretto dall'elenco.
pickup-forge-unknown = Impossibile identificare la forge del repository. Se usi solo Linear o Kaneo, imposta git.forge = "none".
pickup-skip-unknown-link = Nessun account { $tracker } collegato ha { $name }, quindi da lì non viene presa in carico nessuna issue.
pickup-skip-unknown-marker = Non esiste un'etichetta o uno stato aperto di nome { $marker } ({ $trackers }), quindi nessuna issue è pronta.

pickup-form-add-title = Aggiungi una presa in carico delle issue
# $name is the pickup.
pickup-form-edit-title = Modifica { $name }
pickup-form-name = Nome
pickup-form-status = Stato di disponibilità
pickup-form-label = Etichetta di disponibilità
pickup-form-status-or-label = Stato o etichetta di disponibilità
# Same as English.
pickup-form-prompt = Prompt
pickup-form-prompt-hint = Il link dell'issue viene aggiunto dopo.
# Field label: how often it looks for issues.
pickup-form-every = Ogni
# Field label: the most Sessions at once.
pickup-form-at-most = Al massimo
# After the At most field.
pickup-form-at-most-unit = issue alla volta
pickup-form-at-most-unit-batched = sessioni alla volta
pickup-form-batch = Prendi insieme le issue pronte
pickup-form-batch-help = Una sola sessione prende tutte le issue pronte, fino a { $count } alla volta.
# $workspace is the Workspace whose settings.toml is written.
pickup-form-saved-in = Salvato in { $workspace }. Si applica dopo il merge di quel branch.
pickup-form-turns-off = Si disattiva al merge, finché non la riattivi.
pickup-form-stale = Il file è cambiato da quando hai aperto questa finestra. Chiudila e riaprila.
pickup-form-add = Aggiungi
pickup-form-save = Salva
pickup-form-saving = Salvataggio…

pickup-problem-name = Usa lettere, cifre e trattini, al massimo 64 caratteri.
pickup-problem-name-taken = Un'altra automazione ha questo nome.
pickup-problem-marker = Scrivi lo stato o l'etichetta.
pickup-problem-prompt = Scrivi un prompt.
pickup-problem-goal = Un prompt non può essere un comando /goal. Solo tu puoi impostare un obiettivo.
pickup-problem-every = Scrivi un numero intero e s, m o h, ad esempio 15m.
pickup-problem-every-short = L'intervallo minimo è 1m.
pickup-problem-at-most = Scrivi un numero da 1 a 10.

# A group of the ready marker's menu. $forge is GitHub or GitLab.
pickup-choices-labels = Etichette di { $forge }
pickup-choices-reading = Lettura degli stati…
pickup-choices-reading-labels = Lettura delle etichette…
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-choices-failed = Non è possibile leggere { $tracker } ora. Puoi comunque digitare il nome.
pickup-choices-no-team = Indica prima un team.
pickup-choices-no-project = Indica prima un progetto.
# $tracker is Linear or Kaneo. Every link was removed under Repository → Issues, which counts instead of the file.
pickup-choices-none-picked = Le issue di { $tracker } non vengono prese in carico: non è stato scelto nulla in { settings-pane-issues }.
pickup-choices-no-status = { $tracker } non ha uno stato aperto con questo nome.
pickup-choices-no-label = { $tracker } non ha un'etichetta con questo nome.
# $teams is a list of team or project keys.
pickup-choices-partly = Non presente in tutti i team: manca in { $teams }.
pickup-choices-partly-projects = Non presente in tutti i progetti: manca in { $projects }.

pickup-remove-title = Rimuovere { $name }?
# $workspace is the Workspace whose settings.toml is written.
pickup-remove-body = Viene rimossa dal settings.toml di { $workspace }. La presa in carico continua fino al merge di quel branch.
pickup-remove-body-unmerged = Viene rimossa dal settings.toml di { $workspace }.
pickup-remove-ok = Rimuovi

pickup-run-show = Mostra esecuzione
# $name is the pickup.
pickup-run-title = Ultima esecuzione di { $name }
pickup-run-started = Avviate
pickup-run-left-out = Escluse
# A reason issues were left out; their identifiers follow it.
pickup-run-taken = Ha già uno spazio di lavoro
pickup-run-over-limit = Oltre il limite
# $reason says why.
pickup-run-not-created = Il suo spazio di lavoro non è stato creato: { $reason }
pickup-run-interrupted = Interrotta prima dell'avvio
# After the first identifiers of a long list.
pickup-run-more = e altre { $count }
pickup-run-more-left-out = { $count ->
        [one] È stata esclusa ancora { $count } issue.
        [many] Sono state escluse altre { $count } issue.
       *[other] Sono state escluse altre { $count } issue.
    }
pickup-run-none-ready = Nessuna issue era pronta.
pickup-run-archive-check = Controllato se gli spazi di lavoro finiti si possono archiviare. Le nuove issue aspettano l’intervallo.
pickup-run-looking = Ricerca delle issue pronte…
# After an issue whose agent never started. $reason says why.
pickup-run-not-started = Il suo agente non si è avviato: { $reason }
pickup-run-starting = Avvio del suo agente…
# Where an issue's Workspace name would be once it is gone.
pickup-run-gone = Spazio di lavoro rimosso
pickup-run-archived = { $workspace } (archiviato)
pickup-run-not-connected = Accesso a { $tracker } non effettuato lì.
pickup-run-truncated = { $tracker } ha più issue di quante ne legga una singola esecuzione.
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-run-unread = Impossibile leggere { $tracker }.
# $tool is gh or glab.
pickup-run-unread-missing = Impossibile leggere { $tracker }: { $tool } non è installato.
pickup-run-unread-signed-out = Impossibile leggere { $tracker }: l'accesso a { $tool } non è stato effettuato.
pickup-run-unread-limited = Impossibile leggere { $tracker }: sta limitando le richieste.