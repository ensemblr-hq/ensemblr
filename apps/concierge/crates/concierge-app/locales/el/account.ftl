## Settings > Accounts: this Machine's Accounts on Sync servers, signing in
## with a mailed code, Recovery keys, the Machines under each Account.

# Settings > Accounts, first screen: what an Account is for, shown while this Machine isn't signed in.
account-signed-out-line = Συνδεθείτε σε έναν διακομιστή συγχρονισμού για να διατηρείτε συγχρονισμένα τα έργα, τους αυτοματισμούς και τις εργασίες αυτού του μηχανήματος με τα υπόλοιπα μηχανήματά σας. Χωρίς σύνδεση, όλα μένουν σε αυτό το μηχάνημα.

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
account-server-missing = Εισαγάγετε τη διεύθυνση του διακομιστή συγχρονισμού.

# Error under the code field when it isn't six digits.
account-code-invalid = Ο κωδικός έχει έξι ψηφία.

# Description of the "Sign in" section heading.
account-sign-in-line = Ο διακομιστής στέλνει με email έναν εξαψήφιο κωδικό στη διεύθυνση. Μια διεύθυνση χωρίς λογαριασμό παίρνει νέο λογαριασμό.

# Description under the "Sync server" row label.
account-server-row-line = Η διεύθυνση του διακομιστή που διαχειρίζεστε.

# Description under the "Email" row label.
account-email-row-line = Εκεί όπου ο διακομιστής στέλνει τον κωδικό.

# Description under the "Code" row label.
account-code-row-line = Έξι ψηφία, από το email.

# Description of the "Accounts" section heading.
account-accounts-line = Κάθε λογαριασμός συγχρονίζεται μέσω του δικού του διακομιστή συγχρονισμού. Κάθε έργο, εργασία, αυτοματισμός και δεξιότητα ανήκει σε έναν από αυτούς ή μόνο σε αυτό το μηχάνημα.

# Description under the Alias row label (ADR 0100).
account-alias-row-line = Εμφανίζεται εδώ αντί για τη διεύθυνση email.

# Description under the Default Account row label.
account-default-account-line = Εκεί όπου ξεκινούν οι νέες συνομιλίες και εργασίες εκτός έργου.

# Shown in an Account's card while the server lists no Machines.
account-no-machines = Δεν υπάρχουν ακόμα μηχανήματα στη λίστα.

# Line above the code field. `{ $email }` is the address the code went to; keep the backticks, they mark code.
account-code-sent-line = Στείλαμε έναν κωδικό στο `{ $email }`. Ισχύει για δέκα λεπτά.

# Line above the code field when signing in makes a new Account. `{ $server }` is the Sync server's address; keep the backticks.
account-new-account-line = Η σύνδεση δημιουργεί νέο λογαριασμό στο `{ $server }`.

# Note on the card of an Account this Machine was signed out of elsewhere.
account-signed-out-elsewhere-line = Άλλο μηχάνημα του λογαριασμού ή ο διαχειριστής του διακομιστή συγχρονισμού αποσύνδεσε αυτό το μηχάνημα. Οι εργασίες και τα έργα του παραμένουν εδώ, αλλά δεν συγχρονίζονται μέχρι να συνδεθείτε ξανά.

# Line under the address on the card of an Account this Machine was signed out of. `{ $host }` is the server's host name.
account-card-signed-out = { $host } · Αποσυνδέθηκε αλλού

# Line under the address on a card: when this Machine last synced. `{ $when }` is a relative time such as "5 min ago".
account-last-synced = Τελευταίος συγχρονισμός: { $when }

# Line under the address on a card: how many changes the server doesn't have yet.
account-unsent = { $count ->
    [one] { $count } αλλαγή δεν έχει σταλεί ακόμα
   *[other] { $count } αλλαγές δεν έχουν σταλεί ακόμα
}

# Line under another Machine's name: when the server last heard from it. `{ $when }` is a relative time.
account-last-seen = Τελευταία εμφάνιση: { $when }

# Line under another Machine's name when the server never heard from it.
account-not-seen-yet = Δεν έχει εμφανιστεί ακόμα

# Warning while the Sync server is silent after a failed sign-out.
account-stale-machines = Τα παρακάτω μηχανήματα προέρχονται από την τελευταία φορά που απάντησε.

# Shown while the Accounts pane has nothing to show because loading failed; the reason follows.
account-waiting-failed = Δεν ήταν δυνατή η ανάγνωση των λογαριασμών αυτού του μηχανήματος

# Shown while the Accounts pane loads.
account-waiting-loading = Ανάγνωση των λογαριασμών αυτού του μηχανήματος…

# Label of the Sync server row.
account-sync-server = Διακομιστής συγχρονισμού

# Label of the email row.
# Same as English.
account-email = Email

# Button that asks the server to mail a code, while the request runs.
account-sending = Αποστολή…

# Button that asks the server to mail a code.
account-send-code = Αποστολή κωδικού

# Cancel button of the sign-in steps.
account-cancel = Άκυρο

# Heading of the section where the server and email are typed.
account-sign-in = Σύνδεση

# Label of the sign-in code row.
account-code = Κωδικός

# Label of the Recovery key row, in the sign-in step, on a locked Account's card, and on an Account's card.
account-recovery-key = Κλειδί ανάκτησης

# Sign-in button of the code step, while the request runs.
account-signing-in = Σύνδεση…

# Sign-in button of the code step.
account-sign-in-button = Σύνδεση

# Button of the code step that goes back to the server and email.
account-use-another-address = Χρήση άλλης διεύθυνσης

# Heading of the section where the mailed code is typed.
account-enter-code = Εισαγωγή κωδικού

# Button that tries a failed sign-out again.
account-try-again = Επανάληψη

# Button that signs this Machine out of an Account without telling the server; keep it short.
account-sign-out-here-only = Αποσύνδεση μόνο σε αυτό το μηχάνημα

# Title of the notice shown after a sign-out the server didn't hear.
account-still-signed-in = Εξακολουθείτε να είστε συνδεδεμένοι σε αυτό το μηχάνημα

# Button on an Account's card that signs this Machine out, while it runs.
account-signing-out = Αποσύνδεση…

# Button on an Account's card that signs this Machine out; a dialog follows.
account-sign-out-ellipsis = Αποσύνδεση…

# Button on an Account's card that shows or hides its Alias, Machines and key; keep it short.
account-details = Λεπτομέρειες

# Button on the card of an Account this Machine was signed out of elsewhere.
account-sign-in-again = Σύνδεση ξανά

# Button that removes an Account from this Machine, while it runs.
account-removing = Αφαίρεση…

# Button that removes an Account from this Machine.
account-remove-from-machine = Αφαίρεση από αυτό το μηχάνημα

# Button that removes an Account anyway, losing changes the server never got; a dialog follows.
account-remove-anyway = Αφαίρεση παρ' όλα αυτά…

# Title of the notice on a signed-out card.
account-signed-out-elsewhere = Αποσυνδέθηκε αλλού

# Title of the notice on a signed-out card that has unsent changes. `{ $unsent }` is the line saying how many changes weren't sent.
account-signed-out-elsewhere-unsent = Αποσυνδέθηκε αλλού · { $unsent }

# Button that opens the sign-in steps for another Account.
account-add-account = Προσθήκη λογαριασμού

# Heading of the section listing the Accounts.
account-accounts = Λογαριασμοί

# Label of the Default Account row.
account-default-account = Προεπιλεγμένος λογαριασμός

# Shown in the Default Account picker while the choice is saved.
account-saving = Αποθήκευση…

# Tag on the row of the Machine the app runs on; keep it short.
account-this-machine = Αυτό το μηχάνημα

# Button that signs another Machine out of the Account.
account-sign-out-machine = Αποσύνδεση

# Label of the Alias row on an Account's card.
account-alias = Ψευδώνυμο

# Button that unlocks an Account with its Recovery key, while it runs.
account-unlocking = Ξεκλείδωμα…

# Button that unlocks an Account with its Recovery key.
account-unlock = Ξεκλείδωμα

# Label of the row showing an Account's key fingerprint.
account-key-fingerprint = Αποτύπωμα κλειδιού

# Button that makes a new Recovery key, while it runs.
account-making-new-key = Δημιουργία νέου κλειδιού…

# Button that makes a new Recovery key; a dialog asks first.
account-make-new-key = Δημιουργία νέου κλειδιού ανάκτησης…

# Tooltip of the button that copies the key fingerprint.
account-copy-fingerprint = Αντιγραφή του αποτυπώματος

# Button that closes the screen showing a new Recovery key.
account-done = Τέλος

# Button that copies the Recovery key, after it was copied.
account-copied = Αντιγράφηκε

# Button that copies the Recovery key.
account-copy = Αντιγραφή

# Title of the dialog that asks before signing another Machine out. `{ $name }` is the Machine's name.
account-confirm-sign-out-title = Αποσύνδεση του { $name };

# Body of that dialog. `{ $name }` is the Machine's name.
account-confirm-sign-out-description = Το { $name } σταματά να χρησιμοποιεί τον λογαριασμό και χρειάζεται νέο κωδικό για να συνδεθεί ξανά.

# Confirm button of that dialog.
account-confirm-sign-out-ok = Αποσύνδεση

# Body of the dialog that asks before a new Recovery key is made. `{ $email }` is the Account's address; `{ $note }` says that the old key stops working.
account-confirm-new-key-description = Για το { $email }. { $note }

# Confirm button of that dialog.
account-confirm-new-key-ok = Δημιουργία νέου κλειδιού

# Title of the dialog that asks before removing an Account from this Machine. `{ $email }` is the Account's address.
account-confirm-remove-title = Αφαίρεση του { $email } από αυτό το μηχάνημα;

# Body of that dialog.
account-confirm-remove-description = Οι εργασίες και τα έργα του φεύγουν από αυτό το μηχάνημα, όπως και οι αλλαγές που δεν έφτασαν ποτέ στον διακομιστή συγχρονισμού. Ο διακομιστής κρατά ό,τι έχει ήδη.

# Confirm button of that dialog.
account-confirm-remove-ok = Αφαίρεση

# Title of the dialog that asks before signing out of an Account on this Machine alone.
account-confirm-forget-title = Αποσύνδεση μόνο σε αυτό το μηχάνημα;

# Body of that dialog.
account-confirm-forget-description = Οι εργασίες και τα έργα αυτού του λογαριασμού φεύγουν από αυτό το μηχάνημα. Ο διακομιστής συγχρονισμού δεν ειδοποιήθηκε, οπότε εξακολουθεί να το έχει στη λίστα και θα αρνηθεί την επόμενη σύνδεσή του, μέχρι να το αποσυνδέσει άλλο μηχάνημα ή ο διαχειριστής του διακομιστή.

# Confirm button of that dialog; keep it short.
account-confirm-forget-ok = Αποσύνδεση μόνο εδώ

# What the move dialog says when it can't count the Account's Skills, so it signs nothing out.
account-placement-unreadable = Δεν ήταν δυνατή η ανάγνωση των δεξιοτήτων αυτού του λογαριασμού, οπότε δεν μπορεί να μετρηθεί τι φεύγει από αυτό το μηχάνημα. Κλείστε το και δοκιμάστε ξανά.
