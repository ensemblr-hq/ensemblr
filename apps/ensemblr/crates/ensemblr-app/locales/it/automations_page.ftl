automations-page-add = Aggiungi
automations-page-add-pickup = Presa in carico delle issue…
automations-page-add-command = Comando programmato…
automations-page-add-pickup-button = Aggiungi presa in carico
automations-page-add-command-button = Aggiungi comando programmato
automations-page-add-own = O aggiungine di tuoi
automations-page-factory = Configura la factory
automations-page-add-factory = Configura la factory
automations-page-factory-button = Configura
automations-page-factory-body = Gli agenti smistano le tue issue e aprono una pull request per ognuna che è pronta. La configurazione apre una chat in un nuovo spazio di lavoro con il messaggio già scritto: invialo, fai il merge del branch e poi attiva qui le prese in carico.
automations-page-creating = Creazione dello spazio di lavoro…
automations-page-runs-on = Eseguito su
automations-page-use-default = Usa la macchina predefinita ({ $machine })
automations-page-not-cloned-there = Non clonato lì
automations-page-change-default = Cambia macchina predefinita…
automations-page-line-follows = Usa la tua macchina predefinita. Puoi sceglierne un’altra solo per questo repository.
automations-page-line-own = Scelta solo per questo repository. La tua predefinita è { $machine }.
automations-page-line-own-alone = Scelta solo per questo repository.
automations-page-line-no-remote = Senza un remoto git, questo repository usa sempre la macchina predefinita.
automations-page-line-no-remote-elsewhere = Senza un remoto git, questo repository usa sempre la macchina predefinita. { $machine } non ce l’ha, quindi non viene eseguito nulla.
automations-page-line-same-issues = { $first } e { $second } prendono le stesse issue, ma { $second } viene eseguito su { $machine }. Non parte niente di nuovo finché entrambi non sono sulla stessa macchina.
automations-page-line-stopping-shared = { $count ->
        [one] Parte su { $to } quando { $from } avrà finito il lavoro sulle issue che questo repository condivide.
       *[other] Parte su { $to } quando { $from } avranno finito il lavoro sulle issue che questo repository condivide.
    }
automations-page-line-no-fleet = Eseguito su questa macchina.
automations-page-line-outside = { $machine } non è nella tua flotta. Esegue ciò che attivi qui, qualunque scelta tu faccia per le altre.
automations-page-line-none = Nessuna macchina scelta: non viene eseguito nulla.

# Under Runs on: the Machine the user chose for this repository alone was removed from the Fleet.
automations-page-line-removed = La macchina scelta per questo repository non è più nella tua flotta. Scegline un’altra.
automations-page-line-unreachable = { $machine } non è raggiungibile. Potrebbe ancora eseguire automazioni.
automations-page-line-outdated = { $machine } richiede un aggiornamento di Ensemblr per eseguirlo.
automations-page-line-stopping = { $count ->
        [one] Parte su { $to } quando { $from } avrà finito il lavoro qui.
       *[other] Parte su { $to } quando { $from } avranno finito il lavoro qui.
    }
automations-page-line-asking = { $machine } interroga prima la flotta, poi parte.
automations-page-line-not-cloned = Questo repository non è su { $machine }. Crea lì uno spazio di lavoro per clonarlo.
automations-page-new-workspace = Nuovo spazio di lavoro
automations-page-issues-from = Issue da
automations-page-edit-in-issues = Modifica in Issue
# Same as English.
automations-page-source = { $names } · { $tracker }
automations-page-pickups = Prese in carico delle issue
automations-page-commands = Comandi programmati
automations-page-marked = Issue contrassegnate come { $marker }
automations-page-not-merged = Non unita. Fai commit e merge di { $workspace }, poi attivala.
automations-page-open = Apri { $workspace }
automations-page-off = Disattivata. Attivala per eseguirla.
automations-page-off-no-machine = Disattivata. Scegli prima una macchina.
automations-page-off-connecting = Disattivata. Connessione a { $machine }.
automations-page-off-unreachable = Disattivata.
automations-page-off-outdated = Disattivata. { $machine } richiede un aggiornamento.
automations-page-off-not-cloned = Disattivata. Questo repository non è su { $machine }.
automations-page-command-changed = Il comando è cambiato. Controllalo, poi attiva l'automazione.
automations-page-prompt-changed = Stato o prompt cambiati. Controlla, poi attiva l'automazione.
automations-page-links-changed = I collegamenti alle issue sono cambiati. Controllali sopra, poi attiva l'automazione.
automations-page-repository-changed = Il repository è cambiato. Controlla, poi attiva l'automazione.
automations-page-no-machine = Nessuna macchina scelta.
automations-page-connecting = Connessione a { $machine }.
automations-page-unreachable = { $machine } non è raggiungibile.
automations-page-outdated = { $machine } richiede un aggiornamento.
automations-page-waiting = In attesa dell’arresto di { $machines }.
automations-page-held = In attesa: vedi «Eseguito su».
automations-page-not-cloned = Questo repository non è su { $machine }.
automations-page-signed-out = { $machine } non ha effettuato l’accesso a { $tracker }.
automations-page-signed-out-command = { $machine } non ha effettuato l’accesso a { $tracker }. Esegui questo su { $machine }:
automations-page-connect = Connetti { $tracker }
automations-page-cli-missing = { $cli } non è installato su { $machine }.
automations-page-install-cli = Installa { $cli }
automations-page-no-source = Nessuna issue da prendere: non c’è nulla di collegato.
automations-page-link-issues = Collega issue
automations-page-unknown-marker = Nessuno stato o etichetta si chiama { $marker }.
automations-page-failed = Non riuscito { $ago } fa.
automations-page-failed-exit = Non riuscito { $ago } fa: uscita { $code }.
automations-page-failed-reason = Non riuscito { $ago } fa: { $reason }
automations-page-running = In esecuzione da { $span }.
automations-page-started = { $ago } fa: { $count ->
    [one] avviata { $count }
   *[other] avviate { $count }
}
automations-page-none-ready = { $ago } fa: nessuna issue pronta
automations-page-checked = { $ago } fa: controllo per l’archiviazione
automations-page-next = Prossima tra { $span }
automations-page-edit = Modifica…
automations-page-show-run = Mostra esecuzione
automations-page-runs = Esecuzioni…
automations-page-took = Durata { $span }
automations-page-remove-body = Questa azione la rimuove dal settings.toml di { $workspace }. Resta attiva fino al merge di quel branch.
automations-page-remove-body-new = Questa azione la rimuove dal settings.toml in un nuovo spazio di lavoro. Resta attiva fino al merge di quel branch.
automations-page-form-command-title = Aggiungi un comando programmato
automations-page-form-command = Comando
automations-page-form-timeout = Si ferma dopo
automations-page-form-save-in = Salva in
automations-page-form-new-workspace = Nuovo spazio di lavoro
automations-page-form-next = Poi: fai commit e merge del branch e attivala qui.
automations-page-form-next-in = Poi: fai commit e merge di { $workspace } e attivala qui.
automations-page-form-again = Poi: fai commit e merge del branch e riattivala qui. Fino ad allora resta disattivata.
automations-page-form-again-in = Poi: fai commit e merge di { $workspace } e riattivala qui. Fino ad allora resta disattivata.
automations-page-problem-command = Scrivi un comando.
automations-page-problem-timeout = Scrivi un numero intero e s, m o h, ad esempio 1h.
automations-page-busy = È in corso la creazione di uno spazio di lavoro di questo repository. Riprova tra poco.
# In Edit, when the merged block changed under the dialog.
automations-page-form-base-changed = { $name } è cambiata nel branch di base dopo l’apertura di questa finestra. Non è stato salvato nulla. Salva di nuovo per sostituire la modifica con la tua versione.
# In Edit, when the Workspace saved in holds neither the merged block nor the one shown.
automations-page-form-other-block = { $workspace } contiene un’altra versione di { $name }. Non è stato salvato nulla. Salva invece in Nuovo spazio di lavoro.
# After Remove or Keep, when its Workspace went meanwhile.
automations-page-target-gone = { $workspace } è stato archiviato o rimosso, quindi non è stato modificato nulla.
automations-page-at-once = Issue in contemporanea
automations-page-at-once-line = Su quante issue di un repository lavora una macchina.
automations-page-repositories = Repository
automations-page-cant-run = Impossibile eseguire. { $cause }
automations-page-failing = In errore
automations-page-at-work = { $count } al lavoro
automations-page-turned-off = Disattivate
automations-page-idle = Inattive
automations-page-missing = Impossibile raggiungere { $machines }. Mancano i repository presenti solo lì.
automations-page-none = Nessun repository ha ancora automazioni.
automations-page-none-hint = Aggiungine una nella pagina Automazioni di un repository.
automations-page-runs-title = Esecuzioni di { $name }
automations-page-runs-reading = Lettura delle esecuzioni…
automations-page-runs-kept = Vengono conservate le ultime 50 esecuzioni.
automations-page-runs-log = Mostra log
automations-page-today = Oggi
automations-page-yesterday = Ieri
automations-page-runs-span = Da { $from } a { $to }
automations-page-runs-empty =
    { $count ->
        [one] { $count } esecuzione, nessuna issue era pronta
       *[other] { $count } esecuzioni, nessuna issue era pronta
    }
automations-page-runs-started = Avviate: { $count }
automations-page-runs-left-out = { $count ->
        [one] { $count } issue saltata
       *[other] { $count } issue saltate
    }
automations-page-runs-ended = { $outcome }: { $reason }
automations-page-source-file = { $names } · { $tracker } · da `settings.toml`
automations-page-source-own = { $names } · { $tracker } · la tua lista
automations-page-stopped = Ferma: vedi «Eseguito su».
automations-page-cant-run-see = Impossibile eseguire: aprilo per vedere perché
automations-page-signed-out-skipped = { $machine } non ha effettuato l’accesso a { $tracker }, quindi le sue issue vengono saltate.
automations-page-signed-out-skipped-command = { $machine } non ha effettuato l’accesso a { $tracker }, quindi le sue issue vengono saltate. Esegui questo su { $machine }:
automations-page-cli-missing-skipped = { $cli } non è installato su { $machine }, quindi le issue di { $tracker } vengono saltate.
automations-page-repositories-line = Aprine uno per cambiare dove vengono eseguite le sue automazioni.
automations-page-open-automations-of = Apri le automazioni di { $repository }
automations-page-show-all = Mostra tutto
automations-page-show-less = Mostra meno
automations-page-started-of = { $ago } fa: { $started ->
    [one] avviata { $started }
   *[other] avviate { $started }
} su { $count }
automations-page-runs-started-of = Avviate: { $started } su { $count }
automations-page-shares-issues = Prende le stesse issue di { $repository }, che viene eseguito su { $machine }.
automations-page-form-issues-from = Issue da { $sources }
automations-page-form-no-source = Nessuna issue è ancora collegata.
