## Settings > Accounts: this Machine's Accounts on Sync servers, signing in
## with a mailed code, Recovery keys, the Machines under each Account.

# Settings > Accounts, first screen: what an Account is for, shown while this Machine isn't signed in.
account-signed-out-line = Connectez-vous à un serveur de synchronisation pour synchroniser les projets, automatisations et tâches de cette machine avec vos autres machines. Sans serveur, tout reste sur cette machine.

# Placeholder of the Sync server's address field.
# Same as English.
account-server-placeholder = https://sync.example.com

# Placeholder of the email field.
account-email-placeholder = vous@exemple.fr

# Placeholder of the sign-in code field (six digits).
# Same as English.
account-code-placeholder = 123456

# Error under the Sync server field when it is empty.
account-server-missing = Saisissez l’adresse du serveur de synchronisation.

# Error under the code field when it isn't six digits.
account-code-invalid = Un code comporte six chiffres.

# Description of the "Sign in" section heading.
account-sign-in-line = Le serveur envoie un code à six chiffres par e-mail. Si aucun compte n’est associé à cette adresse, il en crée un.

# Description under the "Sync server" row label.
account-server-row-line = L’adresse du serveur que vous exploitez.

# Description under the "Email" row label.
account-email-row-line = Où le serveur envoie le code.

# Description under the "Code" row label.
account-code-row-line = Six chiffres, reçus par e-mail.

# Description of the "Accounts" section heading.
account-accounts-line = Chaque compte utilise son propre serveur de synchronisation. Les projets, tâches, automatisations et compétences sont rattachés à un compte ou conservés uniquement sur cette machine.

# Description under the Alias row label (ADR 0100).
account-alias-row-line = Affiché ici à la place de l’adresse e-mail.

# Description under the Default Account row label.
account-default-account-line = Où démarrent les nouvelles discussions et tâches hors projet.

# Shown in an Account's card while the server lists no Machines.
account-no-machines = Aucune machine pour l’instant.

# Line above the code field. `{ $email }` is the address the code went to; keep the backticks, they mark code.
account-code-sent-line = Nous avons envoyé un code à `{ $email }`. Il est valable dix minutes.

# Line above the code field when signing in makes a new Account. `{ $server }` is the Sync server's address; keep the backticks.
account-new-account-line = La connexion crée un nouveau compte sur `{ $server }`.

# Note on the card of an Account this Machine was signed out of elsewhere.
account-signed-out-elsewhere-line = Une autre machine du compte, ou l’opérateur du serveur de synchronisation, a déconnecté cette machine. Ses tâches et projets restent ici mais ne se synchronisent plus tant que vous ne vous reconnectez pas.

# Line under the address on the card of an Account this Machine was signed out of. `{ $host }` is the server's host name.
account-card-signed-out = { $host } · Déconnectée ailleurs

# Line under the address on a card: when this Machine last synced. `{ $when }` is a relative time such as "5 min ago".
account-last-synced = Dernière synchronisation { $when }

# Line under the address on a card: how many changes the server doesn't have yet.
account-unsent = { $count ->
    [one] { $count } modification pas encore envoyée
   *[other] { $count } modifications pas encore envoyées
}

# Line under another Machine's name: when the server last heard from it. `{ $when }` is a relative time.
account-last-seen = Vue { $when }

# Line under another Machine's name when the server never heard from it.
account-not-seen-yet = Jamais vue

# Warning while the Sync server is silent after a failed sign-out.
account-stale-machines = Les machines ci-dessous datent de la dernière réponse du serveur.

# Shown while the Accounts pane has nothing to show because loading failed; the reason follows.
account-waiting-failed = Impossible de lire les comptes de cette machine

# Shown while the Accounts pane loads.
account-waiting-loading = Lecture des comptes de cette machine…

# Label of the Sync server row.
account-sync-server = Serveur de synchronisation

# Label of the email row.
account-email = E-mail

# Button that asks the server to mail a code, while the request runs.
account-sending = Envoi…

# Button that asks the server to mail a code.
account-send-code = Envoyer le code

# Cancel button of the sign-in steps.
account-cancel = Annuler

# Heading of the section where the server and email are typed.
account-sign-in = Connexion

# Label of the sign-in code row.
# Same as English.
account-code = Code

# Label of the Recovery key row, in the sign-in step, on a locked Account's card, and on an Account's card.
account-recovery-key = Clé de récupération

# Sign-in button of the code step, while the request runs.
account-signing-in = Connexion…

# Sign-in button of the code step.
account-sign-in-button = Se connecter

# Button of the code step that goes back to the server and email.
account-use-another-address = Utiliser une autre adresse

# Heading of the section where the mailed code is typed.
account-enter-code = Saisir le code

# Button that tries a failed sign-out again.
account-try-again = Réessayer

# Button that signs this Machine out of an Account without telling the server; keep it short.
account-sign-out-here-only = Se déconnecter ici seulement

# Title of the notice shown after a sign-out the server didn't hear.
account-still-signed-in = Vous êtes toujours connecté sur cette machine

# Button on an Account's card that signs this Machine out, while it runs.
account-signing-out = Déconnexion…

# Button on an Account's card that signs this Machine out; a dialog follows.
account-sign-out-ellipsis = Se déconnecter…

# Button on an Account's card that shows or hides its Alias, Machines and key; keep it short.
account-details = Détails

# Button on the card of an Account this Machine was signed out of elsewhere.
account-sign-in-again = Se reconnecter

# Button that removes an Account from this Machine, while it runs.
account-removing = Suppression…

# Button that removes an Account from this Machine.
account-remove-from-machine = Retirer de cette machine

# Button that removes an Account anyway, losing changes the server never got; a dialog follows.
account-remove-anyway = Retirer quand même…

# Title of the notice on a signed-out card.
account-signed-out-elsewhere = Déconnectée ailleurs

# Title of the notice on a signed-out card that has unsent changes. `{ $unsent }` is the line saying how many changes weren't sent.
account-signed-out-elsewhere-unsent = Déconnectée ailleurs · { $unsent }

# Button that opens the sign-in steps for another Account.
account-add-account = Ajouter un compte

# Heading of the section listing the Accounts.
account-accounts = Comptes

# Label of the Default Account row.
account-default-account = Compte par défaut

# Shown in the Default Account picker while the choice is saved.
account-saving = Enregistrement…

# Tag on the row of the Machine the app runs on; keep it short.
account-this-machine = Cette machine

# Button that signs another Machine out of the Account.
account-sign-out-machine = Déconnecter

# Label of the Alias row on an Account's card.
# Same as English.
account-alias = Alias

# Button that unlocks an Account with its Recovery key, while it runs.
account-unlocking = Déverrouillage…

# Button that unlocks an Account with its Recovery key.
account-unlock = Déverrouiller

# Label of the row showing an Account's key fingerprint.
account-key-fingerprint = Empreinte de la clé

# Button that makes a new Recovery key, while it runs.
account-making-new-key = Création d’une nouvelle clé…

# Button that makes a new Recovery key; a dialog asks first.
account-make-new-key = Créer une nouvelle clé de récupération…

# Tooltip of the button that copies the key fingerprint.
account-copy-fingerprint = Copier l’empreinte

# Button that closes the screen showing a new Recovery key.
account-done = Terminé

# Button that copies the Recovery key, after it was copied.
account-copied = Copié

# Button that copies the Recovery key.
account-copy = Copier

# Title of the dialog that asks before signing another Machine out. `{ $name }` is the Machine's name.
account-confirm-sign-out-title = Déconnecter { $name } ?

# Body of that dialog. `{ $name }` is the Machine's name.
account-confirm-sign-out-description = { $name } cesse d’utiliser le compte et aura besoin d’un nouveau code pour se reconnecter.

# Confirm button of that dialog.
account-confirm-sign-out-ok = Déconnecter

# Body of the dialog that asks before a new Recovery key is made. `{ $email }` is the Account's address; `{ $note }` says that the old key stops working.
account-confirm-new-key-description = Pour { $email }. { $note }

# Confirm button of that dialog.
account-confirm-new-key-ok = Créer une nouvelle clé

# Title of the dialog that asks before removing an Account from this Machine. `{ $email }` is the Account's address.
account-confirm-remove-title = Retirer { $email } de cette machine ?

# Body of that dialog.
account-confirm-remove-description = Ses tâches et projets quittent cette machine, tout comme les modifications qui n’ont jamais atteint le serveur de synchronisation. Le serveur conserve ce qu’il a déjà.

# Confirm button of that dialog.
account-confirm-remove-ok = Retirer

# Title of the dialog that asks before signing out of an Account on this Machine alone.
account-confirm-forget-title = Se déconnecter sur cette machine seulement ?

# Body of that dialog.
account-confirm-forget-description = Les tâches et projets de ce compte quittent cette machine. Le serveur de synchronisation n’a pas pu être prévenu : il continue de lister cette machine et refusera sa prochaine connexion tant qu’une autre machine ou l’opérateur du serveur ne l’aura pas déconnectée.

# Confirm button of that dialog; keep it short.
account-confirm-forget-ok = Se déconnecter ici seulement

# What the move dialog says when it can't count the Account's Skills, so it signs nothing out.
account-placement-unreadable = Impossible de lire les compétences de ce compte et de compter les éléments qui seront retirés de cette machine. Fermez cette fenêtre et réessayez.
