## Settings > Accounts: this Machine's Accounts on Sync servers, signing in
## with a mailed code, Recovery keys, the Machines under each Account.

# Settings > Accounts, first screen: what an Account is for, shown while this Machine isn't signed in.
account-signed-out-line = Accedi a un server di sincronizzazione per sincronizzare progetti, automazioni e attività con le altre macchine. Senza un server, tutto rimane su questa macchina.

# Placeholder of the Sync server's address field.
# Same as English.
account-server-placeholder = https://sync.example.com

# Placeholder of the email field.
# Same as English.
account-email-placeholder = you@example.com

# Placeholder of the sign-in code field (six digits).
# Same as English.
account-code-placeholder = 123456

# Error under the Sync server field when it is empty.
account-server-missing = Inserisci l’indirizzo del server di sincronizzazione.

# Error under the code field when it isn't six digits.
account-code-invalid = Il codice è di sei cifre.

# Description of the "Sign in" section heading.
account-sign-in-line = Il server invia un codice di sei cifre via email. Se all’indirizzo non corrisponde un account, ne viene creato uno.

# Description under the "Sync server" row label.
account-server-row-line = L’indirizzo del server che gestisci.

# Description under the "Email" row label.
account-email-row-line = L’indirizzo a cui il server invia il codice.

# Description under the "Code" row label.
account-code-row-line = Le sei cifre che trovi nell’email.

# Description of the "Accounts" section heading.
account-accounts-line = Ogni account si sincronizza tramite il proprio server. Ogni progetto, attività, automazione e competenza appartiene a un account oppure rimane solo su questa macchina.

# Description under the Alias row label (ADR 0100).
account-alias-row-line = Qui sostituisce l’indirizzo email.

# Description under the Default Account row label.
account-default-account-line = Dove vengono create le nuove chat e le attività fuori dai progetti.

# Shown in an Account's card while the server lists no Machines.
account-no-machines = Nessuna macchina in elenco.

# Line above the code field. `{ $email }` is the address the code went to; keep the backticks, they mark code.
account-code-sent-line = Abbiamo inviato un codice a `{ $email }`. È valido per dieci minuti.

# Line above the code field when signing in makes a new Account. `{ $server }` is the Sync server's address; keep the backticks.
account-new-account-line = L’accesso crea un nuovo account su `{ $server }`.

# Note on the card of an Account this Machine was signed out of elsewhere.
account-signed-out-elsewhere-line = Un’altra macchina dell’account o chi gestisce il server di sincronizzazione ha disconnesso questa macchina. Le attività e i progetti restano qui e riprendono a sincronizzarsi quando accedi di nuovo.

# Line under the address on the card of an Account this Machine was signed out of. `{ $host }` is the server's host name.
account-card-signed-out = { $host } · Disconnesso altrove

# Line under the address on a card: when this Machine last synced. `{ $when }` is a relative time such as "5 min ago".
account-last-synced = Ultima sincronizzazione { $when }

# Line under the address on a card: how many changes the server doesn't have yet.
account-unsent = { $count ->
    [one] { $count } modifica da inviare
   *[other] { $count } modifiche da inviare
}

# Line under another Machine's name: when the server last heard from it. `{ $when }` is a relative time.
account-last-seen = Ultima attività { $when }

# Line under another Machine's name when the server never heard from it.
account-not-seen-yet = Nessuna attività rilevata

# Warning while the Sync server is silent after a failed sign-out.
account-stale-machines = L’elenco risale all’ultima risposta del server.

# Shown while the Accounts pane has nothing to show because loading failed; the reason follows.
account-waiting-failed = Impossibile leggere gli account di questa macchina

# Shown while the Accounts pane loads.
account-waiting-loading = Lettura degli account di questa macchina…

# Label of the Sync server row.
account-sync-server = Server di sincronizzazione

# Label of the email row.
# Same as English.
account-email = Email

# Button that asks the server to mail a code, while the request runs.
account-sending = Invio…

# Button that asks the server to mail a code.
account-send-code = Invia codice

# Cancel button of the sign-in steps.
account-cancel = Annulla

# Heading of the section where the server and email are typed.
account-sign-in = Accedi

# Label of the sign-in code row.
account-code = Codice

# Label of the Recovery key row, in the sign-in step, on a locked Account's card, and on an Account's card.
account-recovery-key = Chiave di recupero

# Sign-in button of the code step, while the request runs.
account-signing-in = Accesso…

# Sign-in button of the code step.
account-sign-in-button = Accedi

# Button of the code step that goes back to the server and email.
account-use-another-address = Usa un altro indirizzo

# Heading of the section where the mailed code is typed.
account-enter-code = Inserisci il codice

# Button that tries a failed sign-out again.
account-try-again = Riprova

# Button that signs this Machine out of an Account without telling the server; keep it short.
account-sign-out-here-only = Esci solo su questa macchina

# Title of the notice shown after a sign-out the server didn't hear.
account-still-signed-in = La sessione su questa macchina è ancora aperta

# Button on an Account's card that signs this Machine out, while it runs.
account-signing-out = Disconnessione…

# Button on an Account's card that signs this Machine out; a dialog follows.
account-sign-out-ellipsis = Esci…

# Button on an Account's card that shows or hides its Alias, Machines and key; keep it short.
account-details = Dettagli

# Button on the card of an Account this Machine was signed out of elsewhere.
account-sign-in-again = Accedi di nuovo

# Button that removes an Account from this Machine, while it runs.
account-removing = Rimozione…

# Button that removes an Account from this Machine.
account-remove-from-machine = Rimuovi da questa macchina

# Button that removes an Account anyway, losing changes the server never got; a dialog follows.
account-remove-anyway = Rimuovi comunque…

# Title of the notice on a signed-out card.
account-signed-out-elsewhere = Disconnesso altrove

# Title of the notice on a signed-out card that has unsent changes. `{ $unsent }` is the line saying how many changes weren't sent.
account-signed-out-elsewhere-unsent = Disconnesso altrove · { $unsent }

# Button that opens the sign-in steps for another Account.
account-add-account = Aggiungi account

# Heading of the section listing the Accounts.
account-accounts = Account

# Label of the Default Account row.
account-default-account = Account predefinito

# Shown in the Default Account picker while the choice is saved.
account-saving = Salvataggio…

# Tag on the row of the Machine the app runs on; keep it short.
account-this-machine = Questa macchina

# Button that signs another Machine out of the Account.
account-sign-out-machine = Esci

# Label of the Alias row on an Account's card.
# Same as English.
account-alias = Alias

# Button that unlocks an Account with its Recovery key, while it runs.
account-unlocking = Sblocco…

# Button that unlocks an Account with its Recovery key.
account-unlock = Sblocca

# Label of the row showing an Account's key fingerprint.
account-key-fingerprint = Impronta della chiave

# Button that makes a new Recovery key, while it runs.
account-making-new-key = Creazione della nuova chiave…

# Button that makes a new Recovery key; a dialog asks first.
account-make-new-key = Crea una nuova chiave di recupero…

# Tooltip of the button that copies the key fingerprint.
account-copy-fingerprint = Copia l’impronta

# Button that closes the screen showing a new Recovery key.
account-done = Fine

# Button that copies the Recovery key, after it was copied.
account-copied = Copiato

# Button that copies the Recovery key.
account-copy = Copia

# Title of the dialog that asks before signing another Machine out. `{ $name }` is the Machine's name.
account-confirm-sign-out-title = Disconnettere { $name }?

# Body of that dialog. `{ $name }` is the Machine's name.
account-confirm-sign-out-description = { $name } smette di usare l’account e dovrà usare un nuovo codice per accedere di nuovo.

# Confirm button of that dialog.
account-confirm-sign-out-ok = Disconnetti

# Body of the dialog that asks before a new Recovery key is made. `{ $email }` is the Account's address; `{ $note }` says that the old key stops working.
account-confirm-new-key-description = Per { $email }. { $note }

# Confirm button of that dialog.
account-confirm-new-key-ok = Crea una nuova chiave

# Title of the dialog that asks before removing an Account from this Machine. `{ $email }` is the Account's address.
account-confirm-remove-title = Rimuovere { $email } da questa macchina?

# Body of that dialog.
account-confirm-remove-description = Le attività, i progetti e le modifiche mai inviate al server di sincronizzazione verranno rimossi da questa macchina. Il server conserva i dati già ricevuti.

# Confirm button of that dialog.
account-confirm-remove-ok = Rimuovi

# Title of the dialog that asks before signing out of an Account on this Machine alone.
account-confirm-forget-title = Uscire solo su questa macchina?

# Body of that dialog.
account-confirm-forget-description = Le attività e i progetti di questo account verranno rimossi da questa macchina. Il server di sincronizzazione non ha ricevuto la notifica, quindi continua a elencare questa macchina e rifiuterà il prossimo accesso finché un’altra macchina o chi gestisce il server non la disconnette.

# Confirm button of that dialog; keep it short.
account-confirm-forget-ok = Esci solo su questa macchina

# What the move dialog says when it can't count the Account's Skills, so it signs nothing out.
account-placement-unreadable = Impossibile leggere le competenze dell’account, quindi non si può contare cosa verrà rimosso da questa macchina. Chiudi e riprova.
