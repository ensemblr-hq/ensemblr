## The composer: its buttons, popups, strips, the model picker's words, and the dialogs that move things between Accounts.

# The composer button that opens the file chooser. Tooltip.
composer-attach-files = Επισύναψη αρχείων
# The Remove button on an Attachment chip. Tooltip.
composer-attachment-remove = Αφαίρεση αυτού του συνημμένου
# The composer's Stop button, while a turn runs. Tooltip and accessibility label.
composer-stop = Διακοπή
# The composer's Send button. Accessibility label; the tooltip is the send key.
composer-send = Αποστολή

# What the empty field says: $agent is the Harness's agent name, such as Claude. Keep it on one line.
composer-placeholder = Ρωτήστε τον { $agent }. / για εντολές, @ για αρχεία.

# Shown when a directory is dropped on the composer.
composer-attachments-no-folders = Ένας φάκελος δεν μπορεί να συνοδεύει ένα μήνυμα. Συνδέστε τον στην εργασία με το + κάτω από το πλαίσιο μηνύματος.

# Shown when a directory is dropped on the Quick panel, which has no button that attaches a Folder.
composer-attachments-no-folders-quick = Ένας φάκελος δεν μπορεί να συνοδεύει ένα μήνυμα. Ανοίξτε μια εργασία στο κύριο παράθυρο και συνδέστε τον εκεί.

# Shown when more files are added than a message takes. $max is the limit.
composer-attachments-too-many = Ένα μήνυμα δέχεται το πολύ { $max } συνημμένα.

## The "/" and "@" popups.

# The tag on a slash command that only works in Claude Code's terminal; keep it short.
composer-popup-terminal-only = Μόνο τερματικό
# The file popup, while the first search runs.
composer-popup-searching = Αναζήτηση αρχείων…
# The file popup, when nothing matched.
composer-popup-no-files = Κανένα αρχείο
# What the "@" popup calls where a file was found; keep it short.
composer-place-folder = Φάκελος
composer-place-project = Έργο
composer-place-scratch = Πρόχειρος χώρος
composer-place-output = Αποτέλεσμα
composer-place-home = Αρχικός φάκελος

## The model picker.

# What the model picker says for a model or thinking level left to the Harness when it can't name it.
composer-model-default = Προεπιλογή
# The model button's tooltip before the Harness has started and listed its models. $agent is the Harness's agent name.
composer-model-tip-empty = Τα μοντέλα εμφανίζονται μόλις ξεκινήσει ο { $agent }
# The model button's tooltip once models are listed.
composer-model-tip = Το μοντέλο και το επίπεδο σκέψης με τα οποία εκτελείται αυτή η εργασία, από το επόμενο μήνυμά της
# The picker's empty state. $agent is the Harness's agent name.
composer-model-empty = Τα μοντέλα εμφανίζονται μόλις ξεκινήσει ο { $agent }.
# Why another Harness's models can't be picked once the Task has sent. $harness is the Harness's name.
composer-model-held = Ξεκινήστε νέα εργασία για να χρησιμοποιήσετε το { $harness }
# The picker's footer menu heading for the Task's Access level.
composer-footer-access = Επίπεδο πρόσβασης
# The picker's footer menu heading for the Task's Approval mode.
composer-footer-approval = Λειτουργία έγκρισης

## The context window meter.

# The meter popover's title.
composer-context-title = Παράθυρο περιβάλλοντος
# How much of the context window is used. $percent is a whole number.
composer-context-used = { $percent }% σε χρήση

## The Folders this Machine hasn't mapped, above the composer.

# What the strip says when the daemon refused a message for Folders it can't name here.
composer-unmapped-refused = Ένας φάκελος δεν βρίσκεται σε αυτό το μηχάνημα.
# The strip's button that sends the message anyway, when one Folder is unmapped.
composer-unmapped-send-without-one = Αποστολή χωρίς αυτόν
# The same button when several Folders are unmapped.
composer-unmapped-send-without-many = Αποστολή χωρίς αυτούς
# The button that asks for the directory a Folder is in here, when several Folders are listed. $name is the Folder's name.
composer-unmapped-map-named = Αντιστοίχιση του { $name }…
# The same button when one Folder is listed.
composer-unmapped-map = Αντιστοίχιση…
# That button's tooltip for a Folder attached on another Machine. $machine is that Machine's name, $path where it sits.
composer-unmapped-attached-on = Συνδέθηκε στο { $machine } ως { $path }

## The voice button's status line.

# A failed dictation's button that tries again.
composer-voice-retry = Επανάληψη
# A failed dictation's button that downloads the speech model again.
composer-voice-redownload = Νέα λήψη

## The Ensemblr Bridge strip.

# The button that opens Settings' Ensemblr Bridge section; keep it short.
composer-bridge-defaults = Προεπιλογές…
# That button's tooltip.
composer-bridge-defaults-tip = Άνοιγμα της ενότητας Ensemblr Bridge στις Ρυθμίσεις

## Where a Task syncs: the Account chip and its menu, and the sign-out and move dialogs.

# The line under This Machine only in a picker.
composer-placement-this-machine-detail = Η εργασία μένει σε αυτό το μηχάνημα. Δεν αποστέλλεται σε διακομιστή συγχρονισμού.
# What a group, a picker or a mark calls a thing whose Account this Machine has left.
composer-placement-unknown-account = Άλλος λογαριασμός
# The composer's Account chip tooltip, after the Account's name and detail.
composer-placement-chip-tooltip = Πού συγχρονίζεται αυτή η εργασία. Ορίζεται πριν από την αποστολή.
# The name of the place for things that never sync.
composer-placement-this-machine-only = Μόνο αυτό το μηχάνημα
# The line under an Account this Machine has left, in a picker.
composer-placement-account-gone = Αυτό το μηχάνημα δεν είναι πλέον συνδεδεμένο σε αυτόν.
# The line under an Account that has an Alias. $email is its address, $host its server.
composer-placement-detail-alias = { $email } στο { $host }
# The line under an Account in a picker. $host is its server.
composer-placement-detail-syncs = Συγχρονίζεται μέσω του { $host }

# A count in the sign-out line.
composer-placement-count-project = { $count ->
    [one] 1 έργο
   *[other] { $count } έργα
}
composer-placement-count-task = { $count ->
    [one] 1 εργασία
   *[other] { $count } εργασίες
}
composer-placement-count-automation = { $count ->
    [one] 1 αυτοματισμός
   *[other] { $count } αυτοματισμοί
}
composer-placement-count-skill = { $count ->
    [one] 1 δεξιότητα
   *[other] { $count } δεξιότητες
}
# Joins the counts in the sign-out line. $rest is the earlier counts, already separated by commas.
composer-placement-list-end = { $rest } και { $last }

# The sign-out dialog's line when nothing of the Account is here.
composer-placement-leaving-none = Τίποτα από αυτόν τον λογαριασμό δεν βρίσκεται σε αυτό το μηχάνημα.
# What signing out removes. $list is the counts, such as "2 Projects and 1 Task". The Sync server keeps them.
composer-placement-leaving-kept = Αφαιρούνται από αυτό το μηχάνημα: { $list }. Ο διακομιστής συγχρονισμού τα κρατά και η νέα σύνδεση με το κλειδί ανάκτησης τα επαναφέρει.
# The same when a Project is among them.
composer-placement-leaving-kept-projects = Αφαιρούνται από αυτό το μηχάνημα: { $list }. Ο διακομιστής συγχρονισμού τα κρατά και η νέα σύνδεση με το κλειδί ανάκτησης τα επαναφέρει. Οι εργασίες, η μνήμη και οι αυτοματισμοί ενός έργου φεύγουν μαζί του.
# What signing out removes when this is the Account's last Machine, so the server keeps nothing.
composer-placement-leaving-last = Αφαιρούνται από αυτό το μηχάνημα: { $list }.
# The same when a Project is among them.
composer-placement-leaving-last-projects = Αφαιρούνται από αυτό το μηχάνημα: { $list }. Οι εργασίες, η μνήμη και οι αυτοματισμοί ενός έργου φεύγουν μαζί του.

# The warning when this Machine is the Account's last.
composer-placement-last-machine = Αυτό είναι το τελευταίο μηχάνημα του λογαριασμού. Η αποσύνδεσή του διαγράφει τον λογαριασμό και ό,τι περιέχει από τον διακομιστή συγχρονισμού. Δεν μπορεί να αναιρεθεί.
# The warning when the server's list of Machines hasn't been read.
composer-placement-last-machine-maybe = Αυτό το μηχάνημα μπορεί να είναι το τελευταίο του λογαριασμού: ο διακομιστής συγχρονισμού δεν είπε ποια μηχανήματα έχει. Αν είναι, η αποσύνδεσή του διαγράφει τον λογαριασμό και ό,τι περιέχει από τον διακομιστή συγχρονισμού. Δεν μπορεί να αναιρεθεί.
# The sign-out dialog's title. $account is the Account's address.
composer-placement-sign-out-question = Αποσύνδεση από το { $account };
# The sign-out dialog's title once the sign-out failed.
composer-placement-sign-out-failed = Δεν ήταν δυνατή η αποσύνδεση από το { $account }
# The sign-out dialog's checkbox, followed by a picker of where to move things.
composer-placement-move-first = Πρώτα μετακίνηση σε
# The sign-out dialog's body while it counts what leaves.
composer-placement-counting = Καταμέτρηση όσων φεύγουν από αυτό το μηχάνημα…
# The sign-out dialog's button while things move. $done is the one being moved, $total how many.
composer-placement-signing-progress = Μετακίνηση { $done } από { $total }…
# The sign-out dialog's button while it signs out.
composer-placement-signing-out = Αποσύνδεση…
# The sign-out dialog's button when this is the Account's last Machine.
composer-placement-sign-out-delete = Αποσύνδεση και διαγραφή λογαριασμού
# The sign-out dialog's button.
composer-placement-sign-out = Αποσύνδεση

# The move dialog's line for a Project: what moves with it. Nothing is removed from a server.
composer-placement-move-project = Οι εργασίες, οι οδηγίες, η μνήμη και οι αυτοματισμοί του μετακινούνται μαζί του.
# The same for a Project that syncs through $host, whose first copy is removed.
composer-placement-move-project-removed = Οι εργασίες, οι οδηγίες, η μνήμη και οι αυτοματισμοί του μετακινούνται μαζί του. Αφαιρείται οριστικά από το { $host }.
# The move dialog's line for an Automation.
composer-placement-move-automation = Οι εκτελέσεις του μετακινούνται μαζί του.
# The same for an Automation that syncs through $host.
composer-placement-move-automation-removed = Οι εκτελέσεις του μετακινούνται μαζί του. Αφαιρείται οριστικά από το { $host }.
# The move dialog's line for a Task or a Skill that syncs through $host.
composer-placement-move-removed = Αφαιρείται οριστικά από το { $host }.
# The move dialog's title. $name is the thing's name.
composer-placement-move-question = Μετακίνηση του «{ $name }»
# The move dialog's title once the move failed.
composer-placement-move-failed = Δεν ήταν δυνατή η μετακίνηση του «{ $name }»
# The move dialog's label before the picker of where to move to.
composer-placement-move-to = Μετακίνηση σε
# The move dialog's button while it moves.
composer-placement-moving = Μετακίνηση…
# The move dialog's button after a refusal.
composer-placement-move-retry = Επανάληψη
# The move dialog's button.
composer-placement-move = Μετακίνηση

# The strip above the composer for a message that takes files from another Account's things to the Task's server. $count is the number of files, $from picks the source (machine, others or account), $name is the Account's name, $host the server.
composer-placement-reach = Αυτό το μήνυμα στέλνει στο { $host } { $count ->
    [one] ένα αρχείο
   *[other] { $count } αρχεία
} { $from ->
    [machine] αποκλειστικά από αυτό το μηχάνημα
    [others] από άλλους λογαριασμούς
   *[account] από τον λογαριασμό { $name }
}.

## The Quick panel, the file right-click menu and the daemon start notices.

# Quick panel, Account picker button tooltip. $account is the Account the next click moves to.
composer-quick-account-tip = Πού συγχρονίζεται αυτή η συνομιλία. Κάντε κλικ για { $account }.

# Quick panel, line under the box while no Harness is set up.
composer-quick-setup-missing = Το Concierge δεν έχει ρυθμιστεί ακόμα.

# Quick panel, button beside that line; opens Concierge's Setup screen. Keep it short.
composer-quick-setup-open = Άνοιγμα του Concierge

# Quick panel, button that moves the Chat to the Main window. Keep it short.
composer-quick-pop-out = Μετακίνηση

# Quick panel, the agent's name before the daemon names a Harness; the subject of the sentences below.
composer-quick-agent-generic = Ο πράκτορας

# Quick panel, working line while the agent has not answered yet. $agent is its name.
composer-quick-thinking = Ο { $agent } σκέφτεται…

# Quick panel, card title when the Chat waits for a permission. $agent is its name.
composer-quick-permission-title = Ο { $agent } χρειάζεται άδεια για να συνεχίσει

# Quick panel, the card's explanation.
composer-quick-permission-why = Απαντήστε στο κύριο παράθυρο.

# Quick panel, the card's button; opens the permission in the Main window.
composer-quick-permission-review = Έλεγχος άδειας

# File menu, item that opens the file.
composer-menu-open = Άνοιγμα

# File menu, item that shows the file in the file manager.
composer-menu-show-in-folder = Εμφάνιση στον φάκελο

# File menu, item that asks which app opens the file.
composer-menu-open-with = Άνοιγμα με…

# File menu, item that puts the file's path on the clipboard.
composer-menu-copy-path = Αντιγραφή διαδρομής

# File menu, item that puts the picture on the clipboard.
composer-menu-copy-image = Αντιγραφή εικόνας

# File menu, item that makes a SKILL.md a new Skill.
composer-menu-add-to-skills = Προσθήκη στις δεξιότητες…

# File menu, greyed-out line when the file is gone.
composer-menu-missing = Το αρχείο δεν υπάρχει πια

# Error notice when copying a picture fails. $reason is the system's reason.
composer-menu-copy-image-failed = Δεν ήταν δυνατή η αντιγραφή της εικόνας. Δοκιμάστε ξανά. ({ $reason })

# Settings note under Restart on macOS: what restarting goes through.
composer-parts-service-restarts-launchd = Επανεκκινεί τον πράκτορα launchd του daemon.

# Settings note under Restart on Linux: what restarting goes through.
composer-parts-service-restarts-systemd = Επανεκκινεί τη μονάδα χρήστη systemd του daemon.

# Notice title when the app could not start the daemon.
composer-parts-service-failed-title = Δεν ήταν δυνατή η εκκίνηση του Concierge στο παρασκήνιο.

# Notice detail. $reason is why it failed.
composer-parts-service-failed-detail = Επιλέξτε «Επανάληψη» ή περιμένετε: το Concierge συνεχίζει να προσπαθεί. ({ $reason })

# Notice title when the daemon starts but keeps stopping.
composer-parts-service-stopping-title = Το Concierge σταματά συνεχώς στο παρασκήνιο.

# Notice detail. $log says where to look: a file path on macOS, a command on Linux.
composer-parts-service-stopping-detail = Επιλέξτε «Επανάληψη». Αν συνεχίσει να σταματά, το αρχείο καταγραφής του ίσως εξηγεί τον λόγο: { $log }.

# Notice title while the app starts the daemon.
composer-parts-service-starting = Εκκίνηση του Concierge…

# Shown in the history when Edit can't put a message back. $held is how many Attachments the message box holds, $most how many a message takes.
composer-too-many-attachments = Το πλαίσιο μηνύματος περιέχει { $held } συνημμένα, ενώ ένα μήνυμα δέχεται το πολύ { $most }. Αφαιρέστε μερικά και επιλέξτε ξανά Επεξεργασία.
