## Settings > Accounts: this Machine's Accounts on Sync servers, signing in
## with a mailed code, Recovery keys, the Machines under each Account.

# Settings > Accounts, first screen: what an Account is for, shown while this Machine isn't signed in.
account-signed-out-line = Sign in to a Sync server to keep this Machine's Projects, Automations and Tasks in sync with your other Machines. Without one, everything stays on this Machine.

# Placeholder of the Sync server's address field.
account-server-placeholder = https://sync.example.com

# Placeholder of the email field.
account-email-placeholder = you@example.com

# Placeholder of the sign-in code field (six digits).
account-code-placeholder = 123456

# Error under the Sync server field when it is empty.
account-server-missing = Enter the Sync server's address.

# Error under the code field when it isn't six digits.
account-code-invalid = A code is six digits.

# Description of the "Sign in" section heading.
account-sign-in-line = The server mails a six-digit code to the address. An address without an Account gets a new one.

# Description under the "Sync server" row label.
account-server-row-line = The address of the server you run.

# Description under the "Email" row label.
account-email-row-line = Where the server mails the code.

# Description under the "Code" row label.
account-code-row-line = Six digits, from the email.

# Description of the "Accounts" section heading.
account-accounts-line = Each Account syncs through its own Sync server. Every Project, Task, Automation and Skill lives in one of them, or on This Machine only.

# Description under the Alias row label (ADR 0100).
account-alias-row-line = Shown here in place of the email address.

# Description under the Default Account row label.
account-default-account-line = Where new Chats and Tasks outside a Project start.

# Shown in an Account's card while the server lists no Machines.
account-no-machines = No Machines listed yet.

# Line above the code field. `{ $email }` is the address the code went to; keep the backticks, they mark code.
account-code-sent-line = We sent a code to `{ $email }`. It works for ten minutes.

# Line above the code field when signing in makes a new Account. `{ $server }` is the Sync server's address; keep the backticks.
account-new-account-line = Signing in makes a new Account on `{ $server }`.

# Note on the card of an Account this Machine was signed out of elsewhere.
account-signed-out-elsewhere-line = Another Machine of the Account, or the Sync server's operator, signed this Machine out. Its Tasks and Projects stay here but don't sync until you sign in again.

# Line under the address on the card of an Account this Machine was signed out of. `{ $host }` is the server's host name.
account-card-signed-out = { $host } · Signed out elsewhere

# Line under the address on a card: when this Machine last synced. `{ $when }` is a relative time such as "5 min ago".
account-last-synced = Last synced { $when }

# Line under the address on a card: how many changes the server doesn't have yet.
account-unsent = { $count ->
    [one] { $count } change not sent yet
   *[other] { $count } changes not sent yet
}

# Line under another Machine's name: when the server last heard from it. `{ $when }` is a relative time.
account-last-seen = Last seen { $when }

# Line under another Machine's name when the server never heard from it.
account-not-seen-yet = Not seen yet

# Warning while the Sync server is silent after a failed sign-out.
account-stale-machines = The Machines below are from the last time it answered.

# Shown while the Accounts pane has nothing to show because loading failed; the reason follows.
account-waiting-failed = Couldn't read this Machine's Accounts

# Shown while the Accounts pane loads.
account-waiting-loading = Reading this Machine's Accounts…

# Label of the Sync server row.
account-sync-server = Sync server

# Label of the email row.
account-email = Email

# Button that asks the server to mail a code, while the request runs.
account-sending = Sending…

# Button that asks the server to mail a code.
account-send-code = Send code

# Cancel button of the sign-in steps.
account-cancel = Cancel

# Heading of the section where the server and email are typed.
account-sign-in = Sign in

# Label of the sign-in code row.
account-code = Code

# Label of the Recovery key row, in the sign-in step, on a locked Account's card, and on an Account's card.
account-recovery-key = Recovery key

# Sign-in button of the code step, while the request runs.
account-signing-in = Signing in…

# Sign-in button of the code step.
account-sign-in-button = Sign in

# Button of the code step that goes back to the server and email.
account-use-another-address = Use another address

# Heading of the section where the mailed code is typed.
account-enter-code = Enter the code

# Button that tries a failed sign-out again.
account-try-again = Try again

# Button that signs this Machine out of an Account without telling the server; keep it short.
account-sign-out-here-only = Sign out on this Machine only

# Title of the notice shown after a sign-out the server didn't hear.
account-still-signed-in = You're still signed in on this Machine

# Button on an Account's card that signs this Machine out, while it runs.
account-signing-out = Signing out…

# Button on an Account's card that signs this Machine out; a dialog follows.
account-sign-out-ellipsis = Sign out…

# Button on an Account's card that shows or hides its Alias, Machines and key; keep it short.
account-details = Details

# Button on the card of an Account this Machine was signed out of elsewhere.
account-sign-in-again = Sign in again

# Button that removes an Account from this Machine, while it runs.
account-removing = Removing…

# Button that removes an Account from this Machine.
account-remove-from-machine = Remove from this Machine

# Button that removes an Account anyway, losing changes the server never got; a dialog follows.
account-remove-anyway = Remove anyway…

# Title of the notice on a signed-out card.
account-signed-out-elsewhere = Signed out elsewhere

# Title of the notice on a signed-out card that has unsent changes. `{ $unsent }` is the line saying how many changes weren't sent.
account-signed-out-elsewhere-unsent = Signed out elsewhere · { $unsent }

# Button that opens the sign-in steps for another Account.
account-add-account = Add an Account

# Heading of the section listing the Accounts.
account-accounts = Accounts

# Label of the Default Account row.
account-default-account = Default Account

# Shown in the Default Account picker while the choice is saved.
account-saving = Saving…

# Tag on the row of the Machine the app runs on; keep it short.
account-this-machine = This Machine

# Button that signs another Machine out of the Account.
account-sign-out-machine = Sign out

# Label of the Alias row on an Account's card.
account-alias = Alias

# Button that unlocks an Account with its Recovery key, while it runs.
account-unlocking = Unlocking…

# Button that unlocks an Account with its Recovery key.
account-unlock = Unlock

# Label of the row showing an Account's key fingerprint.
account-key-fingerprint = Key fingerprint

# Button that makes a new Recovery key, while it runs.
account-making-new-key = Making a new key…

# Button that makes a new Recovery key; a dialog asks first.
account-make-new-key = Make a new Recovery key…

# Tooltip of the button that copies the key fingerprint.
account-copy-fingerprint = Copy the fingerprint

# Button that closes the screen showing a new Recovery key.
account-done = Done

# Button that copies the Recovery key, after it was copied.
account-copied = Copied

# Button that copies the Recovery key.
account-copy = Copy

# Title of the dialog that asks before signing another Machine out. `{ $name }` is the Machine's name.
account-confirm-sign-out-title = Sign { $name } out?

# Body of that dialog. `{ $name }` is the Machine's name.
account-confirm-sign-out-description = { $name } stops using the Account and needs a new code to sign in again.

# Confirm button of that dialog.
account-confirm-sign-out-ok = Sign out

# Body of the dialog that asks before a new Recovery key is made. `{ $email }` is the Account's address; `{ $note }` says that the old key stops working.
account-confirm-new-key-description = For { $email }. { $note }

# Confirm button of that dialog.
account-confirm-new-key-ok = Make a new key

# Title of the dialog that asks before removing an Account from this Machine. `{ $email }` is the Account's address.
account-confirm-remove-title = Remove { $email } from this Machine?

# Body of that dialog.
account-confirm-remove-description = Its Tasks and Projects leave this Machine, and so do the changes that never reached the Sync server. The server keeps what it already has.

# Confirm button of that dialog.
account-confirm-remove-ok = Remove

# Title of the dialog that asks before signing out of an Account on this Machine alone.
account-confirm-forget-title = Sign out on this Machine only?

# Body of that dialog.
account-confirm-forget-description = This Account's Tasks and Projects leave this Machine. The Sync server couldn't be told, so it still lists this Machine and refuses this Machine's next sign-in until another Machine or the server's operator signs it out.

# Confirm button of that dialog; keep it short.
account-confirm-forget-ok = Sign out on this Machine only

# What the move dialog says when it can't count the Account's Skills, so it signs nothing out.
account-placement-unreadable = Couldn't read this Account's Skills, so what leaves this Machine can't be counted. Close this and try again.
