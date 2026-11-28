## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = Λειτουργία σχεδίου
# The AFK toggle.
# Same as English.
agent-modes-afk = AFK
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = Διαβάζει και σχεδιάζει. Τίποτα δεν γράφεται μέχρι να εγκρίνετε.
# What AFK does.
agent-modes-afk-does = Δουλεύει χωρίς να ρωτά. Ανοίγει pull request, δεν κάνει ποτέ merge.
# The review bar while a plan waits.
agent-modes-plan-ready-titled = Το σχέδιο είναι έτοιμο για αξιολόγηση · { $title }
# Why the draft can't be sent while a plan waits, and what happens to it.
agent-modes-locked = Η αποστολή περιμένει την απόφασή σας. Ό,τι γράφετε στέλνεται με την Έγκριση.
# The review bar while the user refines the plan.
agent-modes-refining = Βελτίωση του σχεδίου· στείλτε τις αλλαγές σας
# Opens the plan.
agent-modes-open-plan = Άνοιγμα σχεδίου
# Open plan's tooltip.
agent-modes-open-plan-does = Εμφάνιση ολόκληρου του σχεδίου
# Approves the plan.
agent-modes-approve = Έγκριση
# Approve's tooltip.
agent-modes-approve-does = Η Λειτουργία σχεδίου απενεργοποιείται και ο πράκτορας υλοποιεί το σχέδιο
# Asks for changes.
agent-modes-refine = Βελτίωση
# Refine's tooltip.
agent-modes-refine-does = Γράψτε τι θα αλλάξει· ο πράκτορας αναθεωρεί ολόκληρο το σχέδιο
# Hands the plan to a new chat.
agent-modes-hand-off = Παράδοση
# Hand off's tooltip.
agent-modes-hand-off-does = Μια νέα συνομιλία σε αυτόν τον χώρο εργασίας υλοποιεί το σχέδιο
# Hand off on this chat's model.
agent-modes-same-model = Ίδιο μοντέλο
# The Plan card's revision.
agent-modes-revision = Αναθεώρηση { $revision }
# Under a cut plan.
agent-modes-show-more = Ανάπτυξη
# Under an opened plan.
agent-modes-show-less = Σύμπτυξη
# The timeline's line for a decision on the plan. Case: approved.
agent-modes-decided-approved = Εγκρίνατε το σχέδιο
# The timeline's line for a decision on the plan. Case: refining.
agent-modes-decided-refining = Ζητήσατε αλλαγές στο σχέδιο
# The timeline's line for a decision on the plan. Case: handed-off.
agent-modes-decided-handed-off = Παραδώσατε το σχέδιο σε νέα συνομιλία
# The timeline's line for a decision on the plan. Case: dismissed.
agent-modes-decided-dismissed = Η Λειτουργία σχεδίου απενεργοποιήθηκε· το σχέδιο τέθηκε στην άκρη
# The compute queue's panel.
agent-modes-queue = Ουρά υπολογισμών
# The panel's count badge, as the screen reader says it.
agent-modes-jobs = { $count ->
        [one] { $count } διεργασία
       *[other] { $count } διεργασίες
    }
# A job that waits for a slot.
agent-modes-queued = Στην ουρά #{ $position }
# Runs a queued job now, past the slots.
agent-modes-start-now = Εκκίνηση τώρα
# Cancels a job.
agent-modes-cancel = Άκυρο
# Opens a job's log.
agent-modes-open-log = Άνοιγμα καταγραφής
# A job's Workspace, `place`, on the Machine `machine` whose queue it is in, while the app has several Environments.
agent-modes-on-machine = { $place } · { $machine }
# Show Compute Queue with nothing in it.
agent-modes-queue-empty = Η ουρά υπολογισμών είναι κενή.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-workspace = Είναι το { $path } στον χώρο εργασίας του.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-place = Είναι το { $path } στο { $place }.

# A mode toggle's tooltip while the mode is on: its name, then what it does.
agent-modes-toggle-tip-on = { $name }: ενεργό. { $does }
# A mode toggle's tooltip while the mode is off: its name, then what it does.
agent-modes-toggle-tip-off = { $name }: ανενεργό. { $does }

# The review bar while a plan waits and has no title.
agent-modes-plan-ready-untitled = Το σχέδιο είναι έτοιμο για αξιολόγηση

# A job that runs, with the time it has run as hours:minutes:seconds or minutes:seconds.
agent-modes-running = Εκτελείται { $time }
