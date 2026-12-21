# Same as English.
integrations-kaneo-name = Kaneo
integrations-kaneo-accounts = Account Kaneo
integrations-kaneo-description = Ogni account accede alle tue organizzazioni Kaneo e ai progetti Kaneo.
integrations-kaneo-connect = Collega Kaneo
integrations-kaneo-connect-key = Collega con chiave API
integrations-kaneo-browser = Accedi dal browser
integrations-kaneo-address = Indirizzo Kaneo
integrations-kaneo-address-help = L’indirizzo dove apri Kaneo. Usa HTTPS, tranne per localhost e loopback.
integrations-kaneo-api-address = Indirizzo API (facoltativo)
integrations-kaneo-key = Chiave API
integrations-kaneo-key-help = Crea una chiave in Kaneo: Settings → Account → API Keys.
integrations-kaneo-key-required = Inserisci una chiave API o accedi dal browser.
integrations-kaneo-connected = Collegato
integrations-kaneo-reconnect = Ricollega
integrations-kaneo-reconnect-required = Ricollegamento necessario
integrations-kaneo-unreachable = Non raggiungibile
integrations-kaneo-spec-refused = Specifica rifiutata
integrations-kaneo-disconnect = Scollega
integrations-kaneo-disconnect-body = Scollegare questo account Kaneo ed eliminare le issue memorizzate?
integrations-kaneo-address-invalid = Inserisci un indirizzo HTTPS valido; HTTP solo per localhost o loopback.
integrations-kaneo-spec-notice = In questa istanza Kaneo manca { $missing }. Supportato dalla versione { $floor }.
integrations-kaneo-unauthorized = Kaneo ha rifiutato la credenziale. Ricollega l’account.
integrations-kaneo-rate-limited = Kaneo limita le richieste. Riprova più tardi.
integrations-kaneo-sign-in-timed-out = Accesso a Kaneo scaduto. Riprova.
integrations-kaneo-sign-in-denied = Accesso a Kaneo negato. Riprova.
integrations-kaneo-sign-in-canceled = Accesso a Kaneo annullato.
integrations-kaneo-ports-busy = Le porte di richiamo sono occupate. Chiudi un altro accesso e riprova.
integrations-kaneo-asset-host-refused = Kaneo ha rifiutato l’indirizzo dell’allegato.
integrations-kaneo-narrowed = Impossibile leggere alcuni account Kaneo. Vengono mostrate le issue memorizzate.
integrations-kaneo-close-out-skipped = Impossibile chiudere l’issue Kaneo collegata.
integrations-kaneo-project-key-ambiguous = La chiave corrisponde a più progetti Kaneo. Indica un id di progetto Kaneo.
integrations-kaneo-sync-paused = Sincronizzazione Kaneo sospesa per il limite di richieste. Riprende al prossimo aggiornamento.
# Same as English.
integrations-kaneo-account-line = Accesso come { $user } · { $state }{ $has-refusal ->
        [yes] { " " }· { $refusal }
       *[no] { "" }
    }{ $has-expiry ->
        [yes] { " " }· { $expiry }
       *[no] { "" }
    }
integrations-kaneo-expires = La sessione scade: { $expiry }
integrations-kaneo-copy = Copia
integrations-kaneo-copy-note = La credenziale Kaneo viene copiata una volta nell’archivio segreti dell’ambiente scelto.

# Same as English.
integrations-kaneo-account-name = { $name } · { $detail }
integrations-kaneo-account-name-both = { $name } · { $authority } · { $person }
# Same as English.
integrations-kaneo-copy-name = Kaneo: { $account }
integrations-kaneo-copy-needs-target = Aggiungi un altro ambiente per copiare questo account.

integrations-kaneo-date = { $day }/{ $month }/{ $year }
