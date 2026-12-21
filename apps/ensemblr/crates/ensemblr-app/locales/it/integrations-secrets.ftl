## The keyring's, Machine Identities' and Secret rows' words.

# The Secrets pane's line while the computer that holds its Project isn't connected, so nothing it asks can be read or saved.
integrations-secrets-not-connected = Il computer che ospita questo progetto è scollegato. Impossibile leggere o salvare i suoi segreti.
# Why one Machine Identity's projects are missing from a merged picker. Case: auth-failed.
integrations-secrets-narrowed-auth-failed = Impossibile elencare i progetti Infisical per { $label }. Le credenziali del client sono state rifiutate.
# Why one Machine Identity's projects are missing from a merged picker. Case: unreachable.
integrations-secrets-narrowed-unreachable = Impossibile elencare i progetti Infisical per { $label }. L’istanza è irraggiungibile.
# Why one Machine Identity's projects are missing from a merged picker. Case: keyring-unavailable.
integrations-secrets-narrowed-keyring-unavailable = Impossibile elencare i progetti Infisical per { $label }. Il portachiavi non ha restituito il segreto client.
# Why one Machine Identity's projects are missing from a merged picker. Case: secret-missing.
integrations-secrets-narrowed-secret-missing = Impossibile elencare i progetti Infisical per { $label }. Il segreto client manca nel portachiavi.
# What `failure` says. Case: keyring-unavailable.
integrations-secrets-failure-keyring-unavailable = Il portachiavi non è disponibile. Scegli l’archivio su file cifrato prima di salvare un segreto.
# What `failure` says. Case: infisical-insecure-url.
integrations-secrets-failure-infisical-insecure-url = Usa HTTPS per Infisical. Puoi usare HTTP per un’istanza su questo computer.
# What `failure` says. Case: infisical-auth-failed.
integrations-secrets-failure-infisical-auth-failed = Infisical ha rifiutato l’ID e il segreto del client.
# What `failure` says. Case: infisical-unreachable.
integrations-secrets-failure-infisical-unreachable = Infisical è irraggiungibile.
# What `failure` says. Case: unknown-infisical-account.
integrations-secrets-failure-unknown-infisical-account = L’identità della macchina non è più su questo computer.
# What `failure` says. Case: infisical-no-account.
integrations-secrets-failure-infisical-no-account = Nessuna identità della macchina può accedere all’istanza Infisical collegata.
# What `failure` says. Case: infisical-ambiguous-account.
integrations-secrets-failure-infisical-ambiguous-account = Scegli l’identità della macchina da usare per questo collegamento ai segreti.
# What `failure` says. Case: invalid-env-name.
integrations-secrets-failure-invalid-env-name = Usa un nome di variabile d’ambiente come API_KEY. I nomi con prefisso ENSEMBLR_ sono riservati.
# What `notice` says. Case: infisical-fallback-used.
integrations-secrets-notice-infisical-fallback-used = Infisical non ha risposto. Per questo avvio sono stati usati gli ultimi valori ricevuti.
# What `notice` says. Case: infisical-unavailable.
integrations-secrets-notice-infisical-unavailable = Infisical non ha risposto. Il processo è partito senza le sue variabili.
# What `notice` says. Case: infisical-no-account-for-link.
integrations-secrets-notice-infisical-no-account-for-link = Su questo computer manca un’identità della macchina per questo collegamento ai segreti.
# What `notice` says. Case: weak-secret-store-in-use.
integrations-secrets-notice-weak-secret-store-in-use = I segreti sono salvati in un file cifrato con la chiave accanto. Offre meno protezione del portachiavi di sistema.
# A Secrets notice's fix, where a Workspace shows it.
integrations-secrets-open-secrets = Apri le impostazioni dei segreti
# The tooltip of a Workspace's Secrets notice's ×.
integrations-secrets-hide-notice = Nascondi in questo spazio di lavoro fino al riavvio di Ensemblr
# The Project's link that no Machine Identity here can read.
integrations-secrets-no-identity = Nessuna identità della macchina su questo computer può leggere il collegamento. I processi partono senza i suoi segreti.
# Keyring.
integrations-secrets-keyring = Archivio dei segreti
# Keyring line.
integrations-secrets-keyring-line = Dove questo computer conserva credenziali e segreti.
# The same inside a Fleet: it stands above the three account lists.
integrations-secrets-keyring-line-fleet = Dove questo computer conserva credenziali e segreti. Gli account Linear, Kaneo e Infisical sono condivisi con tutte le macchine della flotta.
# The store's row in its card: where they are kept now.
integrations-secrets-stored-in = Salvati in
# System keyring.
integrations-secrets-system-keyring = Portachiavi di sistema
# Weak file.
integrations-secrets-weak-file = File cifrato (meno sicuro)
# Memory.
integrations-secrets-memory = Solo in memoria
# Unavailable.
integrations-secrets-unavailable = Non disponibile
# Accept weak.
integrations-secrets-accept-weak = Usa un file cifrato
# Confirm weak.
integrations-secrets-confirm-weak = Usa un file cifrato
# Weak question.
integrations-secrets-weak-question = Conservare i segreti in un file cifrato?
# Weak warning.
integrations-secrets-weak-warning = La chiave viene salvata accanto al file cifrato. Chiunque possa leggere entrambi i file può recuperare i segreti.
# Identities.
# Same as English.
integrations-secrets-identities = Infisical
# Identities line.
integrations-secrets-identities-line = Ogni identità può leggere solo i progetti Infisical a cui ha accesso.
# Add identity.
integrations-secrets-add-identity = Aggiungi identità della macchina
# Recheck.
integrations-secrets-recheck = Controlla di nuovo
# Remove.
integrations-secrets-remove = Rimuovi
# Remove line.
integrations-secrets-remove-line = I progetti collegati non riceveranno i segreti finché non aggiungi di nuovo l’identità.
# The question before removing a Machine Identity.
integrations-secrets-remove-question = Rimuovere { $label }?
# Connected.
integrations-secrets-connected = Connessa
# Auth failed.
integrations-secrets-auth-failed = Credenziali del client rifiutate
# Unreachable.
integrations-secrets-unreachable = Istanza irraggiungibile
# Keyring unavailable.
integrations-secrets-keyring-unavailable = Portachiavi non disponibile. Impossibile leggere il segreto client
# Secret missing.
integrations-secrets-secret-missing = Segreto client mancante. Aggiungi di nuovo l’identità della macchina
# Label.
integrations-secrets-label = Nome
# Site.
integrations-secrets-site = Istanza
# The hint under the instance field. $us and $eu are the two cloud addresses.
integrations-secrets-site-hint = USA: { $us } · UE: { $eu }
# Client id.
integrations-secrets-client-id = ID client
# Client secret.
integrations-secrets-client-secret = Segreto client
# The fields' placeholders: an example where a label would only repeat.
integrations-secrets-label-placeholder = Ad es. produzione
# Client id placeholder.
integrations-secrets-client-id-placeholder = Dalla sezione Universal Auth dell’identità
# Add.
integrations-secrets-add = Aggiungi
# Cancel.
integrations-secrets-cancel = Annulla
# Repo link.
integrations-secrets-repo-link = Collegamento ai segreti
# Repo link line.
integrations-secrets-repo-link-line = Un collegamento indica progetto, ambiente e percorso Infisical. I valori vengono risolti solo all’avvio di un terminale o di uno script.
# Secret rows.
integrations-secrets-secret-rows = Righe dei segreti
# Secret rows line.
integrations-secrets-secret-rows-line = I valori sono in sola scrittura. Ensemblr mostra i nomi e i campi per sostituirli. I valori salvati restano nascosti.
# Value.
integrations-secrets-value = Nuovo valore
# Delete.
integrations-secrets-delete = Elimina
# Delete line.
integrations-secrets-delete-line = Il valore viene eliminato definitivamente da questo computer.
# The question before deleting a secret.
integrations-secrets-delete-question = Eliminare { $name }?
# No link.
integrations-secrets-no-link = Nessun collegamento Infisical configurato per questo repository.
# Loading.
integrations-secrets-loading = Lettura dei segreti…
# App scope.
# Same as English.
integrations-secrets-app-scope = App
# Repository scope.
# Same as English.
integrations-secrets-repository-scope = Repository
# Workspace scope.
integrations-secrets-workspace-scope = Spazio di lavoro
# Link project.
integrations-secrets-link-project = Progetto
# Link environment.
integrations-secrets-link-environment = Ambiente
# Link path.
integrations-secrets-link-path = Percorso
integrations-secrets-link-path-line = / legge la cartella radice dell’ambiente.
# Save link.
integrations-secrets-save-link = Salva collegamento
# Save detected line.
integrations-secrets-save-detected-line = La selezione viene salvata in .ensemblr/settings.toml.
# Detected.
integrations-secrets-detected = Rilevato da .infisical.json
# Committed.
integrations-secrets-committed = Salvato in .ensemblr/settings.toml
# Dismiss.
integrations-secrets-dismiss = Ignora
# Choose identity.
integrations-secrets-choose-identity = Scegli identità
# Workspace.
integrations-secrets-workspace = Salva tramite uno spazio di lavoro
# Site needs https.
integrations-secrets-site-needs-https = L’indirizzo deve iniziare con https://.
# Needs client id.
integrations-secrets-needs-client-id = Inserisci l’ID client dell’identità.
# Needs secret.
integrations-secrets-needs-secret = Inserisci il segreto client dell’identità.
# More than one Machine Identity matches the instance.
integrations-secrets-ambiguous-identity = Più identità corrispondono a questa istanza.
# The heading over the names a Secret resolves to.
integrations-secrets-resolved-names = Nomi risolti
# A stored Secret's line.
integrations-secrets-stored-here = Salvato su questo computer. Il valore resta nascosto.
# Under the new Secret's name.
integrations-secrets-name-replaces = Se usi un nome esistente, ne sostituisci il valore.
# Secrets with no Project chosen.
integrations-secrets-choose-project = Scegli un progetto per modificarne i segreti.
# A link whose Machine Identity is gone.
integrations-secrets-unknown-identity = Identità sconosciuta
# What a computer-wide Secret reaches.
integrations-secrets-scope-everywhere = Tutti i progetti e gli spazi di lavoro su questo computer.
# What a Project's Secret reaches.
integrations-secrets-scope-project = Tutti gli spazi di lavoro di questo progetto.
# What a Workspace's Secret reaches.
integrations-secrets-scope-workspace = Solo lo spazio di lavoro selezionato.
# The empty list of machine identities.
integrations-secrets-no-identities = Ancora nessuna identità della macchina
# The add row's name once an identity is listed.
integrations-secrets-another-identity = Un’altra identità della macchina
# The add dialog's line: what a machine identity is for.
integrations-secrets-add-identity-line = L’identità della macchina consente a Ensemblr di leggere i segreti dei tuoi progetti da Infisical su questo computer all’avvio di un terminale o di uno script.
# Under the client secret field.
integrations-secrets-secret-once = Viene inviato una sola volta e non viene più mostrato.

integrations-secrets-remove-line-fleet = Viene rimossa da tutte le macchine della flotta. I progetti collegati tramite essa non ricevono più i segreti finché non la aggiungi di nuovo.

integrations-secrets-delete-line-fleet = Il valore viene eliminato definitivamente da tutte le macchine della flotta.

integrations-secrets-stored-shared = Condiviso con la flotta. Il valore resta nascosto.

integrations-secrets-stored-only-here = Solo su questa macchina. Il valore resta nascosto.

integrations-secrets-only-here = Solo su questa macchina

integrations-secrets-share-question = Condividere { $name } con la flotta?

integrations-secrets-share-line = La flotta ha già una riga con questo nome. Questo valore la sostituisce su tutte le macchine.

integrations-secrets-share-ok = Condividi
