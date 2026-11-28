## Environments: Settings' pane, the Add dialog, ssh's questions, the version-mismatch screens and the sidebar's section.

# The line under the pane's title.
environments-pane-line = I computer su cui lavora Ensemblr. Ciascuno esegue la propria copia di Ensemblr.
# The own Environment, on a Mac.
environments-this-machine-mac = Questo Mac
# The own Environment, on Linux.
environments-this-machine-other = Questo computer
# The section holding the list.
environments-list-title = I tuoi computer
# The pane's add button.
environments-add = Aggiungi ambiente…
# Its tooltip.
environments-add-tip = Connetti un altro computer via SSH
# What the own Environment's route says.
environments-route-own = Su questo computer
# A fact value when nothing is known yet.
environments-unknown = Ancora sconosciuto
# The row's Reconnect button, an icon: its tooltip.
environments-reconnect = Riconnetti
# The row's ⋯ button: its tooltip.
environments-more = Altre azioni
# The ⋯ menu: show the log.
environments-show-log = Mostra log
# Hide it.
environments-hide-log = Nascondi log
# Edit the entry.
environments-edit = Modifica…
# Remove the entry.
environments-remove = Rimuovi…
# Nothing in the log yet.
environments-log-empty = Niente da mostrare. Ensemblr non ha ancora risposto da quel computer.
# The empty list, under the own row.
environments-none-added = Nessun altro computer. Aggiungine uno per eseguire agenti lì e lavorarci da qui.
# What it explains.
environments-remove-body = Ensemblr smette di connettersi a questo computer. Lì non cambia nulla: spazi di lavoro e sessioni restano dove sono e puoi aggiungerlo di nuovo.
# Its button.
environments-remove-ok = Rimuovi
# The Cancel button.
environments-cancel = Annulla
# How an Environment stands, as the chip says.
environments-state-ready = Connesso
# Connecting.
environments-state-connecting = Connessione in corso
# Can't be reached.
environments-state-unreachable = Non raggiungibile
# Needs an update.
environments-state-update = Richiede un aggiornamento
# Its title.
environments-add-title = Aggiungi ambiente
# Its title while editing.
environments-edit-title = Modifica ambiente
# What it is.
environments-add-body = Ensemblr accede con la tua configurazione SSH. Puoi usare direttamente gli host in ~/.ssh/config. Ensemblr deve essere installato sul computer remoto.
# Field label.
# Same as English.
environments-field-host = Host
# Its placeholder.
environments-field-host-placeholder = build-box o build.example.com
# Field label.
environments-field-user = Utente
# Field label.
environments-field-port = Porta
# Placeholder.
environments-field-optional = Facoltativo
# Field label.
environments-field-key = File della chiave
# The key file's picker.
environments-key-choose = Scegli
# No key file.
environments-key-none = Usa la chiave predefinita o l’agente SSH
# The Advanced disclosure.
environments-advanced = Avanzate
# The remote command.
environments-field-command = Comando remoto
# Its note.
environments-field-command-note = Lascia vuoto per trovare Ensemblr automaticamente su quel computer.
# The connect button.
environments-connect = Connetti
# While dialing.
environments-connecting = Connessione in corso…
# After a successful connection: the save button.
environments-save = Aggiungi
# Save after editing.
environments-save-edit = Salva
# Try again after a failure.
environments-try-again = Riprova
# The failure's title.
environments-failed = Connessione non riuscita
# What a form problem says.
environments-problem-host = Inserisci un nome host o un indirizzo.
# A host that ssh would read as an option.
environments-problem-host-dash = Un nome host non può iniziare con un trattino.
# A bad port.
environments-problem-port = La porta deve essere un numero da 1 a 65535.
# A user that ssh would read as an option.
environments-problem-user = Un nome utente non può iniziare con un trattino.
# Their note.
environments-secret-note = Ensemblr passa il dato a ssh e lo conserva solo se lo chiedi. Ensemblr non invia nulla all’altro computer.
# The remember switch.
environments-remember = Ricorda nel portachiavi
# The field's placeholder.
# Same as English.
environments-secret-placeholder = Password
# The passphrase's.
environments-passphrase-placeholder = Frase segreta
# Submit.
environments-submit = Continua
# A new host's title.
environments-host-key-title = Considerare attendibile questo computer?
# What it says above ssh's text.
environments-host-key-body = È la prima connessione a questo computer. Verifica che l’impronta sia quella prevista.
# Its button.
environments-host-key-ok = Connetti
# Other questions.
environments-other-title = Richiesta di ssh
# Their field.
environments-other-placeholder = Risposta
# The mismatch screen's title.
environments-mismatch-title = Versioni non compatibili
# Its action.
environments-mismatch-retry = Verifica di nuovo
# The switcher's tooltip; its label is the Environment's name.
environments-switch-tip = Scegli il computer di cui vedere le impostazioni
# A greyed switcher entry's tip.
environments-switch-offline = Non connesso
# The Copy button's tooltip, beside the switcher.
environments-copy-tip = Copia queste impostazioni su un altro computer
# The tooltip of a control that picks a file or folder on this computer,
# off while Settings edits another.
environments-pick-elsewhere = Digita il percorso su quel computer. Il selettore può esplorare solo questo.
# The Environments section of the sidebar.
environments-section = Ambienti
# A greyed row's line.
environments-cant-reach = Non raggiungibile
# Its click.
environments-retry-now = Riprova ora

## Sentences with names and counts.

# The row's Details disclosure, first part: the version, as in "Version 0.3.0 · 4 addresses · What ssh said". `$version` is the Environment's version.
environments-details-version = Versione { $version }
# The row's Details disclosure, last part: a link to what ssh printed.
environments-details-said = Output di ssh
# How many network addresses a Machine has, as in "1 address", "4 addresses".
environments-addresses = { $count ->
    [one] { $count } indirizzo
   *[other] { $count } indirizzi
}
# What the Remove dialog asks. `$name` is the Environment's name.
environments-remove-title = Rimuovere { $name }?
# The Duplicate state's chip. `$of` is the name of the Environment it repeats.
environments-state-duplicate = Stesso ambiente di { $of }
# The line after a good connection: what answered. `$machine` is its name, `$version` Ensemblr's version there.
environments-connected-line = Connesso a { $machine }, dove è in esecuzione Ensemblr { $version }.
# A password prompt's title. `$host` is the computer asking.
environments-password-title = Password per { $host }
# A passphrase prompt's title. `$file` is the key file.
environments-passphrase-title = Frase segreta per { $file }

## The version-mismatch message, naming the older side.

# The other computer runs the older Ensemblr. `$machine` is its name.
environments-mismatch-environment = Su { $machine } c’è una versione precedente di Ensemblr. Aggiornala lì.
# This app is the older side. `$machine` is the other computer's name.
environments-mismatch-app = Questa app è meno recente di Ensemblr su { $machine }. Aggiorna questa app.
# The other side said nothing about its version. `$machine` is its name.
environments-mismatch-unknown = Su { $machine } c’è un’altra versione di Ensemblr. Aggiorna la meno recente.

## What a failed dial says, in words; ssh's own text goes under it verbatim.

# The other computer's Ensemblr is older than this app. `$machine` is its name.
environments-dial-no-pipe = Ensemblr su { $machine } è meno recente di questa app. Aggiorna Ensemblr lì.
# The two sides are on different release channels. `$theirs` and `$ours` are channel names.
environments-dial-channel = Su { $machine } è in esecuzione il canale { $theirs } di Ensemblr e questa app usa { $ours }. Ogni canale si connette solo allo stesso canale.
# ssh could not reach the computer. `$machine` is its name.
environments-dial-ssh = ssh non è riuscito a raggiungere { $machine }.
# Ensemblr would not start on the computer. `$machine` is its name.
environments-dial-pipe = Impossibile avviare Ensemblr su { $machine }.
# Nothing listens on the computer's socket. `$machine` is its name.
environments-dial-socket = Nessuna risposta da { $machine }.

## Settings' header and panes.

# In place of a pane while another Environment's settings are on their way. `$machine` is its name.
environments-reading = Lettura delle impostazioni di { $machine }…
# In place of a pane while that Environment can't be reached. `$machine` is its name.
environments-unreachable = { $machine } non è raggiungibile. Le sue impostazioni saranno visibili dopo la connessione.

## Fallbacks.

# The name of a Machine that has none yet.
environments-another-machine = Un’altra macchina
# The tooltip of the key file's clear button in the Add dialog.
environments-key-clear-tip = Usa la chiave predefinita
