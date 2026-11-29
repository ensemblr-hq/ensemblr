## Settings > Accounts: this Machine's Accounts on Sync servers, signing in
## with a mailed code, Recovery keys, the Machines under each Account.

# Settings > Accounts, first screen: what an Account is for, shown while this Machine isn't signed in.
account-signed-out-line = Melden Sie sich bei einem Sync-Server an, um die Projekte, Automationen und Aufgaben dieses Rechners mit Ihren anderen Rechnern abzugleichen. Ohne Anmeldung bleibt alles auf diesem Rechner.

# Placeholder of the Sync server's address field.
# Same as English.
account-server-placeholder = https://sync.example.com

# Placeholder of the email field.
account-email-placeholder = sie@example.com

# Placeholder of the sign-in code field (six digits).
# Same as English.
account-code-placeholder = 123456

# Error under the Sync server field when it is empty.
account-server-missing = Geben Sie die Adresse des Sync-Servers ein.

# Error under the code field when it isn't six digits.
account-code-invalid = Ein Code hat sechs Ziffern.

# Description of the "Sign in" section heading.
account-sign-in-line = Der Server schickt einen sechsstelligen Code an die Adresse. Für eine Adresse ohne Konto wird ein neues angelegt.

# Description under the "Sync server" row label.
account-server-row-line = Die Adresse Ihres Servers.

# Description under the "Email" row label.
account-email-row-line = Wohin der Server den Code schickt.

# Description under the "Code" row label.
account-code-row-line = Sechs Ziffern aus der E-Mail.

# Description of the "Accounts" section heading.
account-accounts-line = Jedes Konto hat einen eigenen Sync-Server. Projekte, Aufgaben, Automationen und Skills gehören jeweils zu einem Konto oder bleiben nur auf diesem Rechner.

# Description under the Alias row label (ADR 0100).
account-alias-row-line = Wird hier statt der E-Mail-Adresse angezeigt.

# Description under the Default Account row label.
account-default-account-line = Wo neue Chats und Aufgaben außerhalb eines Projekts beginnen.

# Shown in an Account's card while the server lists no Machines.
account-no-machines = Noch keine Rechner aufgelistet.

# Line above the code field. `{ $email }` is the address the code went to; keep the backticks, they mark code.
account-code-sent-line = Wir haben einen Code an `{ $email }` geschickt. Er gilt zehn Minuten.

# Line above the code field when signing in makes a new Account. `{ $server }` is the Sync server's address; keep the backticks.
account-new-account-line = Die Anmeldung legt ein neues Konto auf `{ $server }` an.

# Note on the card of an Account this Machine was signed out of elsewhere.
account-signed-out-elsewhere-line = Ein anderer Rechner des Kontos oder der Betreiber des Sync-Servers hat diesen Rechner abgemeldet. Aufgaben und Projekte bleiben hier, werden aber erst nach einer erneuten Anmeldung abgeglichen.

# Line under the address on the card of an Account this Machine was signed out of. `{ $host }` is the server's host name.
account-card-signed-out = { $host } · Anderswo abgemeldet

# Line under the address on a card: when this Machine last synced. `{ $when }` is a relative time such as "5 min ago".
account-last-synced = Zuletzt abgeglichen { $when }

# Line under the address on a card: how many changes the server doesn't have yet.
account-unsent = { $count ->
    [one] { $count } Änderung noch nicht gesendet
   *[other] { $count } Änderungen noch nicht gesendet
}

# Line under another Machine's name: when the server last heard from it. `{ $when }` is a relative time.
account-last-seen = Zuletzt gesehen { $when }

# Line under another Machine's name when the server never heard from it.
account-not-seen-yet = Noch nie gesehen

# Warning while the Sync server is silent after a failed sign-out.
account-stale-machines = Die Rechner unten stammen vom letzten Mal, als der Server geantwortet hat.

# Shown while the Accounts pane has nothing to show because loading failed; the reason follows.
account-waiting-failed = Die Konten dieses Rechners konnten nicht gelesen werden

# Shown while the Accounts pane loads.
account-waiting-loading = Konten dieses Rechners werden gelesen…

# Label of the Sync server row.
account-sync-server = Sync-Server

# Label of the email row.
account-email = E-Mail

# Button that asks the server to mail a code, while the request runs.
account-sending = Wird gesendet…

# Button that asks the server to mail a code.
account-send-code = Code senden

# Cancel button of the sign-in steps.
account-cancel = Abbrechen

# Heading of the section where the server and email are typed.
account-sign-in = Anmelden

# Label of the sign-in code row.
# Same as English.
account-code = Code

# Label of the Recovery key row, in the sign-in step, on a locked Account's card, and on an Account's card.
account-recovery-key = Wiederherstellungsschlüssel

# Sign-in button of the code step, while the request runs.
account-signing-in = Anmeldung läuft…

# Sign-in button of the code step.
account-sign-in-button = Anmelden

# Button of the code step that goes back to the server and email.
account-use-another-address = Andere Adresse nutzen

# Heading of the section where the mailed code is typed.
account-enter-code = Code eingeben

# Button that tries a failed sign-out again.
account-try-again = Erneut versuchen

# Button that signs this Machine out of an Account without telling the server; keep it short.
account-sign-out-here-only = Nur auf diesem Rechner abmelden

# Title of the notice shown after a sign-out the server didn't hear.
account-still-signed-in = Sie sind auf diesem Rechner weiterhin angemeldet

# Button on an Account's card that signs this Machine out, while it runs.
account-signing-out = Abmeldung läuft…

# Button on an Account's card that signs this Machine out; a dialog follows.
account-sign-out-ellipsis = Abmelden…

# Button on an Account's card that shows or hides its Alias, Machines and key; keep it short.
# Same as English.
account-details = Details

# Button on the card of an Account this Machine was signed out of elsewhere.
account-sign-in-again = Erneut anmelden

# Button that removes an Account from this Machine, while it runs.
account-removing = Wird entfernt…

# Button that removes an Account from this Machine.
account-remove-from-machine = Von diesem Rechner entfernen

# Button that removes an Account anyway, losing changes the server never got; a dialog follows.
account-remove-anyway = Trotzdem entfernen…

# Title of the notice on a signed-out card.
account-signed-out-elsewhere = Anderswo abgemeldet

# Title of the notice on a signed-out card that has unsent changes. `{ $unsent }` is the line saying how many changes weren't sent.
account-signed-out-elsewhere-unsent = Anderswo abgemeldet · { $unsent }

# Button that opens the sign-in steps for another Account.
account-add-account = Konto hinzufügen

# Heading of the section listing the Accounts.
account-accounts = Konten

# Label of the Default Account row.
account-default-account = Standardkonto

# Shown in the Default Account picker while the choice is saved.
account-saving = Wird gespeichert…

# Tag on the row of the Machine the app runs on; keep it short.
account-this-machine = Dieser Rechner

# Button that signs another Machine out of the Account.
account-sign-out-machine = Abmelden

# Label of the Alias row on an Account's card.
# Same as English.
account-alias = Alias

# Button that unlocks an Account with its Recovery key, while it runs.
account-unlocking = Wird entsperrt…

# Button that unlocks an Account with its Recovery key.
account-unlock = Entsperren

# Label of the row showing an Account's key fingerprint.
account-key-fingerprint = Schlüssel-Fingerabdruck

# Button that makes a new Recovery key, while it runs.
account-making-new-key = Neuer Schlüssel wird erstellt…

# Button that makes a new Recovery key; a dialog asks first.
account-make-new-key = Neuen Wiederherstellungsschlüssel erstellen…

# Tooltip of the button that copies the key fingerprint.
account-copy-fingerprint = Fingerabdruck kopieren

# Button that closes the screen showing a new Recovery key.
account-done = Fertig

# Button that copies the Recovery key, after it was copied.
account-copied = Kopiert

# Button that copies the Recovery key.
account-copy = Kopieren

# Title of the dialog that asks before signing another Machine out. `{ $name }` is the Machine's name.
account-confirm-sign-out-title = { $name } abmelden?

# Body of that dialog. `{ $name }` is the Machine's name.
account-confirm-sign-out-description = { $name } nutzt das Konto dann nicht mehr und braucht zur erneuten Anmeldung einen neuen Code.

# Confirm button of that dialog.
account-confirm-sign-out-ok = Abmelden

# Body of the dialog that asks before a new Recovery key is made. `{ $email }` is the Account's address; `{ $note }` says that the old key stops working.
account-confirm-new-key-description = Für { $email }. { $note }

# Confirm button of that dialog.
account-confirm-new-key-ok = Neuen Schlüssel erstellen

# Title of the dialog that asks before removing an Account from this Machine. `{ $email }` is the Account's address.
account-confirm-remove-title = { $email } von diesem Rechner entfernen?

# Body of that dialog.
account-confirm-remove-description = Die Aufgaben und Projekte des Kontos verschwinden von diesem Rechner, ebenso Änderungen, die den Sync-Server nie erreicht haben. Der Server behält, was er schon hat.

# Confirm button of that dialog.
account-confirm-remove-ok = Entfernen

# Title of the dialog that asks before signing out of an Account on this Machine alone.
account-confirm-forget-title = Nur auf diesem Rechner abmelden?

# Body of that dialog.
account-confirm-forget-description = Die Aufgaben und Projekte dieses Kontos verschwinden von diesem Rechner. Der Sync-Server konnte nicht benachrichtigt werden und listet diesen Rechner weiter. Er lehnt dessen nächste Anmeldung ab, bis ein anderer Rechner oder der Betreiber des Servers ihn abmeldet.

# Confirm button of that dialog; keep it short.
account-confirm-forget-ok = Nur hier abmelden

# What the move dialog says when it can't count the Account's Skills, so it signs nothing out.
account-placement-unreadable = Die Skills dieses Kontos konnten nicht gelesen werden. Daher lässt sich nicht ermitteln, wie viele Einträge von diesem Rechner entfernt werden. Schließen Sie das Fenster und versuchen Sie es erneut.
