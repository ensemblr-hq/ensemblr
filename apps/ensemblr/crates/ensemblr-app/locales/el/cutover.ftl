## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Μετάβαση από το Ensemblr 0.2

# Closes the review.
cutover-close = Όχι τώρα

# Copies the review as a text report.
cutover-copy-report = Αντιγραφή αναφοράς

# Button that runs the reviewed plan.
cutover-run = Εφαρμογή

# Leaves a review with nothing left to run.
cutover-done = Τέλος

# Shown while the old installation is scanned.
cutover-scanning = Έλεγχος της υπάρχουσας εγκατάστασης…

# Shown while the plan runs.
cutover-applying = Μεταφορά των στοιχείων που ελέγξατε…

# Headline when the plan is ready.
cutover-ready = Έτοιμο για μεταφορά

# Explains the ready plan.
cutover-ready-detail = Ελέγξτε το σχέδιο πριν το εφαρμόσετε. Αν αλλάξει κάτι, ελέγξτε πρώτα το νέο σχέδιο.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Το Ensemblr 0.2 εκτελείται ακόμα

# Explains the blocked state.
cutover-blocked-detail = Κλείστε το Ensemblr 0.2 και διακόψτε τον δαίμονά του. Έπειτα ελέγξτε ξανά.

# Headline when there is nothing to move.
cutover-empty = Δεν υπάρχει τίποτα για μεταφορά

# Explains the empty state.
cutover-empty-detail = Μπορείτε να εφαρμόσετε αυτό το σχέδιο για να ολοκληρώσετε τον έλεγχο του φακέλου.

# Headline when the scan failed.
cutover-failed = Το Ensemblr δεν μπόρεσε να ολοκληρώσει τον έλεγχο

# Headline after the plan ran.
cutover-applied = Η μετάβαση ολοκληρώθηκε

# Headline when everything was already moved.
cutover-repeated = Δεν προστέθηκαν νέα έργα, χώροι εργασίας ή συνεδρίες.

# Button that scans again.
cutover-try-again = Νέος έλεγχος

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Μόνο μια έκδοση Release μπορεί να εκτελέσει τη μετάβαση.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Αναμονή για το daemon του Ensemblr.

# The place items move from; a product name.
# Same as English.
cutover-source = Ensemblr 0.2

# The place items move to: this Release build; a channel name.
# Same as English.
cutover-destination = Release

# Summary row label.
cutover-projects = Έργα

# Summary row label.
cutover-workspaces = Χώροι εργασίας

# Summary row label.
cutover-sessions = Συνεδρίες που μπορούν να συνεχιστούν

# Summary row label: items left behind.
cutover-skipped = Έμειναν στο Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = Δεν μεταφέρθηκαν

# A row's verdict before a run: the item will be moved.
cutover-adopt = Θα μεταφερθεί

# A row's verdict once cutover ran.
cutover-adopted = Μεταφέρθηκε

# A row's verdict: the item is already here.
cutover-already-present = Υπάρχει ήδη

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = Μεταφέρθηκαν { $projects } { $projects ->
        [one] έργο
       *[other] έργα
    }, { $workspaces } { $workspaces ->
        [one] χώρος εργασίας
       *[other] χώροι εργασίας
    } και { $sessions } { $sessions ->
        [one] συνεδρία που μπορεί να συνεχιστεί
       *[other] συνεδρίες που μπορούν να συνεχιστούν
    }.

# A kind of data cutover doesn't move.
cutover-not-migrated-board = Στήλες και σειρά του πίνακα εργασιών
cutover-not-migrated-pins = Καρφιτσωμένοι χώροι εργασίας
cutover-not-migrated-chat-tabs = Ανοιχτές καρτέλες συνομιλίας και η σειρά τους
cutover-not-migrated-ui-preferences = Προτιμήσεις παραθύρου και διεπαφής

# A row's count when Ensemblr 0.2 kept none.
cutover-observed-unknown = Δεν καταμετρήθηκε στο Ensemblr 0.2

# A row's count in Ensemblr 0.2. { $count } is a number.
cutover-observed-count = { $count } βρέθηκαν στο Ensemblr 0.2

# Why an item is left in Ensemblr 0.2.
cutover-skip-unsafe-path = Μη ασφαλής διαδρομή
cutover-skip-missing = Η διαδρομή δεν υπάρχει πια
cutover-skip-not-directory = Αναμενόταν φάκελος
cutover-skip-not-repository = Δεν υπάρχει υποστηριζόμενο αποθετήριο Git
cutover-skip-broken-worktree = Κατεστραμμένο worktree του Git
cutover-skip-branch-collision = Ο κλάδος χρησιμοποιείται ήδη από άλλον χώρο εργασίας
cutover-skip-session-collision = Η συνεδρία ανήκει ήδη σε άλλον χώρο εργασίας
cutover-skip-malformed-config = Δεν ήταν δυνατή η ασφαλής ανάγνωση της διαμόρφωσης

# A Harness's name; product names, keep as is.
# Same as English.
cutover-harness-claude-code = Claude Code
# Same as English.
cutover-harness-codex = Codex
# Same as English.
cutover-harness-pi = Pi
cutover-harness-fake = Δοκιμαστικός πράκτορας

# A skipped item 0.2's files don't name.
cutover-unreadable-item = Μη αναγνώσιμο στοιχείο

cutover-root-title = Επιβεβαιώστε τον φάκελο χώρων εργασίας

cutover-root-detail = Επιβεβαιώστε τον φάκελο που χρησιμοποιεί το Ensemblr 0.2. Αν επιλέξετε άλλον, η έκδοση 0.2 θα συνεχίσει να χρησιμοποιεί την παλιά θέση.

cutover-environment-root = Ο φάκελος ορίζεται από μια μεταβλητή περιβάλλοντος.

cutover-before-apply = Οι αλλαγές αρχίζουν με την επιλογή «Εφαρμογή». Το Ensemblr αφήνει ανέπαφη τη βάση δεδομένων της έκδοσης 0.2 και τα αρχεία των χώρων εργασίας σας. Κλείστε την έκδοση 0.2 και διακόψτε τον δαίμονά της πριν συνεχίσετε.

cutover-linux-settings = Στο Linux και οι δύο εκδόσεις του Ensemblr χρησιμοποιούν το ίδιο αρχείο ρυθμίσεων.

cutover-confirm-root = Επιβεβαίωση φακέλου

cutover-change-root = Επιλογή άλλου φακέλου

cutover-review-root = Αλλαγή φακέλου

cutover-root-missing = Το Ensemblr δεν βρήκε αυτόν τον φάκελο. Επαναφέρετέ τον πριν τον επιβεβαιώσετε.

cutover-root-changed = Ο φάκελος αντικαταστάθηκε κατά την εφαρμογή. Επιβεβαιώστε τον ξανά και ελέγξτε το νέο σχέδιο.

cutover-evidence = Το Ensemblr δεν μπόρεσε να ελέγξει μέρος της εγκατάστασης 0.2. Επιβεβαιώστε τον φάκελο για να δείτε τι μπορεί να μεταφερθεί.

cutover-review-again = Ορισμένες αλλαγές ίσως έχουν ήδη γίνει. Μπορείτε με ασφάλεια να ελέγξετε ξανά και να εξετάσετε το νέο σχέδιο.

cutover-decline = Να μην προταθεί ξανά

cutover-decline-title = Να σταματήσει να προτείνεται αυτός ο έλεγχος;

cutover-decline-detail = Μπορείτε ακόμα να τον ανοίξετε από το μενού εφαρμογής ή την παλέτα εντολών με την επιλογή «Μετάβαση από το Ensemblr 0.2…».

cutover-decline-confirm = Να μην προταθεί ξανά

cutover-cancel = Ακύρωση

cutover-settings = Ρυθμίσεις

cutover-settings-shared = Οι υπάρχουσες ρυθμίσεις σας ισχύουν ήδη.

cutover-settings-run-later = Τα σενάρια, οι εντολές και οι διαδρομές εκτελέσιμων που εισάγονται μπορούν να χρησιμοποιηθούν για εκτέλεση αργότερα. Ελέγξτε τις τιμές τους πριν από την εφαρμογή.

cutover-settings-imported = Ρυθμίσεις προς εισαγωγή

cutover-settings-kept = Ήδη ορισμένες ρυθμίσεις

cutover-settings-skipped = Ρυθμίσεις που παραλείπονται

cutover-settings-managed = Διαχειριζόμενη ρύθμιση. Ρυθμίστε την χωριστά σε αυτή την έκδοση.

cutover-settings-invalid = Η έκδοση αυτή δεν υποστηρίζει την τιμή.

cutover-settings-conflict = Σε διένεξη με ρύθμιση που χρησιμοποιείται ήδη.

cutover-found-summary = { $projects } { $projects ->
        [one] έργο
       *[other] έργα
    } · { $workspaces } { $workspaces ->
        [one] χώρος εργασίας
       *[other] χώροι εργασίας
    } · { $sessions } { $sessions ->
        [one] συνεδρία που μπορεί να συνεχιστεί
       *[other] συνεδρίες που μπορούν να συνεχιστούν
    }

cutover-outcome-summary = { $adopt } { $tense ->
        [applied] { $adopt ->
            [one] μεταφέρθηκε
           *[other] μεταφέρθηκαν
        }
       *[review] { $adopt ->
            [one] θα μεταφερθεί
           *[other] θα μεταφερθούν
        }
    } · { $present } { $present ->
        [one] υπάρχει ήδη
       *[other] υπάρχουν ήδη
    } · { $skipped } { $skipped ->
        [one] έμεινε στο 0.2
       *[other] έμειναν στο 0.2
    } · { $omitted } { $omitted ->
        [one] δεν μεταφέρθηκε
       *[other] δεν μεταφέρθηκαν
    }{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } ακόμη είδος δεν μεταφέρθηκε, ο αριθμός είναι άγνωστος
       *[other] { " · " }{ $unknown } ακόμη είδη δεν μεταφέρθηκαν, οι αριθμοί είναι άγνωστοι
    }

cutover-settings-imported-done = Ρυθμίσεις που εισήχθησαν

cutover-settings-skipped-done = Ρυθμίσεις που παραλείφθηκαν
