## A Task's timeline: its status words, tool lines, Subagents, outputs and the Task view's header and controls.

# What a Subagent's card says when Claude gave it no description.
timeline-subagent-undescribed = Υποπράκτορας
# How many Subagents are running, in words.
timeline-subagents-running = { $count ->
    [one] { $count } υποπράκτορας σε εκτέλεση
   *[other] { $count } υποπράκτορες σε εκτέλεση
}

# The line under a file's name: what the Task did to it.
timeline-file-created = Δημιουργήθηκε
# The line under a file's name: what the Task did to it.
timeline-file-changed = Άλλαξε
# The line under a file's name when the file isn't there any more.
timeline-file-missing = Λείπει

# The heading of the Work files section. $count is how many files there are.
timeline-work-files-heading = Αρχεία εργασίας ({ $count })

## The screen of a deleted Task.

# What the screen of a deleted Task says.
timeline-task-deleted = Αυτή η εργασία διαγράφηκε
# The button on that screen, which closes the Task; keep it short.
timeline-deleted-back = Πίσω

## The Outputs panel and its toggle.

# The tooltip of the header icon that shows the Outputs panel.
timeline-outputs-show = Εμφάνιση αποτελεσμάτων
# The tooltip of the header icon that hides the Outputs panel.
timeline-outputs-hide = Απόκρυψη αποτελεσμάτων
# The header icon's label while the panel is hidden. $count is how many Outputs there are.
timeline-outputs-toggle-count = Αποτελέσματα { $count }
# The tooltip of an Output that lives on another Machine. $machine is its name, $path the file's path there.
timeline-output-on-machine-path = Στο { $machine }: { $path }
# The line under the name of an Output that lives on another Machine. $machine is its name.
timeline-output-on-machine = Στο { $machine }

## The Task view's timeline lines.

# The label of a printed command's output when the command has no name.
timeline-command-output = Έξοδος εντολής
# A notice's link; keep it short.
timeline-open-network-settings = Άνοιγμα ρυθμίσεων δικτύου
# A notice's link; keep it short.
timeline-open-connectors = Άνοιγμα Connectors
# A notice's link that picks a stopped turn up again; keep it short.
timeline-continue = Συνέχεια
# The heading when the user declined to answer questions. $agent is the agent's name, $count how many questions it asked.
timeline-declined-questions = { $count ->
    [one] Αρνηθήκατε να απαντήσετε στην ερώτηση του { $agent }
   *[other] Αρνηθήκατε να απαντήσετε στις ερωτήσεις του { $agent }
}
# The word on an approval line the user allowed.
timeline-approval-allowed = Επιτράπηκε
# The word on an approval line the user denied.
timeline-approval-denied = Απορρίφθηκε
# The word on an approval line that was withdrawn before the user answered.
timeline-approval-withdrawn = Αποσύρθηκε

## A Subagent's card, and a message that waits or was refused.

# What a Subagent's card says when it was stopped before it reported.
timeline-subagent-stopped = Διακόπηκε πριν αναφέρει οτιδήποτε.
# What a Subagent's card says while it has no result.
timeline-subagent-no-result = Δεν υπάρχει ακόμα αποτέλεσμα.
# What the card of a Subagent that Concierge started says until it writes or does anything.
timeline-subagent-starting = Ξεκινά…
# What a held message says it waits for. $machine is the Machine's name.
timeline-held-for-machine = Περιμένει το { $machine } να τελειώσει
# What a held message says when it waits for a Machine the Task didn't name.
timeline-held-other-machine = Περιμένει το άλλο μηχάνημα να τελειώσει
# What a message held for this Task's own turn says.
timeline-held-here = Περιμένει μέχρι να ελευθερωθεί αυτή η εργασία
# What a refused message says. $reason is why the daemon refused it.
timeline-not-sent = Δεν στάλθηκε: { $reason }
# A refused message's button; keep it short.
timeline-retry = Επανάληψη
# A refused message's button that sends it without the Folders this Machine hasn't mapped; keep it short.
timeline-send-without-it = Αποστολή χωρίς αυτό
# A refused message's button that puts it back in the message box; keep it short.
timeline-edit = Επεξεργασία
# The tooltip of that button.
timeline-edit-tip = Επιστροφή στο πλαίσιο μηνύματος

## A failed turn.

# Under a failed turn: what to do next. Case: signing in helps.
timeline-failure-next-sign-in = Συνδεθείτε και στείλτε ξανά το μήνυμά σας.
# Case: Pi, which is signed in from its own program. Keep pi and /login as they are.
timeline-failure-next-pi = Εκτελέστε το pi σε τερματικό, πληκτρολογήστε /login και στείλτε ξανά το μήνυμά σας.
# Case: it failed on another Machine, where signing in has to happen. $agent is the agent's name.
timeline-failure-next-elsewhere = Συνδεθείτε στο { $agent } στο μηχάνημα όπου εκτελέστηκε.
# Case: a rate limit or billing.
timeline-failure-next-plan = Ελέγξτε τη συνδρομή και τη χρέωση και μετά συνεχίστε.
# Case: the message itself was declined.
timeline-failure-next-change = Αλλάξτε το μήνυμά σας και στείλτε το ξανά.
# Case: sending the message again may work.
timeline-failure-next-again = Στείλτε ξανά το μήνυμά σας.
# Case: the provider blocked the account. Details is the toggle under this line.
timeline-failure-next-blocked = Ο πάροχος εξηγεί γιατί στις Λεπτομέρειες. Στείλτε ξανά το μήνυμά σας όταν λυθεί.
# Case: the provider is down.
timeline-failure-next-wait = Στείλτε ξανά το μήνυμά σας σε λίγο.
# Case: the account may not use the model.
timeline-failure-next-model = Επιλέξτε άλλο μοντέλο και στείλτε ξανά το μήνυμά σας.
# Case: the conversation is too long.
timeline-failure-next-context = Συντομεύστε το μήνυμά σας ή ξεκινήστε νέα συνομιλία.
# Case: a limit, or the agent cancelled. Continue is the button under this line.
timeline-failure-next-continue = Η Συνέχεια ξαναρχίζει από εκεί που σταμάτησε.

## The permission card's buttons.

# The permission card's note while the Task is held back. $held is the reason without its final full stop.
timeline-permission-held = { $held }. Απαντήστε όταν τελειώσει η συνεδρία.
# The permission card's button that denies the call; keep it short.
timeline-permission-deny = Άρνηση
# The permission card's button that allows this one call, beside a lasting allow; keep it short.
timeline-permission-allow-once = Μία φορά
# The permission card's button that allows the call; keep it short.
timeline-permission-allow = Έγκριση

## The Task view's menus, header and footer.

# A right-click menu's item that copies the selected text; keep it short.
timeline-menu-copy = Αντιγραφή
# A right-click menu's item that selects all the text; keep it short.
timeline-menu-select-all = Επιλογή όλων
# The tooltip of the button in the Task header that opens its Access level, Approval mode and Grants.
timeline-reach-tip = Επίπεδο πρόσβασης, λειτουργία έγκρισης και άδειες
# When an Approval mode stops to ask, in a few words; starts lowercase and follows the Access level's name.
timeline-approval-ask = ρωτά πριν ενεργήσει
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-auto = ρωτά πριν διαγράψει οριστικά
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-never-ask = ρωτά μόνο για Connectors
# The error above the composer when the agent stopped. $agent is its name, $reason says why without a final full stop.
timeline-agent-stopped = Ο { $agent } σταμάτησε: { $reason }. Το επόμενο μήνυμά σας τον ξεκινά ξανά.
# Who a Task was shared by when the name isn't known.
timeline-the-owner = Ο ιδιοκτήτης
# The empty Task's invitation. $agent is the agent's name.
timeline-say-what-you-need = Πείτε τι χρειάζεστε. Ο { $agent } ξεκινά με το πρώτο σας μήνυμα.

timeline-approval-ask-line = Ζητά έγκριση πριν ενεργήσει
timeline-approval-auto-line = Ζητά έγκριση πριν από οριστική διαγραφή
timeline-approval-never-ask-line = Ζητά έγκριση μόνο για Connectors
# The history's line when the Task's Approval mode changed. $mode is its name.
timeline-notice-approval-mode = Η λειτουργία έγκρισης άλλαξε σε { $mode }.
# The history's line when the Task's model changed. $model is its name.
timeline-notice-model = Το μοντέλο άλλαξε σε { $model }.
# The history's line when the Task's thinking level changed. $level is its name.
timeline-notice-thinking-level = Το επίπεδο σκέψης άλλαξε σε { $level }.
# The history's line when the Task's Access level changed. $access is its name.
timeline-notice-access-level = Το επίπεδο πρόσβασης άλλαξε σε { $access }.
# The history's line when a Folder was attached read and write. $path is the Folder's path.
timeline-notice-folder-attached = Προσαρτήθηκε ο φάκελος { $path }.
# The history's line when a Folder was attached read only. $path is the Folder's path.
timeline-notice-folder-attached-read-only = Προσαρτήθηκε ο φάκελος { $path }, μόνο ανάγνωση.
# The history's line when a Folder was made read only. $path is the Folder's path.
timeline-notice-folder-made-read-only = Ο φάκελος { $path } έγινε μόνο για ανάγνωση.
# The history's line when a Folder was made read and write. $path is the Folder's path.
timeline-notice-folder-made-read-write = Ο φάκελος { $path } έγινε για ανάγνωση και εγγραφή.
# The history's line when a Folder was detached. $path is the Folder's path.
timeline-notice-folder-detached = Αποσυνδέθηκε ο φάκελος { $path }.
# The history's line when the Task was archived.
timeline-notice-archived = Αρχειοθετήθηκε.
# The history's line when the Task came back from the archive.
timeline-notice-unarchived = Επαναφέρθηκε από το αρχείο.
# The history's line when the user stopped a turn.
timeline-notice-stopped = Διακόπηκε.
