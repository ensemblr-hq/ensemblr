## The Fleet's words: the Settings section, "Add to My Fleet", Remove and what a Fleet route says when it fails.

fleet-section-title = Flotta

# The note under the Fleet section's title.
fleet-section-note = Le macchine della flotta raggiungono i rispettivi ambienti senza effettuare l’accesso e condividono gli account Linear, Kaneo e Infisical, i segreti e i collegamenti alle issue di ogni repository. Ogni macchina conserva la propria chiave.

# Heading of the card describing this computer.
fleet-this-title = Questa macchina

# Status when this Machine is in no Fleet.
fleet-not-joined = Non fa parte di una flotta

# Explains how to join a Fleet.
fleet-not-joined-body = Da un ambiente raggiungibile via SSH, scegli «Aggiungi alla mia flotta». Le due macchine ricevono una chiave ciascuna e si scambiano gli indirizzi.

# Status when this Machine is in a Fleet.
fleet-in-fleet = Nella flotta

# This Machine's key fingerprint, with its label. $fingerprint is the fingerprint.
fleet-fingerprint = Impronta { $fingerprint }

# Heading of the listening choice.
fleet-listen-title = In ascolto

# Listening choice: every network interface.
fleet-listen-all = Tutte le interfacce

# Listening choice: only chosen addresses.
fleet-listen-chosen = Indirizzi selezionati

# Listening choice: not listening.
fleet-listen-off = Disattivato

# Explains the "Every interface" choice.
fleet-listen-all-note = Qualsiasi macchina della flotta può connettersi su ogni rete a cui è collegata questa macchina.

# Explains the "Chosen addresses" choice.
fleet-listen-chosen-note = Solo questi indirizzi accettano connessioni dalla flotta.

# Explains the "Off" choice.
fleet-listen-off-note = Questa macchina può connettersi alle altre, ma non accetta connessioni in ingresso.

# Warning when "Chosen addresses" has no address ticked.
fleet-listen-none-chosen = Nessun indirizzo. Scegline almeno uno per attivare l’ascolto.

# Label before the addresses this Machine listens on.
fleet-listening-on = In ascolto su

# The disclosure that holds the port and the hostnames.
fleet-reach-title = Porta e nomi host

# Label of the port field.
fleet-port = Porta

# Error under the port field when the typed port is not a number from 1 to 65535.
fleet-port-problem = La porta deve essere un numero da 1 a 65535.

# The port field while it is empty: the Channel picks one.
fleet-port-placeholder = Predefinito

# Heading of the hostnames list.
fleet-hostnames-title = Nomi host

# Explains what hostnames are for.
fleet-hostnames-note = Nomi che le altre macchine possono provare se cambia un indirizzo, per esempio un nome DNS o della tailnet.

# Example hostname in the empty hostname field; keep it as a plausible example name.
# Same as English.
fleet-hostname-placeholder = mac-studio.tailnet.ts.net

# Button that adds a typed hostname; keep it short.
fleet-hostname-add = Aggiungi

# Tooltip of the button that removes a hostname.
fleet-hostname-remove-tip = Rimuovi questo nome host

# Shown when no hostname was added.
fleet-hostnames-none = Nessun nome host aggiunto.

# Heading of the list of Machines in the Fleet.
fleet-members-title = Membri

# Shown when the Fleet has no other Machine.
fleet-members-none = Ancora nessun’altra macchina.

# Badge on the row that is this Machine; keep it short.
fleet-member-you = Questa macchina

# A member's status: it answers.
fleet-member-reachable = Raggiungibile

# A member's status: it doesn't answer.
fleet-member-unreachable = Non raggiungibile

# A member's status while it is being checked.
fleet-member-checking = Verifica in corso

# Which Machine added a member. $name is that Machine's name.
fleet-added-by = Aggiunta da { $name }

# A member's ⋯ button: its tooltip.
fleet-more = Altre azioni

# Button that adds an Environment's computer to My Fleet.
fleet-add-to-fleet = Aggiungi alla mia flotta

# Note shown on a Mac before the first add.
fleet-add-mac-note = Al primo utilizzo, macOS ti chiede se consentire le connessioni in ingresso. Consentile perché le altre macchine possano raggiungere questa.

# Button label while adding; keep it short.
fleet-adding = Aggiunta in corso

# Tooltip of "Add to My Fleet".
fleet-add-tip = Entrambe le macchine entrano nella flotta e imparano come raggiungersi.

# Headline when adding failed; a reason may follow.
fleet-add-failed = Impossibile aggiungere la macchina alla flotta.

# Toast after a Machine was removed.
fleet-removed-from-fleet = Rimossa dalla flotta

# A member's status, and the reason a route fails, when the Fleet no longer admits it.
fleet-not-admitted = Non più in questa flotta

# Toast when removing failed.
fleet-remove-failed = Impossibile rimuovere la macchina dalla flotta. Riprova.

# Toast when saving a Fleet setting failed.
fleet-save-failed = Impossibile salvare. Riprova.

# Confirm button of the Remove dialog.
fleet-remove-ok = Rimuovi dalla flotta

# Menu item that adds to My Fleet.
fleet-menu-add = Aggiungi alla mia flotta

# Menu item that opens the Remove dialog.
fleet-menu-remove = Rimuovi dalla flotta…

# Menu item that opens the Fleet section of Settings.
fleet-menu-settings = Flotta…

# Route line of an entry reached through the Fleet.
fleet-route-fleet = Tramite la flotta

# Route line of an entry with both routes. { $ssh } is the SSH route's text.
fleet-route-fleet-or-ssh = Tramite la flotta o { $ssh }

# Remove dialog title. { $name } is the Machine's name.
fleet-remove-title = Rimuovere { $name } dalla flotta?

# Remove dialog body. { $name } is the Machine's name.
fleet-remove-body = { $name } non potrà più raggiungere gli ambienti di questa macchina finché non rientrerà nella flotta.

# Remove dialog, after the body, when the Machine holds something shared. "It" is the Machine.
fleet-remove-forgets = Dimentica ciò che la flotta condivide appena lo viene a sapere.

# Remove dialog, last, when the Machine added others. { $added } is a comma-separated list of names.
fleet-remove-added = Ha aggiunto { $added }, che restano membri della flotta.

# Why "Add to My Fleet" failed; this computer has no keyring that can keep the key. { $machine } is the Machine's name.
fleet-add-no-keyring-here = { $machine } non ha un portachiavi per conservare la chiave della flotta. Apri Impostazioni, poi Integrazioni, scegli { $choice } e aggiungi di nuovo la macchina.

# Why "Add to My Fleet" failed on another computer. { $machine } is its name; keep the command as is.
fleet-add-no-keyring-there = { $machine } non ha un portachiavi per conservare la chiave della flotta. Su { $machine }, esegui `ensemblr secrets use-file-store` e aggiungi di nuovo la macchina.

# The headline of a failed add, then the reason. { $reason } is a sentence.
fleet-add-failed-reason = Impossibile aggiungere la macchina alla flotta. { $reason }

# A Fleet route failed: this Machine is in no Fleet.
fleet-tunnel-not-joined = Questa macchina non fa ancora parte di una flotta.

# A Fleet route failed: no address answered. { $name } is the Machine, { $tried } the addresses tried.
fleet-tunnel-unreachable = Nessuna risposta per { $name } all’indirizzo { $tried }.

# A Fleet route failed: the other side runs another Fleet version. { $name } is the Machine, { $theirs } and { $ours } version numbers.
fleet-tunnel-version-theirs = { $name } richiede un aggiornamento. Usa la versione { $theirs } del protocollo della flotta, qui è in uso la { $ours }.

# Same, when this Machine is the older one.
fleet-tunnel-version-ours = questa macchina richiede un aggiornamento. Usa la versione { $theirs } del protocollo della flotta, qui è in uso la { $ours }.

# A Fleet route failed: the other Machine took too long. { $name } is the Machine.
fleet-tunnel-timeout = { $name } non ha risposto in tempo.

# Remove dialog, the heading of what to do if the Machine is lost. { $name } is the Machine's name.
fleet-remove-lost = Se { $name } viene smarrita

# Under that heading. "It" is the Machine; the steps are the rows below.
fleet-remove-lost-line = Conserva le sue copie. Questi passaggi le rendono inutilizzabili.

# The step for every Linear account, beside their names.
fleet-remove-lost-linear = Disconnetti e connetti di nuovo.

# The step for every Kaneo account.
fleet-remove-lost-kaneo = Sostituisci la chiave API o chiudi la sessione in Kaneo.

# The step for every Infisical Machine Identity.
fleet-remove-lost-infisical = Sostituisci i client secret in Infisical.

# The shared Secret rows, counted: a row's name, its step under it.
fleet-remove-lost-rows = { $count ->
        [one] { $count } segreto condiviso
       *[other] { $count } segreti condivisi
    }

# The step for the { $count } shared Secret rows.
fleet-remove-lost-rows-step = { $count ->
        [one] Sostituisci il valore alla fonte.
       *[other] Sostituisci i valori alla fonte.
    }

fleet-shared-notice = La flotta ora condivide gli account Linear, Kaneo e Infisical, i segreti e i collegamenti alle issue di ogni repository. I segreti diversi tra le macchine restano su ciascuna, contrassegnati «Solo su questa macchina».
