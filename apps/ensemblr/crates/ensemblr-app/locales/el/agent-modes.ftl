## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = Λειτουργία σχεδίου
# The AFK toggle.
# Same as English.
agent-modes-afk = AFK
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = Διαβάζει και σχεδιάζει. Τίποτα δεν γράφεται μέχρι να εγκρίνετε.
# What AFK does.
agent-modes-afk-does = Δουλεύει χωρίς να ρωτά. Ανοίγει pull request ή αίτημα συγχώνευσης, δεν κάνει ποτέ merge.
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

# The job card the compute queue's rows open on hover.
# The job card's label for who queued the job.
agent-modes-card-queued-by = Προστέθηκε από
# Who queued a job the user put in the queue themselves.
agent-modes-card-you = Εσείς
# The job card's label for when the job was queued.
agent-modes-card-queued = Προστέθηκε
# The job card's label for the job's Workspace.
agent-modes-card-workspace = Χώρος εργασίας
# Who queued a job an automation started, in the job card's Queued by row.
agent-modes-card-automation = Αυτοματισμός
# The job card's label for what an automation's job belongs to, which is no Workspace.
agent-modes-card-belongs-to = Ανήκει σε
# The job card's label for where the job runs: a Child worktree and a folder in it.
agent-modes-card-runs-in = Εκτελείται σε
# The job card's label for the job's log file.
agent-modes-card-log = Καταγραφή
# The job card's label for the latest earlier run of the command.
agent-modes-card-last-run = Τελευταία εκτέλεση
# The job card's label for what the job's processes use.
agent-modes-card-usage = Χρήση
# When a job that runs was queued, `time`, and how long it waited for a slot, `waited`.
agent-modes-card-queued-waited = { $time } · περίμενε { $waited }
# The folder `folder` a job runs in, inside the Child worktree `worktree`.
agent-modes-card-runs-in-both = { $worktree } › { $folder }
# The latest earlier run exited with 0 after `duration`, `ago` ago.
agent-modes-card-last-passed = Πέτυχε σε { $duration } · { $ago }
# The latest earlier run exited with the code `code` after `duration`, `ago` ago.
agent-modes-card-last-failed = Απέτυχε μετά από { $duration } (κωδικός { $code }) · { $ago }
# The latest earlier run was ended by a signal after `duration`, `ago` ago.
agent-modes-card-last-signal = Τερματίστηκε από σήμα μετά από { $duration } · { $ago }
# The latest earlier run was cancelled after `duration`, `ago` ago.
agent-modes-card-last-cancelled = Ακυρώθηκε μετά από { $duration } · { $ago }
# What a job's processes use: CPU, `cpu`, resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-cpu = { $cpu } CPU · { $memory } · { $processes ->
        [one] 1 διεργασία
       *[other] { $processes } διεργασίες
    }
# What a job's processes use before a CPU reading exists: resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-idle = { $memory } · { $processes ->
        [one] 1 διεργασία
       *[other] { $processes } διεργασίες
    }
# A CPU share in whole percent of one core.
agent-modes-card-percent = { $percent }%
# The job card's status line for a running job: how long it has run, `elapsed`, of the typical duration, `typical`.
agent-modes-card-status-progress = { $elapsed } από { $typical }
# The job card's status line for a running job past the typical duration: how long it has run, `elapsed`, and by how much it is over, `over`.
agent-modes-card-status-over = { $elapsed } από { $typical } · { $over } παραπάνω
# The job card's status line for a queued job: its place in line, `position`, from 1, and how long it has waited, `waited`.
agent-modes-card-status-queued = #{ $position } στη σειρά · αναμονή { $waited }
# The job card's status line for a running job with no earlier run to measure against: how long it has run, `elapsed`.
agent-modes-card-status-running = Εκτελείται εδώ και { $elapsed }
# The job card's status line for a queued job whose command ran before: place in line `position`, wait `waited`, and the typical duration `typical`.
agent-modes-card-status-queued-usually = #{ $position } στη σειρά · αναμονή { $waited } · συνήθως { $typical }
# The job card's history line when the command never ran before.
agent-modes-card-no-history = Καμία προηγούμενη εκτέλεση
