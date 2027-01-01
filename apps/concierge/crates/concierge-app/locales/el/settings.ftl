
## Settings: the model and state layers (defaults, storage, network, about, shortcuts, skills, open at login, keys)

# Defaults for new Tasks, line at the top of the pane. `concierge chat` is a command; keep it in backticks.
settings-m-defaults-applies-to = Ισχύουν για νέες εργασίες από το κύριο παράθυρο, το Γρήγορο πάνελ και το `concierge chat`. Οι αυτοματισμοί κρατούν τις δικές τους ρυθμίσεις.

# Defaults for new Tasks, note under the "Follow my last choice" switch.
settings-m-defaults-follow-note = Όταν αλλάζετε το επίπεδο πρόσβασης ή τη λειτουργία έγκρισης μιας εργασίας, οι νέες εργασίες ξεκινούν και αυτές με αυτό.

# Note after a change switched Grants off. { $name } is a Grant such as Browser control, { $level } the Access level.
settings-m-defaults-off-one = Το { $name } είναι πλέον ανενεργό: το { $level } δεν το επιτρέπει.

# Same for several Grants. { $names } is a list of Grants.
settings-m-defaults-off-many = Τα { $names } είναι πλέον ανενεργά: το { $level } δεν τα επιτρέπει.

# Confirm dialog title before every new Task starts at Full access.
settings-m-defaults-full-title = Να ξεκινά κάθε νέα εργασία με Πλήρη πρόσβαση;

# Confirm dialog text for Full access.
settings-m-defaults-full-detail = Οι νέες εργασίες ενεργούν ως εσείς, χωρίς περιορισμό.

# Confirm button for Full access.
settings-m-defaults-full-confirm = Χρήση Πλήρους πρόσβασης

# Confirm dialog title before every new Task starts in Never ask mode.
settings-m-defaults-never-ask-title = Να ξεκινά κάθε νέα εργασία με τη λειτουργία Χωρίς ερώτηση;

# Confirm dialog title before every new Task starts in Auto mode.
settings-m-defaults-auto-title = Να ξεκινά κάθε νέα εργασία με τη λειτουργία Αυτόματα;

# Confirm dialog text for Auto mode.
settings-m-defaults-auto-detail = Οι νέες εργασίες θα προχωρούν σε οτιδήποτε εντός του επιπέδου πρόσβασής τους χωρίς να ρωτούν.

# Confirm button for Auto mode.
settings-m-defaults-auto-confirm = Χρήση Αυτόματα

# Confirm dialog title before a Grant is on for every new Task. { $grant } is the Grant's name.
settings-m-defaults-grant-title = Να ξεκινά κάθε νέα εργασία με: { $grant };

# Confirm dialog text for the browser control Grant.
settings-m-defaults-grant-detail-browser = Οι νέες εργασίες θα μπορούν να χρησιμοποιούν το πραγματικό πρόγραμμα περιήγησής σας, όπου έχετε συνδεθεί.

# Confirm dialog text for the computer use Grant.
settings-m-defaults-grant-detail-computer = Οι νέες εργασίες θα μπορούν να βλέπουν την οθόνη σας και να χειρίζονται το ποντίκι και το πληκτρολόγιο, αφού το επιτρέψετε σε κάθε γύρο.

# Confirm button for a Grant. { $grant } is the Grant's name.
settings-m-defaults-grant-confirm = Ενεργοποίηση: { $grant }

# Access level row note. { $note } is what the level allows, { $names } the Grants it switches off.
settings-m-defaults-level-switches-off = { $note } Απενεργοποιεί: { $names }.

# Approval mode row note for Ask.
settings-m-defaults-mode-ask = Ρωτά πριν από κάθε εγγραφή, εντολή shell και εξωτερική ενέργεια.

# Approval mode row note for Auto.
settings-m-defaults-mode-auto = Προχωρά, αλλά ρωτά πριν διαγράψει οριστικά εκτός του πρόχειρου χώρου της εργασίας.

# Approval mode row note for Never ask. Ask first is a Connector setting.
settings-m-defaults-mode-never-ask = Δεν σταματά να ρωτήσει, εκτός από τα Connectors που έχουν οριστεί σε Ερώτηση πρώτα.

# Model and thinking level lists, first row: Claude Code's own default.
settings-m-defaults-claude-code-default = Προεπιλογή του Claude Code

# Model list, shown while Claude Code has not said which models it offers.
settings-m-defaults-models-unknown = Τα μοντέλα εμφανίζονται μόλις ξεκινήσει ο Claude.

# Model list, line under the first row when Claude Code gives no description.
settings-m-defaults-whichever-model = Όποιο μοντέλο επιλέξει το Claude Code.

# Model list, line under the first row when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-in-use-until = Σε χρήση μέχρι το Claude Code να προσφέρει ξανά το { $name }.

# Model list, warning when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-no-longer-offered = Το Claude Code δεν προσφέρει πλέον το { $name }. Οι νέες εργασίες ξεκινούν με την προεπιλογή του Claude Code.

# Model name with the 1M token context suffix. { $name } is the model alias, such as Sonnet.
settings-m-defaults-wide-context = { $name } (περιβάλλον 1M)

# Thinking level row, line under Claude Code default.
settings-m-defaults-think-default-detail = Το Claude Code αποφασίζει πόσο θα σκεφτεί.

# Thinking level row name.
settings-m-defaults-think-low = Χαμηλό

# Thinking level row, line under Low.
settings-m-defaults-think-low-detail = Το γρηγορότερο

# Thinking level row name.
settings-m-defaults-think-medium = Μεσαίο

# Thinking level row, line under Medium.
settings-m-defaults-think-medium-detail = Ισορροπημένο

# Thinking level row name.
settings-m-defaults-think-high = Υψηλό

# Thinking level row, line under High.
settings-m-defaults-think-high-detail = Βαθύτερο

# Thinking level row name.
settings-m-defaults-think-xhigh = Πολύ υψηλό

# Thinking level row, line under Extra high.
settings-m-defaults-think-xhigh-detail = Ακόμα βαθύτερο

# Thinking level row name.
settings-m-defaults-think-max = Μέγιστο

# Thinking level row, line under Max.
settings-m-defaults-think-max-detail = Το βαθύτερο

# Storage settings, line at the top of the pane.
settings-m-storage-intro = Οι εργασίες σας και ό,τι κρατούν σε αυτόν τον υπολογιστή το Concierge και οι εργασίες του, μαζί με τις διαγραμμένες εργασίες. Τα αρχεία που αφαιρείτε εδώ πηγαίνουν στον κάδο απορριμμάτων.

# Storage settings, line under the "Clean up deleted Tasks" button: what it takes and what it leaves.
settings-m-storage-cleanup-line = Ο πρόχειρος χώρος τους και τα αρχεία συνεδριών των πρακτόρων τους. Τα αρχεία που δημιούργησαν στους φακέλους ή στον αρχικό φάκελό σας μένουν: αφαιρέστε τα ένα ένα στις Εργασίες.

# Storage settings, line above the list of Tasks.
settings-m-storage-tasks-line = Κάθε ενεργή εργασία και κάθε διαγραμμένη που έχει ακόμα αρχεία στον δίσκο, με ό,τι κρατά. Επιλέξτε πολλές για να τις διαγράψετε μαζί.

# Storage settings, line above the orphans: files that belong to no Task.
settings-m-storage-orphans-line = Φάκελοι πρόχειρου χώρου και αρχεία του Claude Code που δεν ανήκουν σε καμία εργασία γνωστή στο Concierge.

# Storage settings, note under the speech model row: what removing it costs.
settings-m-storage-speech-model-note = Η υπαγόρευση κατεβάζει ξανά το μοντέλο που χρειάζεται την επόμενη φορά που θα χρησιμοποιηθεί.

# Storage settings, tooltip on a disabled Move to trash button for a live Task's Scratch or Claude Code files.
settings-m-storage-in-use = Η εργασία το χρησιμοποιεί ακόμα. Διαγράψτε την εργασία για να το αφαιρέσετε.

# Storage settings, tooltip on a disabled Move to trash button for an Output outside the cleanable folders.
settings-m-storage-outside = Βρίσκεται εκτός των φακέλων που επιτρέπεται να καθαρίσει το Concierge.

# Storage settings, title for a Task that has no title yet.
settings-m-storage-untitled = Χωρίς τίτλο

# Storage settings, filter choice: all Tasks, live and deleted.
settings-m-storage-shown-all = Όλες

# Storage settings, filter choice: only Tasks that were not deleted.
settings-m-storage-shown-live = Ενεργές

# Storage settings, filter choice: only deleted Tasks.
settings-m-storage-shown-deleted = Διαγραμμένες

# Storage settings, sort choice: largest first.
settings-m-storage-sort-size = Μέγεθος

# Storage settings, sort choice: latest first.
settings-m-storage-sort-date = Ημερομηνία

# Storage settings, Project filter choice for a Project without a name.
settings-m-storage-unnamed-project = Έργο χωρίς όνομα

# Storage settings, Project filter choice for Tasks in no Project.
settings-m-storage-no-project = Χωρίς έργο

# Storage settings, Project filter button when no Project is picked.
settings-m-storage-all-projects = Όλα τα έργα

# Dialog title before a deleted Task is removed from the Sync server. { $title } is the Task's title.
settings-m-storage-remove-title = Αφαίρεση του «{ $title }» από τον διακομιστή;

# Dialog text under that title. { $server } is the Sync server's host.
settings-m-storage-remove-note = Το ιστορικό, τα αρχεία και τα δημοσιευμένα αντίγραφά της διαγράφονται οριστικά από το { $server } και κάθε μηχάνημα που την έχει, δικό σας ή όσων τη μοιράστηκαν, αφαιρεί το αντίγραφό του στον επόμενο συγχρονισμό. Ένα μηχάνημα που δεν έχει συγχρονιστεί από τότε κρατά το αντίγραφό του μέχρι να συγχρονιστεί. Δεν μπορεί να αναιρεθεί.

# Task title used inside the remove-from-server question when the Task has no title.
settings-m-storage-untitled-task = Εργασία χωρίς τίτλο

# Line under a Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-active = Ενεργή { $when }

# Line under a deleted Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-deleted = Διαγράφηκε { $when }

# Storage totals bar legend: Task Scratch folders.
settings-m-storage-share-scratch = Πρόχειρος χώρος

# Storage totals bar legend: files attached to messages.
settings-m-storage-share-attachments = Συνημμένα

# Storage totals bar legend: Outputs kept outside a Scratch folder.
settings-m-storage-share-outputs-elsewhere = Αποτελέσματα εκτός πρόχειρου χώρου

# Storage totals bar legend: Claude Code session files.
settings-m-storage-share-claude-sessions = Συνεδρίες Claude Code

# Storage totals bar legend: Codex session files.
settings-m-storage-share-codex-sessions = Συνεδρίες Codex

# Storage totals bar legend: Pi session files.
settings-m-storage-share-pi-sessions = Συνεδρίες Pi

# Storage totals bar legend: Muse Code session files.
settings-m-storage-share-muse-sessions = Συνεδρίες Muse Code

# Storage totals bar legend: downloaded speech models.
settings-m-storage-share-speech-models = Μοντέλα ομιλίας

# Storage totals bar legend: Concierge's database.
settings-m-storage-share-database = Βάση δεδομένων

# Storage item kind label: a Scratch folder.
settings-m-storage-kind-scratch = Πρόχειρος χώρος

# Storage item kind label: an Output the Task created.
settings-m-storage-kind-created = Δημιουργήθηκε

# Storage item kind label: an Output the Task changed.
settings-m-storage-kind-changed = Άλλαξε

# Storage item kind label: a folder the Task works in.
settings-m-storage-kind-work-folder = Φάκελος εργασίας

# Storage item kind label: the downloaded speech model.
settings-m-storage-kind-speech-model = Μοντέλα ομιλίας

# Storage item line when the file is gone.
settings-m-storage-missing = Λείπει

# Storage item line. { $size } is a size such as 2.1 MB.
settings-m-storage-in-attachments = { $size } σε συνημμένα

# Storage item line for an Output or work folder inside the Task's Scratch.
settings-m-storage-in-scratch = Στον πρόχειρο χώρο της

# Summary of files a bulk action moves to the trash, such as "3 items, 2.1 MB".
settings-m-storage-batch-summary = { $count ->
    [one] { $count } στοιχείο, { $size }
   *[other] { $count } στοιχεία, { $size }
}

# Count of files, such as "3 items".
settings-m-storage-items = { $count ->
    [one] { $count } στοιχείο
   *[other] { $count } στοιχεία
}

# Message after files were moved to the trash. { $size } is the space freed.
settings-m-storage-trashed = { $count ->
    [one] Μεταφέρθηκε { $count } στοιχείο ({ $size }) στον κάδο απορριμμάτων.
   *[other] Μεταφέρθηκαν { $count } στοιχεία ({ $size }) στον κάδο απορριμμάτων.
}

# Storage settings, tooltip on a deleted Task that can't be picked for bulk cleanup.
settings-m-storage-nothing-to-clean = Έμειναν μόνο αρχεία στους φακέλους ή στον αρχικό φάκελό σας: αφαιρέστε τα ένα ένα.

settings-m-storage-hidden-tasks = { $count ->
    [one] Αποκρύπτεται { $count } διαγραμμένη εργασία χωρίς αρχεία στον δίσκο.
   *[other] Αποκρύπτονται { $count } διαγραμμένες εργασίες χωρίς αρχεία στον δίσκο.
}

# Storage settings, bulk summary under the list. "Tasks" are Concierge Tasks.
settings-m-storage-bulk-summary = { $count ->
    [one] { $count } εργασία, { $size }
   *[other] { $count } εργασίες, { $size }
}

# Dialog title before deleting one picked Task. { $title } is the Task's title.
settings-m-storage-bulk-delete-one = Διαγραφή του «{ $title }»;

# Dialog title before deleting several picked Tasks.
settings-m-storage-bulk-delete-many = { $count ->
    [one] Διαγραφή { $count } εργασίας;
   *[other] Διαγραφή { $count } εργασιών;
}

# Dialog text when the one picked Task was deleted already. { $size } is the space its files take.
settings-m-storage-bulk-description-already-one = Έχει ήδη διαγραφεί. Ο πρόχειρος χώρος και τα αρχεία συνεδριών της ({ $size }) μεταφέρονται στον κάδο απορριμμάτων. Τα αρχεία που δημιούργησε στους φακέλους ή στον αρχικό φάκελό σας μένουν.

# Dialog text when every picked Task was deleted already.
settings-m-storage-bulk-description-already-many = Έχουν ήδη διαγραφεί. Ο πρόχειρος χώρος και τα αρχεία συνεδριών τους ({ $size }) μεταφέρονται στον κάδο απορριμμάτων. Τα αρχεία που δημιούργησαν στους φακέλους ή στον αρχικό φάκελό σας μένουν.

# Dialog text when the one picked Task is live.
settings-m-storage-bulk-description-live-one = Η συνομιλία της φεύγει και ο πρόχειρος χώρος και τα αρχεία συνεδριών της ({ $size }) μεταφέρονται στον κάδο απορριμμάτων. Τα αρχεία που δημιούργησε στους φακέλους ή στον αρχικό φάκελό σας μένουν.

# Dialog text when several live Tasks are picked.
settings-m-storage-bulk-description-live-many = Οι συνομιλίες τους φεύγουν και ο πρόχειρος χώρος και τα αρχεία συνεδριών τους ({ $size }) μεταφέρονται στον κάδο απορριμμάτων. Τα αρχεία που δημιούργησαν στους φακέλους ή στον αρχικό φάκελό σας μένουν.

# Dialog text when live Tasks are picked together with exactly one that was deleted already.
settings-m-storage-bulk-description-mixed-one = Οι συνομιλίες τους φεύγουν και ο πρόχειρος χώρος και τα αρχεία συνεδριών τους ({ $size }) μεταφέρονται στον κάδο απορριμμάτων. Μία από αυτές έχει ήδη διαγραφεί και έχει μόνο αρχεία. Τα αρχεία που δημιούργησαν στους φακέλους ή στον αρχικό φάκελό σας μένουν.

# Dialog text when live Tasks are picked together with { $already } that were deleted already (two or more).
settings-m-storage-bulk-description-mixed-many = Οι συνομιλίες τους φεύγουν και ο πρόχειρος χώρος και τα αρχεία συνεδριών τους ({ $size }) μεταφέρονται στον κάδο απορριμμάτων. { $already } από αυτές έχουν ήδη διαγραφεί και έχουν μόνο αρχεία. Τα αρχεία που δημιούργησαν στους φακέλους ή στον αρχικό φάκελό σας μένουν.

# Storage settings, row over the list while nothing is picked.
settings-m-storage-select-all = Επιλογή όλων

# Storage settings, row over the list. { $picked } of { $selectable } Tasks are picked and take { $size }.
settings-m-storage-selection-line = { $picked } από { $selectable } επιλεγμένες · { $size }

# Message after Tasks were deleted from the Storage list.
settings-m-storage-bulk-deleted = { $count ->
    [one] Διαγράφηκε { $count } εργασία.
   *[other] Διαγράφηκαν { $count } εργασίες.
}

# Error when the one live Task could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-one = Δεν ήταν δυνατή η διαγραφή της εργασίας. ({ $error })

# Error when some of several live Tasks could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-many = Δεν ήταν δυνατή η διαγραφή { $failed } από { $asked } εργασίες. ({ $error })

# Delete Task dialog text when the Task's storage was not read yet.
settings-m-storage-deletion-general = Η συνομιλία της φεύγει και ο πρόχειρος χώρος και τα αρχεία συνεδριών της μεταφέρονται στον κάδο απορριμμάτων. Τα αρχεία που άλλαξε στους φακέλους σας μένουν.

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-scratch = ο πρόχειρος χώρος της ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-claude = η συνεδρία της στο Claude Code ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-codex = η συνεδρία της στο Codex ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-pi = η συνεδρία της στο Pi ({ $size })

# Part of the delete question: the Muse Code session. { $size } is its size, such as 48 KB.
settings-m-storage-deletion-muse = η συνεδρία της στο Muse Code ({ $size })

# Delete Task dialog text when no files go to the trash.
settings-m-storage-deletion-nothing = Η συνομιλία της φεύγει.

# Delete Task dialog text when one thing goes to the trash. { $what } is such as "its Scratch (2.1 MB)".
settings-m-storage-deletion-one = Η συνομιλία της φεύγει και μεταφέρεται στον κάδο απορριμμάτων: { $what }.

# Delete Task dialog text when two things go to the trash.
settings-m-storage-deletion-two = Η συνομιλία της φεύγει και μεταφέρονται στον κάδο απορριμμάτων: { $first } και { $second }.

# Delete Task dialog, added after the text above when the Task created Outputs outside its Scratch.
settings-m-storage-deletion-with-outputs = { $moved } Δημιούργησε επίσης τα παρακάτω αρχεία. Μένουν, εκτός αν τα επιλέξετε.

# Network settings, line at the top of the pane: what the lists are for and when a change takes hold.
settings-m-network-applies-to = Ισχύει για κάθε εργασία και εκτέλεση κάτω από την Πρόσβαση στον αρχικό φάκελο, την επόμενη φορά που ξεκινά ο πράκτοράς της. Ένας που εκτελείται ήδη κρατά τους hosts με τους οποίους ξεκίνησε.

# Network settings note on what no list can do. `:28981` is a port.
settings-m-network-ports-note = Κάτω από την Πρόσβαση στον αρχικό φάκελο, οι εργασίες φτάνουν μόνο στις θύρες 80 και 443. Για άλλη θύρα, όπως το Paperless στο `:28981`, χρησιμοποιήστε την Πρόσβαση στον αρχικό φάκελο.

# Network settings note on why a host on this computer can stay blocked after it was added.
settings-m-network-localhost-note = Ένα όνομα που δείχνει μόνο σε αυτόν τον υπολογιστή παραμένει αποκλεισμένο, εκτός αν αναφέρονται και το `localhost` ή η διεύθυνσή του.

# Network settings line above the user's own hosts. Folder access and Sandboxed are access levels.
settings-m-network-your-hosts-line = Η Πρόσβαση σε φάκελο φτάνει σε αυτούς. Το Σε sandbox όχι: μένει στους hosts που χρειάζεται το Harness του.

# Network settings line above a Connector's hosts. Home access, Sandboxed are access levels.
settings-m-network-servers-line = Κάθε Connector φτάνει στους hosts του σε κάθε επίπεδο κάτω από την Πρόσβαση στον αρχικό φάκελο, και στο Σε sandbox.

# Network settings line above the built-in hosts.
settings-m-network-built-in-line = Κάθε εργασία τους έχει ήδη.

# Network settings line above the hosts a Task's proxy refused.
settings-m-network-refused-line = Προσθέστε έναν host για να τον φτάνει η Πρόσβαση σε φάκελο. Οι εργασίες δοκίμασαν αυτούς και απορρίφθηκαν.

# Alert note when the network settings file is invalid; what is wrong with the file shows under it.
settings-m-network-problem-note = Οι εργασίες κάτω από την Πλήρη πρόσβαση δεν μπορούν να ξεκινήσουν μέχρι να διορθωθεί το αρχείο ρυθμίσεων δικτύου. Ανοίξτε το, διορθώστε το πρόβλημα παρακάτω και δοκιμάστε ξανά.

# Placeholder of the host field while it is empty.
# Same as English.
settings-m-network-placeholder = example.com

# Refusal under the host field when the host is already listed. { $host } is the typed host.
settings-m-network-already-in-list = Το `{ $host }` υπάρχει ήδη σε αυτήν τη λίστα.

# Refusal under the host field when a listed pattern covers the typed host.
settings-m-network-list-covers = Το `{ $listed }` σε αυτήν τη λίστα καλύπτει ήδη το `{ $host }`.

settings-m-network-invalid = Το `{ $host }` δεν είναι όνομα κεντρικού υπολογιστή, χαρακτήρας μπαλαντέρ `*.` ή διεύθυνση IP.
settings-m-network-apex = Καλύπτει τους υποτομείς του { $apex }, όχι το ίδιο το { $apex }. Προσθέστε το { $apex } ξεχωριστά αν το χρειάζεστε κι αυτό.
settings-m-network-shared-service = Το { $service } φιλοξενεί ιστότοπους οποιουδήποτε, οπότε το *.{ $service } επιτρέπει στις εργασίες να φτάνουν σε όλους, ακόμη και ξένων. Δηλώστε καλύτερα τον ακριβή κεντρικό υπολογιστή.
settings-m-network-top-level = Το *.{ $domain } καλύπτει κάθε ιστότοπο κάτω από το .{ $domain }. Δηλώστε καλύτερα τους κεντρικούς υπολογιστές που χρειάζεστε.

# Refusal under the host field when a built-in host is reached at every access level.
settings-m-network-reached-every-level = Κάθε επίπεδο φτάνει ήδη στο `{ $host }`.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-every-level-through = Κάθε επίπεδο φτάνει ήδη στο `{ $host }`, μέσω του `{ $through }`.

# Refusal under the host field when a built-in host is reached by Folder access.
settings-m-network-reached-folder-access = Η Πρόσβαση σε φάκελο φτάνει ήδη στο `{ $host }`.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-folder-access-through = Η Πρόσβαση σε φάκελο φτάνει ήδη στο `{ $host }`, μέσω του `{ $through }`.

# About, and the copied version info: the build of a development build.
settings-m-about-development-build = Έκδοση ανάπτυξης

# About, "Installed" row: the app was built from source, not installed as an AppImage or from Nix.
settings-m-about-install-mac-app = Εφαρμογή Mac
settings-m-about-install-source = Μεταγλωττίστηκε από τον πηγαίο κώδικα

# Copied version info line. { $build } is a commit and date, or the development build text.
settings-m-about-build-line = Έκδοση build: { $build }

# Copied version info line. { $install } is AppImage, Nix or the built-from-source text.
settings-m-about-installed-line = Εγκατάσταση: { $install }

# Copied version info line. { $id } is the app id, such as dev.ensemblr.concierge.
settings-m-about-app-id-line = Αναγνωριστικό εφαρμογής: { $id }

# Copied version info line. { $version } is the daemon's version.
settings-m-about-service-line = Υπηρεσία παρασκηνίου: { $version }

# Row label in the report's App section.
settings-m-about-row-version = Έκδοση

# Row label in the report's App section.
# Same as English.
settings-m-about-row-build = Build

# Row label in the report's App section.
settings-m-about-row-installed = Εγκατάσταση

# Row label in the report's App section.
settings-m-about-row-app-id = Αναγνωριστικό εφαρμογής

# Shortcuts settings, command name: start a new chat.
settings-m-shortcuts-label-new-chat = Νέα συνομιλία

# Shortcuts settings, command name: open Settings.
settings-m-shortcuts-label-open-settings = Άνοιγμα ρυθμίσεων

# Shortcuts settings, command name: search across all Tasks.
settings-m-shortcuts-label-search-tasks = Αναζήτηση σε όλες τις εργασίες

# Shortcuts settings, command name: go to the previous Task in the sidebar.
settings-m-shortcuts-label-previous-task = Προηγούμενη εργασία

# Shortcuts settings, command name: go to the next Task in the sidebar.
settings-m-shortcuts-label-next-task = Επόμενη εργασία

# Shortcuts settings, command name: scroll to the message the user wrote before.
settings-m-shortcuts-label-previous-prompt = Προηγούμενο prompt

# Shortcuts settings, command name: scroll to the message the user wrote after.
settings-m-shortcuts-label-next-prompt = Επόμενο prompt

# Shortcuts settings, command name: toggle the sidebar.
settings-m-shortcuts-label-toggle-sidebar = Εμφάνιση ή απόκρυψη πλαϊνής στήλης

# Shortcuts settings, command name: toggle the Outputs panel.
settings-m-shortcuts-label-toggle-outputs = Εμφάνιση ή απόκρυψη αποτελεσμάτων

# Shortcuts settings, command name on macOS: the app stays in the menu bar, so this closes windows only.
settings-m-shortcuts-label-close-all-windows = Κλείσιμο όλων των παραθύρων

# Shortcuts settings, command name on Linux: quit the app.
settings-m-shortcuts-label-quit = Έξοδος

# Shortcuts settings, line under the search command.
settings-m-shortcuts-description-search-tasks = Τοποθετεί τον δρομέα στο πλαίσιο αναζήτησης της πλαϊνής στήλης.

# Shortcuts settings, line under the previous and next prompt commands.
settings-m-shortcuts-description-prompt-jump = Μετακινεί την ανοιχτή εργασία στο μήνυμα που γράψατε πριν ή μετά.

# Shortcuts settings, line under the close-all-windows command on macOS.
settings-m-shortcuts-description-quit-mac = Το Concierge συνεχίζει να εκτελείται στη γραμμή μενού. Κλείστε το από το εικονίδιο της γραμμής μενού.

# Shortcuts settings, line under the quit command on Linux.
settings-m-shortcuts-description-quit = Λειτουργεί από οποιοδήποτε παράθυρο του Concierge.

# Shortcuts settings, warning under a command whose keystroke another command has. { $command } is that command's name.
settings-m-shortcuts-clash-command = Είναι και η συντόμευση για: { $command }

# Shortcuts settings, warning under a command whose keystroke text fields act on.
settings-m-shortcuts-clash-text-fields = Τα πεδία κειμένου χρησιμοποιούν αυτό το πλήκτρο

# Send key setting, detail under the Enter option on Linux.
settings-m-shortcuts-detail-enter-linux = Το Shift+Enter προσθέτει νέα γραμμή.

# Send key setting, detail under the Enter option on macOS. ⇧ is the Shift key glyph.
settings-m-shortcuts-detail-enter-mac = Το ⇧Enter προσθέτει νέα γραμμή.

# Send key setting, detail under the Ctrl+Enter (⌘Enter on macOS) option.
settings-m-shortcuts-detail-ctrl-enter = Το Enter προσθέτει νέα γραμμή.

# Composer hint. { $keys } is the key that sends, such as Enter or Ctrl+Enter.
settings-m-shortcuts-hint-send = { $keys } για αποστολή

# Quick panel hint under an answer. { $keys } is the key that sends.
settings-m-shortcuts-hint-quick-panel = { $keys } ρωτά · Esc κλείνει

# Skills section, text under the section title. Scratch is a Task's own folder.
settings-m-skills-intro = Οι δεξιότητες είναι οδηγίες που φορτώνει κάθε πράκτορας όταν ταιριάζουν στη δουλειά. Συγχρονίζονται με τα υπόλοιπα μηχανήματά σας. Κάτω από την Πλήρη πρόσβαση, μια εργασία αφήνει τις νέες δεξιότητες στον πρόχειρο χώρο της για να τις προσθέσετε.

# Skills section, line under the Concierge Skills title.
settings-m-skills-concierge-line = Οι νέες εργασίες παίρνουν όσες είναι ενεργές, δίπλα σε αυτές του κάθε πράκτορα.

# Skills section, shown when the list of Concierge Skills is empty.
settings-m-skills-none-yet = Δεν υπάρχουν ακόμα δεξιότητες του Concierge. Προσθέστε μία και κάθε πράκτορας μπορεί να τη χρησιμοποιήσει.

# Skills section, line under the agents' own skills title.
settings-m-skills-harnesses-line = Τις διατηρούν οι ίδιοι οι πράκτορες, οπότε το Concierge απλώς τις εμφανίζει. Προσθέστε ή αφαιρέστε τις στον πράκτορα.

# Skills section, shown when an agent's list holds none.
settings-m-skills-no-own = Δεν έχει ακόμα δικές του δεξιότητες.

# Delete dialog title. { $name } is the Skill's name.
settings-m-skills-delete-title = Διαγραφή του «{ $name }»;

# Delete dialog text under the title.
settings-m-skills-delete-note = Οι νέες εργασίες παύουν να το παίρνουν, σε κάθε μηχάνημα του λογαριασμού σας. Δεν μπορεί να αναιρεθεί.

# Count of an agent's own skills, next to its name.
settings-m-skills-counted = { $count ->
    [0] Καμία δεξιότητα
    [one] { $count } δεξιότητα
   *[other] { $count } δεξιότητες
}

# Where an agent keeps its skills, one folder. { $directory } is a path in backticks, drawn as code.
settings-m-skills-looks-in-one = Αναζητά στο { $directory }.

# Where an agent keeps its skills, several folders. { $first } is a comma-separated list of paths in backticks, { $last } the final one.
settings-m-skills-looks-in-many = Αναζητά στα { $first } και { $last }.

# Skill editor title for a new Skill.
settings-m-skills-new-title = Νέα δεξιότητα

# Skill editor title for an existing Skill. { $name } is the Skill's name.
settings-m-skills-edit-title = Επεξεργασία του { $name }

# Where on macOS the user turns Concierge back on after turning it off. Match the wording of the system's own Settings app.
settings-m-open-at-login-login-items = Ρυθμίσεις συστήματος › Γενικά › Στοιχεία σύνδεσης και επεκτάσεις

# Open at login row where a Nix configuration decides.
settings-m-open-at-login-managed-by-nix = Διαχειρίζεται από τη ρύθμιση Nix σας.

# Open at login row when the user turned the Mac app off in System Settings. { $where } is the System Settings path.
settings-m-open-at-login-system-settings = Το Concierge είναι απενεργοποιημένο στις { $where }. Ενεργοποιήστε το ξανά εκεί.

# Open at login row on Linux where home-manager decides. { $option } is a home-manager option name.
settings-m-open-at-login-nix-linux = Αλλάξτε το με `{ $option }`.

# Open at login row on macOS where a Nix configuration decides.
settings-m-open-at-login-nix-mac = Αλλάξτε το εκεί όπου η ρύθμιση Nix σας ξεκινά το Concierge.

# Open at login row when the AppImage leaves the autostart entry to another installation.
settings-m-open-at-login-other-installation = Το Concierge είναι εγκατεστημένο εδώ και με άλλον τρόπο, όπως με το home-manager, και το AppImage αφήνει αυτήν την εγκατάσταση ανέγγιχτη. Αλλάξτε το εκεί όπου έχει ρυθμιστεί αυτή η εγκατάσταση.

# Open at login row on Linux for a build that is neither the AppImage nor started by Nix.
settings-m-open-at-login-nothing-linux = Μόνο το AppImage ή το Concierge από το Nix ανοίγει κατά τη σύνδεση. Αυτό το build δεν είναι κανένα από τα δύο.

# Open at login row on macOS for a binary run outside its app bundle.
settings-m-open-at-login-nothing-mac = Μόνο το Concierge.app στις Εφαρμογές ανοίγει κατά τη σύνδεση. Αυτό το build εκτελείται εκτός του app bundle.

# Recovery key field, while it is empty. Shows the shape of the key; keep the groups of four.
# Same as English.
settings-m-keys-placeholder = XXXX-XXXX-XXXX-…

# Recovery key row while signing in to an Account that exists already.
settings-m-keys-sign-in-key-line = Όλα στον λογαριασμό είναι κρυπτογραφημένα με αυτό. Χωρίς αυτό, αυτό το μηχάνημα συνδέεται αλλά δεν συγχρονίζει τίποτα.

# Row that unlocks an Account. The key is 32 letters and digits.
settings-m-keys-unlock-line = 32 γράμματα και ψηφία, όπως τα σημειώσατε.

# Fingerprint row in Settings. Collaborators are the people a Task is shared with.
settings-m-keys-fingerprint-line = Ό,τι βλέπουν οι συνεργάτες για εσάς. Αν το δικό τους διαφέρει, μην μοιραστείτε τίποτα μέχρι να ταιριάξει.

# Recovery key row of an Account that can make a new key.
settings-m-keys-recovery-row-line = Ανοίγει αυτόν τον λογαριασμό σε ένα νέο μηχάνημα.

# Dialog title before a new Recovery key replaces the old one.
settings-m-keys-new-key-title = Δημιουργία νέου κλειδιού ανάκτησης;

# Dialog note under the new-key question.
settings-m-keys-new-key-note = Το κλειδί ανάκτησης που έχετε τώρα παύει να λειτουργεί. Ένα νέο μηχάνημα μπορεί τότε να διαβάσει τον λογαριασμό μόνο με το νέο κλειδί. Τα μηχανήματα που έχουν ήδη συνδεθεί συνεχίζουν να συγχρονίζονται.

# Title of the screen that shows a Recovery key made with the Account.
settings-m-keys-save-title = Αποθηκεύστε το κλειδί ανάκτησής σας

# Title of the screen that shows a Recovery key that replaced another.
settings-m-keys-save-new-title = Αποθηκεύστε το νέο κλειδί ανάκτησής σας

# Line on the Recovery key screen saying what the key is for.
settings-m-keys-save-line = Ένα νέο μηχάνημα χρειάζεται αυτό το κλειδί για να διαβάσει οτιδήποτε στον λογαριασμό. Κρατήστε το σε διαχειριστή κωδικών ή γράψτε το. Εμφανίζεται μόνο αυτή τη φορά.

# Line on the Recovery key screen saying the old key no longer works.
settings-m-keys-old-key-gone = Το παλιό κλειδί ανάκτησης δεν λειτουργεί πια.

# Warning on the Recovery key screen about losing the key.
settings-m-keys-loss-warning = Αν χάσετε αυτό το κλειδί και κάθε μηχάνημα που είναι συνδεδεμένο στον λογαριασμό, τα δεδομένα χάνονται οριστικά. Κανείς δεν μπορεί να τα ανακτήσει, ούτε ο διαχειριστής του διακομιστή.

# Checkbox label that has to be ticked before the Recovery key screen closes.
settings-m-keys-kept-label = Το αποθήκευσα σε ασφαλές μέρος

# Line above the fingerprints in a shared Task's Collaborator list.
settings-m-keys-compare-line = Συγκρίνετε κάθε αποτύπωμα με το άτομο αυτό εκτός Concierge. Αν δεν ταιριάζουν, ίσως έχει αντικατασταθεί ένα κλειδί: μην μοιραστείτε τίποτα μέχρι να ταιριάξουν.

# Warning under a Collaborator whose key changed after they were invited.
settings-m-keys-changed-since-invited = Το κλειδί τους άλλαξε από τότε που προσκλήθηκαν. Ελέγξτε αυτό το αποτύπωμα μαζί τους πριν μοιραστείτε περισσότερα.

# Warning under the Task's starter whose key changed after the Collaborator joined.
settings-m-keys-changed-since-joined = Το κλειδί τους άλλαξε από τότε που συμμετείχατε. Ελέγξτε αυτό το αποτύπωμα μαζί τους πριν μοιραστείτε περισσότερα.

# Line under the Recovery key screen's title. { $email } is the Account's email, { $host } the server.
settings-m-keys-for-line = Για το `{ $email }` στο `{ $host }`.

# Defaults for new Tasks, error line when a change failed. { $error } is the daemon's reason.
settings-m-defaults-change-failed = Δεν ήταν δυνατή η αλλαγή των προεπιλογών. Δοκιμάστε ξανά. ({ $error })

# Network settings, error line when a change to the hosts failed. { $error } is the daemon's reason.
settings-m-network-change-failed = Δεν ήταν δυνατή η αλλαγή των hosts. Δοκιμάστε ξανά. ({ $error })

# Skills section, error line when turning a Skill on or off failed. { $error } is the daemon's reason.
settings-m-skills-toggle-failed = Δεν ήταν δυνατή η ενεργοποίηση ή απενεργοποίηση της δεξιότητας. Δοκιμάστε ξανά. ({ $error })

# Skills section, error line when deleting a Skill failed. { $error } is the daemon's reason.
settings-m-skills-delete-failed = Δεν ήταν δυνατή η διαγραφή της δεξιότητας. Δοκιμάστε ξανά. ({ $error })

# Skills section, error line when reading a Skill failed. { $error } is the daemon's reason.
settings-m-skills-read-failed = Δεν ήταν δυνατή η ανάγνωση της δεξιότητας. ({ $error })

# Storage settings, error line when removing a Task from the Sync server failed. { $error } is the reason.
settings-m-storage-remove-failed = Δεν ήταν δυνατή η αφαίρεση από τον διακομιστή. Δοκιμάστε ξανά. ({ $error })

# Storage settings, error line when moving files to the trash failed. { $error } is the reason.
settings-m-storage-trash-failed = Δεν ήταν δυνατή η μεταφορά στον κάδο απορριμμάτων. Δοκιμάστε ξανά. ({ $error })

# Storage settings, error line when moving deleted Tasks' files to the trash failed. { $error } is the reason.
settings-m-storage-bulk-trash-failed = Δεν ήταν δυνατή η μεταφορά των αρχείων τους στον κάδο απορριμμάτων. ({ $error })

# Open at login row, error line when changing the setting failed. { $error } is the reason.
settings-m-open-at-login-change-failed = Δεν ήταν δυνατή η αλλαγή του αν ανοίγει το Concierge κατά τη σύνδεση. Δοκιμάστε ξανά. ({ $error })

# Open at login row, error line when reading what starts at login failed. { $error } is the reason.
settings-m-open-at-login-read-failed = Δεν ήταν δυνατή η ανάγνωση των στοιχείων που ξεκινούν κατά τη σύνδεση. ({ $error })

## Settings panes: General, Hotkeys, Network, Storage, Skills, About, Defaults, Ensemblr Bridge, Connectors, and the parts they share.

# General pane, the Open at login row's description.
settings-general-open-at-login-description = Εκκίνηση του Concierge όταν συνδέεστε.

# General pane, under the Startup heading (macOS).
settings-general-startup-line-macos = Το Concierge ξεκινά στη γραμμή μενού όταν συνδέεστε, χωρίς ανοιχτό παράθυρο. Οι αυτοματισμοί εκτελούνται κατά τη σύνδεση σε κάθε περίπτωση.

# General pane, under the Startup heading (Linux).
settings-general-startup-line-other = Το Concierge ξεκινά στην περιοχή ειδοποιήσεων όταν συνδέεστε, χωρίς ανοιχτό παράθυρο. Οι αυτοματισμοί εκτελούνται κατά τη σύνδεση σε κάθε περίπτωση.

# General pane, shown while the system hasn't answered yet.
settings-general-checking = Έλεγχος των στοιχείων που ξεκινούν κατά τη σύνδεση…

# General pane, the locked value when a Nix configuration turns Open at login on; keep it short.
settings-general-on = Ενεργό

# General pane, the locked value when a Nix configuration turns Open at login off; keep it short.
settings-general-off = Ανενεργό

# General pane, the label of the Open at login row.
settings-general-open-at-login = Άνοιγμα κατά τη σύνδεση

# General pane, button that reads the login list again after a failure.
settings-general-try-again = Επανάληψη

# General pane, the section heading.
settings-general-startup = Εκκίνηση

# Settings panes, button that loads a pane again after a failure.
settings-parts-try-again = Επανάληψη

# About pane, under the name. { $version } is the version number.
settings-about-version = Έκδοση { $version }

# About pane, row label for the build.
# Same as English.
settings-about-build = Build

# About pane, row label for how Concierge was installed.
settings-about-installed = Εγκατάσταση

# About pane, row label for who made Concierge.
settings-about-creator = Δημιουργός

# About pane, row label for the application id.
settings-about-app-id = Αναγνωριστικό εφαρμογής

# About pane, row label for the background service.
settings-about-background-service = Υπηρεσία παρασκηνίου

# About pane, row label for the license.
settings-about-license = Άδεια χρήσης

# About pane, row label for the Rust crates' licenses.
settings-about-rust-crates = Crates Rust

# About pane, heading of the open source software section.
settings-about-open-source = Λογισμικό ανοιχτού κώδικα

# About pane, button that copies the version info; keep it short.
settings-about-copy-version = Αντιγραφή πληροφοριών έκδοσης

# About pane, shown beside the Copy button for a moment after copying.
settings-about-copied = Αντιγράφηκε

# About pane, tooltip of the Quit button. { $keys } is the shortcut.
settings-about-quit-tooltip = Έξοδος από το Concierge ({ $keys })

# About pane, button that quits the app; keep it short.
settings-about-quit = Έξοδος από το Concierge

# Connectors pane, heading of the section with the default for every Task.
settings-connectors-default-title = Προεπιλογή για κάθε εργασία

# Connectors pane, shown when reading the Connectors failed, before the reason.
settings-connectors-waiting-failed = Δεν ήταν δυνατή η ανάγνωση των Connectors

# Connectors pane, shown while the Connectors load.
settings-connectors-waiting-loading = Ανάγνωση των Connectors…

# Connectors pane, button that shows or hides how a Connector starts and its tools' own names.
settings-connectors-technical = Τεχνικές λεπτομέρειες

# Connectors pane, shown under an open Connector that listed no tools.
settings-connectors-no-tools = Δεν πρόσφερε εργαλεία την τελευταία φορά που συνδέθηκε.

# Connectors pane, in an opened Connector that isn't connected and has no known tools.
settings-connectors-tools-once-connected = Τα εργαλεία του εμφανίζονται μόλις συνδεθεί.

# Connectors pane, button that shows or hides a Connector's tools. { $count } is how many.
settings-connectors-tools-count = Εργαλεία · { $count }

# Ensemblr Bridge pane, the line under the default section's heading.
settings-ensemblr-default-line = Ό,τι παίρνει κάθε εργασία, εκτός αν το έργο της ή η ίδια η εργασία το αλλάξει. Μια εργασία χρειάζεται επίσης ένα συνδεδεμένο έργο Ensemblr: συνδέστε ένα στην καρτέλα Ensemblr ενός έργου ή με το κουμπί Bridge στο πεδίο σύνθεσης.

# Ensemblr Bridge pane, the line under the Messages heading.
settings-ensemblr-messages-line = Οι πράκτορες του Ensemblr μπορούν να γράφουν σε μια εργασία εδώ.

# Ensemblr Bridge pane, heading of the section that says how Ensemblr is.
settings-ensemblr-status = Κατάσταση

# Ensemblr Bridge pane, heading of the section with the default for every Task.
settings-ensemblr-default-title = Προεπιλογή για κάθε εργασία

# Ensemblr Bridge pane, heading of the section that picks the Task that takes Ensemblr's agents' messages.
settings-ensemblr-messages = Μηνύματα

# Defaults pane, shown when reading the defaults failed, before the reason.
settings-defaults-waiting-failed = Δεν ήταν δυνατή η ανάγνωση των προεπιλογών

# Defaults pane, shown while the defaults load.
settings-defaults-waiting-loading = Ανάγνωση των προεπιλογών…

# Defaults pane, the Harness row's description.
settings-defaults-harness-line = Ο πράκτορας με τον οποίο ξεκινά μια νέα εργασία. Μια εργασία μπορεί να αλλάξει μέχρι το πρώτο της μήνυμα.

# Defaults pane, under the model section's heading.
settings-defaults-model-line = Σε τι εκτελείται μια νέα εργασία Claude Code και πόσο σκέφτεται πριν απαντήσει. Οι εργασίες άλλων πρακτόρων ξεκινούν με τις δικές τους προεπιλογές. Ένα μοντέλο που δεν προσφέρει το επιλεγμένο επίπεδο σκέψης χρησιμοποιεί το πλησιέστερο.

# Defaults pane, heading of the Access level section.
settings-defaults-access-title = Επίπεδο πρόσβασης

# Defaults pane, under the Access level heading.
settings-defaults-access-line = Πόσο μακριά μπορεί να φτάσει μια νέα εργασία.

# Defaults pane, heading of the Approval mode section.
settings-defaults-approval-title = Λειτουργία έγκρισης

# Defaults pane, under the Approval mode heading. Ask, Auto and Never ask are the mode names.
settings-defaults-approval-line = Αν μια νέα εργασία ρωτά πριν ενεργήσει. Στις λειτουργίες Ερώτηση και Αυτόματα, ό,τι είναι εκτός του επιπέδου πρόσβασης ρωτά· στη λειτουργία Χωρίς ερώτηση απορρίπτεται.

# Defaults pane, heading of the Grants section.
settings-defaults-grants-title = Άδειες

# Defaults pane, under the Grants heading.
settings-defaults-grants-line = Σε τι μπορεί να φτάσει μια νέα εργασία πέρα από το επίπεδο πρόσβασής της.

# Defaults pane, the Model row's description when the chosen model has none.
settings-defaults-model-fallback = Το μοντέλο με το οποίο ξεκινά μια νέα εργασία.

# Defaults pane, label of the Model row.
settings-defaults-model = Μοντέλο

# Defaults pane, title of the section on the Subagents a Task's agent starts.
settings-defaults-agents-title = Υποπράκτορες

# Defaults pane, under that title.
settings-defaults-agents-line = Πράκτορες που ξεκινά ο πράκτορας μιας εργασίας για να μοιραστούν τη δουλειά. Η αλλαγή ισχύει για κάθε εργασία σε αυτόν τον υπολογιστή από τον επόμενο γύρο της.

# Defaults pane, label of the switch that lets a Task's agent start Subagents on other agents than its own, such as Codex from Claude Code.
settings-defaults-cross-harness = Ενορχήστρωση μεταξύ Harness

# Defaults pane, that switch's description.
settings-defaults-cross-harness-line = Ο πράκτορας μιας εργασίας μπορεί να ξεκινά υποπράκτορες σε οποιονδήποτε πράκτορα είναι εγκατεστημένος εδώ. Όταν είναι ανενεργό, τους ξεκινά μόνο στον δικό του.

# Defaults pane, label of the switch for the Subagents an agent has itself. `{ $harness }` is its name, such as Codex.
settings-defaults-native-subagents = Οι υποπράκτορες του { $harness }

# Defaults pane, that switch's description.
settings-defaults-native-subagents-line = Το { $harness } μπορεί να ξεκινά υποπράκτορες και με τα δικά του εργαλεία. Όταν είναι ανενεργό, τους ξεκινά μόνο μέσω του Concierge.

# Defaults pane, label of the row for Muse Code's Contributor mode, a setting of Muse Code's own.
settings-defaults-contributor = Λειτουργία Contributor

# Defaults pane, the Contributor mode row's description.
settings-defaults-contributor-line = Με συνδρομή Muse, η Meta μπορεί να εκπαιδεύει μοντέλα με τα prompt, τον κώδικα και τις απαντήσεις σας. Σε αντάλλαγμα έχετε μεγαλύτερο όριο.

# Defaults pane, Contributor mode: the choice that follows Muse Code's own setting.
settings-defaults-contributor-as-in-muse = Όπως στο Muse Code

# Under that choice in the menu. /settings is a command in Muse Code; keep it.
settings-defaults-contributor-as-in-muse-line = Ακολουθεί τη ρύθμιση στο /settings του ίδιου του Muse.

# Defaults pane, Contributor mode: the choice that turns it off for every Muse Code Task.
settings-defaults-contributor-off = Ανενεργή

# Under that choice in the menu.
settings-defaults-contributor-off-line = Η Meta δεν εκπαιδεύει μοντέλα με όσα στέλνουν οι εργασίες σας. Ισχύει από την επόμενη εκκίνηση μιας εργασίας.

# Defaults pane, heading of the model and thinking level section.
settings-defaults-model-title = Μοντέλο και επίπεδο σκέψης

# Defaults pane, label of the Harness row.
# Same as English.
settings-defaults-harness = Harness

# Defaults pane, label of the Thinking level row.
settings-defaults-thinking = Επίπεδο σκέψης

# Defaults pane, label of the switch that makes a Task's last level or mode the default.
settings-defaults-follow = Ακολούθηση της τελευταίας μου επιλογής

# Hotkeys pane, the recorder's button text while it waits for the new keys; keep it short, it sits in a button.
settings-hotkeys-recording = Πατήστε τη νέα συντόμευση · Esc ακυρώνει

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Linux keyboards.
settings-hotkeys-needs-modifier-linux = Κρατήστε πατημένο το Ctrl, Alt ή Super μαζί με το πλήκτρο, ή χρησιμοποιήστε ένα πλήκτρο F.

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Mac keyboards.
settings-hotkeys-needs-modifier-mac = Κρατήστε πατημένο το Control, Option ή Command μαζί με το πλήκτρο, ή χρησιμοποιήστε ένα πλήκτρο F.

# Hotkeys pane, what an unbound global shortcut shows; keep it short.
settings-hotkeys-not-set = Δεν έχει οριστεί

# Hotkeys pane, under a global shortcut whose keys change only in the desktop's settings.
settings-hotkeys-change-in-desktop = Αλλάξτε το στις ρυθμίσεις πληκτρολογίου της επιφάνειας εργασίας σας.

# Hotkeys pane, macOS: under a global shortcut that couldn't be registered.
settings-hotkeys-keys-taken = Μια άλλη εφαρμογή χρησιμοποιεί ήδη αυτά τα πλήκτρα. Το Γρήγορο πάνελ εξακολουθεί να ανοίγει από το εικονίδιο της γραμμής μενού.

# Hotkeys pane, macOS: under a shortcut other than the Quick panel's that couldn't be registered.
settings-hotkeys-keys-taken-other = Μια άλλη εφαρμογή χρησιμοποιεί ήδη αυτά τα πλήκτρα.

# Hotkeys pane, heading of the global shortcuts section.
settings-hotkeys-global-title = Καθολικές συντομεύσεις

# Hotkeys pane, under the global shortcuts heading.
settings-hotkeys-global-line = Αυτά τα πλήκτρα ανήκουν στην επιφάνεια εργασίας σας. Λειτουργούν από οποιαδήποτε εφαρμογή όσο εκτελείται το Concierge.

# Hotkeys pane, macOS: under the global shortcuts heading.
settings-hotkeys-global-line-mac = Το Concierge ορίζει αυτά τα πλήκτρα. Λειτουργούν από οποιαδήποτε εφαρμογή όσο εκτελείται.

# Hotkeys pane, heading of the section that picks the key that sends a message.
settings-hotkeys-send-title = Αποστολή μηνυμάτων με

# Hotkeys pane, under the Send messages with heading.
settings-hotkeys-send-line = Στο κύριο παράθυρο και στο Γρήγορο πάνελ.

# Hotkeys pane, button that resets every in-app shortcut.
settings-hotkeys-reset-all = Επαναφορά όλων στις προεπιλογές

# Hotkeys pane, heading of the in-app shortcuts section.
settings-hotkeys-in-app-title = Συντομεύσεις εφαρμογής

# Hotkeys pane, under the in-app shortcuts heading.
settings-hotkeys-in-app-line = Κάντε κλικ σε μια συντόμευση ή πατήστε Enter πάνω της και μετά πατήστε τα νέα πλήκτρα.

# Hotkeys pane, tooltip of a shortcut's keys button. { $command } is the command's name.
settings-hotkeys-change-for = Αλλαγή της συντόμευσης για: { $command }

# Hotkeys pane, tooltip of the button that resets one shortcut. { $keys } are its default keys.
settings-hotkeys-back-to = Επιστροφή στο { $keys }

# Hotkeys pane, shown while the global shortcuts are being set up.
settings-hotkeys-setting-up = Ρύθμιση…

# Hotkeys pane, button that opens the desktop's shortcut settings; keep it short.
settings-hotkeys-change = Αλλαγή…

# Hotkeys pane, warning when the desktop's shortcut settings couldn't be opened. { $failure } is the reason.
settings-hotkeys-settings-failed = Δεν ήταν δυνατό το άνοιγμα των ρυθμίσεων συντομεύσεων της επιφάνειας εργασίας σας. ({ $failure })

# Hotkeys pane, the value of a global shortcut that is turned off; keep it short.
settings-hotkeys-off = Ανενεργό

# Hotkeys pane, under a turned-off global shortcut. { $switch } is an environment variable name.
settings-hotkeys-turned-off = Απενεργοποιήθηκε από το { $switch }.

# Hotkeys pane, above the command to bind by hand.
settings-hotkeys-bind-by-hand = Αντιστοιχίστε αυτήν την εντολή σε ένα πλήκτρο στις ρυθμίσεις της επιφάνειας εργασίας σας:

# Network pane, button that adds a refused host to the allowed hosts; keep it short.
settings-network-add = Προσθήκη

# Network pane, button that hides the refused hosts; keep it short.
settings-network-dismiss = Παράβλεψη

# Network pane, heading of the section that lists hosts a Task's proxy refused.
settings-network-refused-title = Απορρίφθηκαν από εργασία

# Network pane, shown in an empty host list the user can add to.
settings-network-none-yet = Κανένα ακόμα.

# Network pane, shown in an empty host list the user can't change.
settings-network-none = Κανένα.

# Network pane, heading of the section with the hosts the user allows.
settings-network-your-hosts-title = Οι hosts σας

# Network pane, heading of the section with the hosts each Connector may reach.
# Same as English.
settings-network-connectors-title = Connectors

# Network pane, row label for the hosts every level may reach.
settings-network-every-level = Κάθε επίπεδο

# Network pane, row label for the hosts Folder access adds.
settings-network-folder-access-adds = Προσθέτει η Πρόσβαση σε φάκελο

# Network pane, heading of the section with the hosts that are always allowed.
settings-network-built-in-title = Ενσωματωμένοι

# Network pane, row label for the path of the settings file.
settings-network-file = Αρχείο

# Network pane, row label for the path a settings file link points to.
settings-network-links-to = Συνδέεται με

# Network pane, button that opens the settings file; keep it short.
settings-network-open-settings-file = Άνοιγμα αρχείου ρυθμίσεων

# Network pane, note under the lists. { $path } is where the list is kept; the backticks show it in the code font.
settings-network-kept-in = Το Concierge κρατά αυτήν τη λίστα στο `{ $path }`.

# Network pane, button that reads the network settings again; keep it short.
settings-network-try-again = Επανάληψη

# Network pane, shown when the settings couldn't be read. { $failure } is the reason.
settings-network-load-failed = Δεν ήταν δυνατή η ανάγνωση των ρυθμίσεων δικτύου. Δοκιμάστε ξανά. ({ $failure })

# Network pane, shown while the network settings load.
settings-network-loading = Ανάγνωση των ρυθμίσεων δικτύου…

# Network pane, tooltip of the button that takes a host out of a list.
settings-network-remove = Αφαίρεση

# Network pane, label before the paths a Connector may read; keep it short, it has a fixed width.
settings-network-reads = Διαβάζει

# Network pane, label before the paths a Connector may write; keep it short, it has a fixed width.
settings-network-writes = Γράφει

# Network pane, Pictures section, the switch row's description.
settings-network-pictures-load-line = Εμφάνιση των εικόνων στις οποίες παραπέμπει μια απάντηση. Το Concierge τις φέρνει μία φορά, μέσω ασφαλούς σύνδεσης και χωρίς cookies, και τις κρατά μαζί με την εργασία τους. Όσο αυτό είναι ανενεργό, κάθε εικόνα περιμένει να επιλέξετε Φόρτωση εικόνας.

# Network pane, Pictures section, under its heading.
settings-network-pictures-line = Οι εικόνες στις απαντήσεις προέρχονται από τους φακέλους σας, τα αρχεία μιας εργασίας και τον ιστό.

# Network pane, Pictures section, label of the switch row.
settings-network-pictures-load = Φόρτωση εικόνων από τον ιστό

# Network pane, heading of the Pictures section.
settings-network-pictures-title = Εικόνες

# Skills pane, shown when listing the Skills failed, before the reason.
settings-skills-waiting-failed = Δεν ήταν δυνατή η εμφάνιση της λίστας δεξιοτήτων

# Skills pane, shown while the Skills load.
settings-skills-waiting-loading = Ανάγνωση των δεξιοτήτων…

# Skills pane, button that starts a new Skill; keep it short.
settings-skills-new = Νέα δεξιότητα

# Skills pane, heading of the section with the Skills every agent gets.
settings-skills-concierge-title = Δεξιότητες του Concierge

# Skills pane, heading of the section with the skills each installed agent keeps itself.
settings-skills-harnesses-title = Οι δικές δεξιότητες κάθε πράκτορα

# Skills pane, button that hides a refusal message; keep it short.
settings-skills-dismiss = Παράβλεψη

# Skills pane, under a Skill's description when the Machine has several Accounts. { $account } is the Account's name.
settings-skills-in-account = Στο { $account }

# Skills pane, tooltip of the button that moves a Skill to another Account.
settings-skills-move = Μετακίνηση σε λογαριασμό…

# Skills pane, tooltip of the button that edits a Skill.
settings-skills-edit = Επεξεργασία

# Skills pane, tooltip of the button that deletes a Skill. The dots mean a question follows.
settings-skills-delete = Διαγραφή…

# Skills pane, the editor's line under its title. name: and description: are the SKILL.md front matter keys, which stay as they are.
settings-skills-editor-line = Ολόκληρο το SKILL.md. Το name: στο front matter ονομάζει τη δεξιότητα και το description: λέει πότε πρέπει να τη χρησιμοποιεί ένας πράκτορας.

# Skills pane, the editor's label before the Account picker.
settings-skills-account = Λογαριασμός

# Skills pane, editor button that saves the Skill; keep it short.
settings-skills-save = Αποθήκευση

# Skills pane, editor button that closes the editor without saving; keep it short.
settings-skills-cancel = Άκυρο

# Skills pane, the confirm button of the dialog that deletes a Skill; keep it short.
settings-skills-delete-confirm = Διαγραφή

# Storage pane, shown when measuring failed, before the reason.
settings-storage-waiting-failed = Δεν ήταν δυνατή η μέτρηση όσων κρατά το Concierge στον δίσκο

# Storage pane, shown while the daemon measures.
settings-storage-waiting-loading = Μέτρηση όσων κρατά το Concierge στον δίσκο…

# Storage pane, label of the measure-again button while it measures; keep it short.
settings-storage-measuring = Μέτρηση…

# Storage pane, label of the button that measures again; keep it short.
settings-storage-refresh = Ανανέωση

# Storage pane, button that hides the notices after a move to the trash; keep it short.
settings-storage-dismiss = Παράβλεψη

# Storage pane, warning heading over the files the daemon kept. { $what } is a count with its noun, such as "2 files".
settings-storage-stayed = Έμειναν στη θέση τους: { $what }

# Storage pane, the cleanup row's description when no deleted Task has files left.
settings-storage-nothing-to-clean = Δεν υπάρχει τίποτα για καθαρισμό.

# Storage pane, button that opens the question about cleaning up deleted Tasks; keep it short.
settings-storage-clean-up = Καθαρισμός…

# Storage pane, label of the cleanup row.
settings-storage-deleted-files = Αρχεία διαγραμμένων εργασιών

# Storage pane, heading of the cleanup section.
settings-storage-cleanup-title = Καθαρισμός διαγραμμένων εργασιών

# Storage pane, button that opens the question about removing every orphan; keep it short.
settings-storage-remove-all = Αφαίρεση όλων…

# Storage pane, title of the question about removing every orphan.
settings-storage-remove-orphans-title = Αφαίρεση όλων των ορφανών;

# Storage pane, heading of the orphans section.
settings-storage-orphans-title = Ορφανά

# Storage pane, heading of the speech model section.
settings-storage-speech-title = Μοντέλα ομιλίας

# Storage pane, title of the question about cleaning up deleted Tasks.
settings-storage-cleanup-question = Καθαρισμός διαγραμμένων εργασιών;

# Storage pane, tooltip of the button that opens a file or folder.
settings-storage-open = Άνοιγμα

# Storage pane, tooltip of the button that shows a file or folder in the file manager.
settings-storage-show = Εμφάνιση στον διαχειριστή αρχείων

# Storage pane, tooltip of the button that moves a file or folder to the trash.
settings-storage-move-to-trash = Μεταφορά στον κάδο απορριμμάτων

# Storage pane, title of the question before moving one file or folder to the trash. { $name } is its name.
settings-storage-move-question = Μεταφορά του «{ $name }» στον κάδο απορριμμάτων;

# Storage pane, button that opens the question about deleting the picked Tasks; keep it short.
settings-storage-delete = Διαγραφή…

# Storage pane, heading of the totals section.
settings-storage-on-disk = Στον δίσκο

# Storage pane, small text after the total size, as in "1.2 GB in total".
settings-storage-in-total = συνολικά

# Storage pane, the confirm button of the question about moving files to the trash; keep it short.
settings-storage-confirm-trash = Μεταφορά στον κάδο

# Storage pane, the confirm button of the question about deleting the picked Tasks; keep it short.
settings-storage-confirm-delete = Διαγραφή

# Storage pane, beside a Task in the delete question when the Task is already deleted.
settings-storage-deleted-already = Έχει ήδη διαγραφεί

# Storage pane, under the list in the trash questions. { $summary } is a count and a size, such as "3 items, 2.1 MB".
settings-storage-total = Σύνολο: { $summary }

# Storage pane, shown in the Tasks list when the filters match no Task.
settings-storage-no-match = Καμία εργασία δεν ταιριάζει.

# Storage pane, shown in the Tasks list when the Tasks that remain keep no files.
settings-storage-no-files = Καμία εργασία δεν κρατά κάτι στον δίσκο.

# Storage pane, shown in the Tasks list when there are no Tasks.
settings-storage-no-tasks = Δεν υπάρχουν ακόμα εργασίες.

# Storage pane, heading of the Tasks section.
settings-storage-tasks-title = Εργασίες

# Storage pane, label before the sort buttons.
settings-storage-sort-by = Ταξινόμηση κατά

# Storage pane, button on a deleted Task that removes it from the Sync server.
settings-storage-remove-from-server = Αφαίρεση από τον διακομιστή

# Storage pane, the confirm button of the question about removing a Task from the Sync server; keep it short.
settings-storage-remove = Αφαίρεση

# Storage pane, small mark beside a deleted Task's title; keep it short.
settings-storage-deleted = Διαγράφηκε

# Storage pane, shown under an open Task that keeps no files.
settings-storage-nothing-on-disk = Τίποτα στον δίσκο.

# Settings, the line under the Ensemblr Bridge page's title.
settings-view-ensemblr-intro = Επιτρέπει στις εργασίες εδώ να ξεκινούν και να καθοδηγούν πράκτορες στο Ensemblr, και σε αυτούς τους πράκτορες να γράφουν πίσω.

# Settings, tooltip of the Back button in the narrow header. (Esc) is the key that does the same.
settings-view-back-tip = Πίσω (Esc)

# Settings, the word before the section's name in the narrow header; keep it short.
settings-view-title = Ρυθμίσεις

# Settings, the Back button at the top of the section list; keep it short.
settings-view-back = Πίσω

## Settings, General pane: the Language section (ADR 0212).

# General pane, heading of the Language section.
settings-language-title = Γλώσσα

# General pane, the label of the row that picks the language.
settings-language-row = Γλώσσα

# General pane, the line under the Language row's label.
settings-language-description = Η γλώσσα στην οποία το Concierge εμφανίζει τα κείμενά του.

# General pane, first choice of the language picker: follow the computer's language. Other choices are language names in their own language and are not translated.
settings-language-system = Ίδια με το σύστημα

# Same as English.
settings-parts-failed-with-reason = { $what }: { $reason }

# General pane, heading of the dictation section.
settings-dictation-title = Υπαγόρευση

# General pane, label of the row that picks the speech model dictation uses.
settings-dictation-model = Μοντέλο ομιλίας
