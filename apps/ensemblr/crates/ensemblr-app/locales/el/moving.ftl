## Words for moving a Workspace to another Environment (phase 19, part C4): the dialog, the progress on a row or card, History's moved-away row, the banner of a Move that waits, and what each refusal says.

# The menu's and palette's label.
moving-move-to = Μετακίνηση σε…
# The dialog's title.
moving-title = Μετακίνηση του { $workspace }
# What a Move does, under the title.
moving-body = Τα αρχεία, τα commit που δεν έχουν γίνει push και οι συνεδρίες πηγαίνουν μαζί του. Αυτό το αντίγραφο αρχειοθετείται εδώ μόλις φτάσουν.
# Above the list of Environments.
moving-move-target = Μετακίνηση σε
# A greyed row's second line.
moving-unreachable = Δεν είναι προσβάσιμο αυτή τη στιγμή
# While the check runs.
moving-checking = Έλεγχος με το { $machine } και αυτόν τον υπολογιστή για το τι μπορεί να μετακινηθεί…
# The check itself failed.
moving-check-failed = Δεν ήταν δυνατός ο έλεγχος αυτού του χώρου εργασίας.
# What stays behind.
moving-stays = Τα ανοιχτά τερματικά κλείνουν. Τα αρχεία που αγνοεί το git δεν μεταφέρονται και διαγράφονται σε αυτόν τον υπολογιστή, εκτός από το .context, που μεταφέρεται, και όσα καλύπτονται από τα «Αρχεία προς αντιγραφή», τα οποία μένουν εδώ στον αρχειοθετημένο χώρο εργασίας.
# The confirm button.
moving-confirm = Μετακίνηση στο { $machine }
# The confirm button before a target is checked.
moving-confirm-plain = Μετακίνηση
# Over a list of what is running.
moving-busy-title = Περιμένετε πρώτα να τελειώσουν αυτά:
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-turn = Μια σειρά εκτελείται στο { $session }.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-queued = { $count ->
        [one] { $count } μήνυμα περιμένει στο { $session }.
       *[other] { $count } μηνύματα περιμένουν στο { $session }.
    }
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-run-script = Το σενάριο { $name } εκτελείται.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it. Case: setup.
moving-busy-setup = Το σενάριο εγκατάστασης εκτελείται.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-job = Το { $label } περιμένει στην ουρά υπολογισμών.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-signed-in = Το { $name } δεν είναι συνδεδεμένο στο { $machine }, οπότε οι συνεδρίες του δεν μπορούν να συνεχίσουν εκεί ακόμη.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-installed = Το { $name } δεν είναι εγκατεστημένο στο { $machine }, οπότε οι συνεδρίες του δεν μπορούν να συνεχίσουν εκεί ακόμη.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-no-models = Το { $name } δεν έχει μοντέλο που μπορείτε να χρησιμοποιήσετε στο { $machine }, οπότε οι συνεδρίες του δεν μπορούν να συνεχίσουν εκεί ακόμη.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-unsupported = Το { $name } δεν εκτελείται στο { $machine }, οπότε οι συνεδρίες του δεν μπορούν να συνεχίσουν εκεί ακόμη.
# How much moves.
moving-size = Θα μετακινηθούν περίπου { $size }.
# The Move is over what one carries, and what is largest.
moving-too-large-part = { $name } ({ $size })
# The Move is over what one carries, and what is largest.
moving-too-large = Αυτός ο χώρος εργασίας είναι { $size }, πάνω από τα { $limit } που μεταφέρει μια μετακίνηση.
# The Move is over what one carries, and what is largest.
moving-too-large-parts = Αυτός ο χώρος εργασίας είναι { $size }, πάνω από τα { $limit } που μεταφέρει μια μετακίνηση. Μεγαλύτερα: { $parts }. Καθαρίστε τα και δοκιμάστε ξανά.
# The Project has no remote.
moving-no-remote = Αυτό το έργο δεν έχει απομακρυσμένο αποθετήριο, οπότε δεν μπορεί να κλωνοποιηθεί στο { $machine }.
# A Move's step, on a row or card, after "Moving to {machine}".
moving-checking-step = Έλεγχος
# Cloning the Project there.
moving-cloning-step = Κλωνοποίηση του έργου
# Writing the package.
moving-packing-step = Πακετάρισμα
# Unpacking on the target.
moving-unpacking-step = Αποπακετάρισμα
# The commit point.
moving-finishing-step = Αρχειοθέτηση εδώ
# The last step.
moving-committing-step = Ενεργοποίηση
# Sending, with a percentage.
moving-sending-step = Αποστολή { $percent }%
# A row's and card's progress line.
moving-moving-to = Μετακίνηση στο { $machine } · { $step }
# A sidebar row's shorter line: the step is in its tooltip.
moving-moving-short = Μετακίνηση στο { $machine }…
# The Cancel icon's tooltip.
moving-cancel-tip = Ακύρωση της μετακίνησης
# History's line on the copy a Move left.
moving-moved-to = Μετακινήθηκε στο { $machine }
# What Restore asks of a moved-away copy.
moving-restore-ask = Ο χώρος εργασίας { $workspace } βρίσκεται πλέον στο { $machine }. Να επαναφερθεί και αυτό το αντίγραφο;
# The question's confirm button.
moving-restore-anyway = Επαναφορά αυτού του αντιγράφου
# A Move that archived here and waits for the target.
moving-waiting = Αναμονή για το { $machine } να ολοκληρώσει τη μετακίνηση
# The banner's button.
moving-retry = Επανάληψη
# History's short line for a Move that waits on its target; the machine is in its tip.
moving-waiting-short = Μετακίνηση σε αναμονή
# A finished arrival's toast.
moving-finished = Η μετακίνηση του { $workspace } στο { $machine } ολοκληρώθηκε
# A Move that came through.
moving-moved = Το { $workspace } μετακινήθηκε στο { $machine }
# A Move the user cancelled.
moving-cancelled = Η μετακίνηση του { $workspace } σταμάτησε. Είναι ακόμη εδώ, όπως ήταν.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-moving = Το { $workspace } μετακινείται ήδη.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-not-live = Το { $workspace } δεν είναι ενεργό, οπότε δεν μπορεί να μετακινηθεί.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-same-environment = Το { $workspace } βρίσκεται ήδη στο { $machine }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-disk-full = Το { $machine } χρειάζεται { $needed } ελεύθερα για αυτή τη μετακίνηση και έχει { $free }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-already-here = Το { $workspace } είναι ήδη ενεργό στο { $machine }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-diverged = Ο { $branch } στο { $machine } έχει commits που δεν έχει αυτός ο χώρος εργασίας. Δεν μετακινήθηκε τίποτα.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-checked-out = Ο { $branch } είναι checked out στο { $display } στο { $machine }. Δεν μετακινήθηκε τίποτα.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-base-missing = Το { $machine } δεν μπόρεσε να λάβει ένα commit στο οποίο βασίζεται αυτός ο χώρος εργασίας. Δεν μετακινήθηκε τίποτα. Ελέγξτε ότι το { $machine } έχει πρόσβαση στο απομακρυσμένο αποθετήριο του έργου και ότι το commit υπάρχει ακόμη εκεί, και δοκιμάστε ξανά.
# What a refusal says, for the dialog's alert and the failure toast. Case: expired.
moving-refused-expired = Η μετακίνηση κράτησε πολύ και εγκαταλείφθηκε. Δεν μετακινήθηκε τίποτα.
# What a refusal says, for the dialog's alert and the failure toast. Case: hash-mismatch.
moving-refused-hash-mismatch = Τα αρχεία άλλαξαν κατά τη μεταφορά. Δεν μετακινήθηκε τίποτα· δοκιμάστε ξανά.
# What a refusal says, for the dialog's alert and the failure toast. Case: out-of-order-unknown-committed.
moving-refused-out-of-order-unknown-committed = Οι δύο υπολογιστές διαφώνησαν για τη μετακίνηση. Δεν μετακινήθηκε τίποτα· δοκιμάστε ξανά.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-names-collide = Το { $machine } δεν μπορεί να ξεχωρίσει τα { $first } και { $second }. Δεν μετακινήθηκε τίποτα. Μετονομάστε το ένα και δοκιμάστε ξανά.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-has-child-worktrees = Το { $workspace } έχει θυγατρικά worktree. Κάντε τους merge ή απορρίψτε τα και μετά μετακινήστε το.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-failed = Η μετακίνηση απέτυχε: { $reason }. Δεν μετακινήθηκε τίποτα.

# What a busy Workspace names when the Session has no name: used in the lines that say where a turn runs or messages wait.
moving-busy-a-session = μια συνεδρία

# What a Move's check says for a destination whose name isn't known yet, inside a sentence.
moving-the-target = μηχάνημα προορισμού
