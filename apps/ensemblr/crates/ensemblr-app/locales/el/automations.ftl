## Every word of a Project's automations (ADR 0250): the section's rows, their refusals and the lines that name an automation elsewhere.

# The Automations section's title.
automations-title = Αυτοματισμοί

# What the section is for, under its title.

# The Project declares no automation.

# The automations are on their way.
automations-loading = Ανάγνωση των αυτοματισμών…

# An automation that has no run to show yet.
automations-never-ran = Δεν έχει τρέξει ακόμη

# An automation's command changed while the section was open. $name is the automation.
automations-notice-changed = Το { $name } άλλαξε ενώ κοιτούσατε. Εμφανίζεται ό,τι εκτελεί τώρα· ελέγξτε το πριν το ενεργοποιήσετε.

# The Project's automation checkout couldn't be updated. $reason is the daemon's reason.
automations-fetch-error = Δεν ήταν δυνατή η λήψη των τελευταίων ρυθμίσεων από το git remote: { $reason }. Μέχρι να πετύχει, δεν ξεκινά τίποτα νέο. Οι γραμμές δείχνουν την τελευταία έκδοση που διαβάστηκε.

# How often an automation fires. $every is a span such as 15m.
automations-every = Κάθε { $every }

# How long a run may take before it is stopped. $timeout is a span such as 1h.
automations-timeout = Σταματά μετά από { $timeout }

# State chip: the automation is off.

# State chip: the automation is on.

# State chip: the declared command is not the one that was turned on.

# State chip: the latest run failed.

# Why a changed automation does not run.

# When the next run is due. $span is the time from now, such as 12m.

# A run's outcome: waiting in the Compute queue.
automations-outcome-queued = Σε αναμονή

# A run's outcome: running now.
automations-outcome-running = Τρέχει

# A run's outcome: it succeeded.
automations-outcome-succeeded = Επιτυχία

# A run's outcome: it failed.
automations-outcome-failed = Αποτυχία

# A run's outcome: it ran out of time.
automations-outcome-timed-out = Έληξε ο χρόνος

# A run's outcome: it was cancelled.
automations-outcome-cancelled = Ακυρώθηκε

# A run's outcome: the checkout couldn't be fetched, so nothing ran.
automations-outcome-fetch-failed = Η λήψη απέτυχε

# The latest run. $outcome is its outcome, $span how long ago, such as 3h.
automations-last-run = { $outcome } πριν από { $span }

# The latest run, with the code its command exited with. $outcome, $span, $code.
automations-last-run-exit = { $outcome } πριν από { $span } · έξοδος { $code }

# The switch's label and tooltip. $name is the automation.
automations-switch = Εκτέλεση του { $name } στο διάστημά του

# Opens the latest run's log.

# Runs an automation now.
automations-run-now = Εκτέλεση τώρα

# Run now's tooltip while it can run.

# Run now's tooltip while the automation is off.

# Run now's tooltip while the command changed.

# Run now's tooltip while a run holds the Project.
automations-run-now-busy = Μια εκτέλεση δεσμεύει αυτό το έργο. Περιμένετε να τελειώσει.

# The log is on its way.
automations-log-loading = Ανάγνωση του αρχείου καταγραφής…

# The run wrote nothing.
automations-log-empty = Η εκτέλεση δεν έγραψε τίποτα.

# Only the end of the log is shown.
automations-log-truncated = Το αρχείο καταγραφής είναι κομμένο: φαίνεται μόνο το τέλος του.

# Closes the log panel.
automations-log-close = Κλείσιμο

# What a Session an automation's run started says of its start. $name is the automation.
automations-started-by = Ξεκίνησε από τον αυτοματισμό { $name }

# What a compute-queue job of an automation is for, in place of a Workspace's name.
automations-job-place = αυτοματισμός { $project }/{ $automation }

# The title of a compute-queue job of an automation, in place of the label a Workspace job carries.
automations-job-title = αυτοματισμός { $automation }

# The daemon refused: no such automation. $name.
automations-failure-unknown = Δεν δηλώνεται αυτοματισμός { $name }.

# The daemon refused: the automation checkout isn't ready. $reason.
automations-failure-no-checkout = Το checkout αυτοματισμών του έργου δεν είναι έτοιμο: { $reason }

# The daemon refused: the command changed since it was shown. $name.
automations-failure-command-changed = Το { $name } άλλαξε από τότε που εμφανίστηκε.
automations-failure-repository-unknown = Το { $name } δεν ενεργοποιήθηκε, επειδή δεν μπορεί να εντοπιστεί το αποθετήριο που θα διάβαζε. { $reason }

# The daemon refused: the automation is off. $name.
automations-failure-off = Ο { $name } είναι ανενεργός. Ενεργοποιήστε τον πρώτα.

# The daemon refused: the command changed since it was turned on. $name.
automations-failure-changed = Αυτό που εκτελεί το { $name } άλλαξε από τότε που το ενεργοποιήσατε. Ενεργοποιήστε το ξανά.

# The daemon refused: a run holds the Project. $running is the automation that runs.
automations-failure-busy = Μια εκτέλεση του { $running } δεσμεύει αυτό το έργο. Περιμένετε να τελειώσει.

# The daemon refused: no such run.
automations-failure-unknown-run = Αυτή η εκτέλεση δεν υπάρχει πια.

# The daemon refused: its store of automations failed.
automations-failure-store-failed = Το Ensemblr δεν μπόρεσε να διαβάσει ή να γράψει την κατάσταση των αυτοματισμών.

# Run now's tooltip and refusal: another Machine runs automations. $machine is it.
automations-held-elsewhere = Εκτελείται μόνο στο { $machine }.
automations-held-repository-unreadable = Το { $machine } δεν μπορεί να διαβάσει το git remote αυτού του αποθετηρίου. Ελέγξτε εκεί τον κλώνο.
automations-held-unknown-work = Στο { $machine } είναι ακόμη ανοιχτός ο χώρος εργασίας { $workspace } μιας ανάληψης και δεν μπορεί να διαβαστεί εκεί ποια ζητήματα κρατά. Αρχειοθετήστε αυτόν τον χώρο ή κλωνοποιήστε ξανά το αποθετήριό του, αν λείπει.

# The same, and a switch's tooltip: no Machine is chosen.
automations-held-none = Επιλέξτε πρώτα ποιο μηχάνημα εκτελεί τους αυτοματισμούς.

# Run now's tooltip and refusal: the selected Machine waits. $stopping are the names.
automations-held-waiting = Περιμένει να σταματήσει το { $stopping }.

# Run now's tooltip and refusal: the Machine hasn't asked its Fleet yet.
automations-held-asking = Πρώτα ρωτά το Fleet. Δοκιμάστε ξανά σε λίγο.

# Run now's tooltip and refusal: the Machine is leaving its Fleet.
automations-held-leaving = Αυτό το μηχάνημα αποχωρεί από το Fleet του.

# Run now's tooltip and refusal, the selected Machine's row and the Fleet's card: members don't admit it. $machine is the selected one, $machines the members.
automations-held-turned-away = Το { $machine } δεν γίνεται δεκτό από { $machines }, γι' αυτό δεν ξεκινά κανέναν αυτοματισμό. Ελέγξτε στο { $machines } αν το { $machine } αφαιρέθηκε από το Fleet. Ένα μηχάνημα που δεν πρόκειται να επιστρέψει μπορεί να αφαιρεθεί από το Fleet.

# The daemon refused: the selection changed while the question was open.
automations-failure-selection-changed = Η επιλογή άλλαξε στο μεταξύ, οπότε δεν έγινε τίποτα.

# The daemon refused: the key names no member.
automations-failure-not-a-member = Αυτό το μηχάνημα δεν είναι πια στο Fleet σας.

# Why nothing starts: $repository, on $machine, takes the same issues. $source is the kind of what they share and $name its name.
automations-held-shared = { $source ->
        [linear-team] Το { $repository } στο { $machine } παίρνει ζητήματα από την ίδια ομάδα Linear, { $name }. Και τα δύο πρέπει να εκτελούνται σε ένα μηχάνημα.
        [linear-project] Το { $repository } στο { $machine } παίρνει ζητήματα από το ίδιο έργο Linear, { $name }. Και τα δύο πρέπει να εκτελούνται σε ένα μηχάνημα.
        [kaneo] Το { $repository } στο { $machine } παίρνει ζητήματα από το ίδιο έργο Kaneo, { $name }. Και τα δύο πρέπει να εκτελούνται σε ένα μηχάνημα.
       *[forge] Το { $repository } στο { $machine } παίρνει επίσης ζητήματα από το { $name }. Και τα δύο πρέπει να εκτελούνται σε ένα μηχάνημα.
    }
