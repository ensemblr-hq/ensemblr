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
cutover-applying = Προσθήκη…

# Headline when the plan is ready.
cutover-ready = Έτοιμο για προσθήκη

# Explains the ready plan.
cutover-ready-detail = Ελέγξτε το σχέδιο πριν το εφαρμόσετε. Αν αλλάξει κάτι, ελέγξτε πρώτα το νέο σχέδιο.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Το Ensemblr 0.2 εκτελείται ακόμα

# Explains the blocked state.
cutover-blocked-detail = Κλείστε το Ensemblr 0.2 και ελέγξτε ξανά.

# Headline when there is nothing to move.
cutover-empty = Δεν υπάρχει κάτι για προσθήκη

# Explains the empty state.
cutover-empty-detail = Μπορείτε να εφαρμόσετε αυτό το σχέδιο για να ολοκληρώσετε τον έλεγχο του φακέλου.

# Headline when the scan failed.
cutover-failed = Το Ensemblr δεν μπόρεσε να ολοκληρώσει τον έλεγχο

# Headline after the plan ran.
cutover-applied = Ο έλεγχος ολοκληρώθηκε

# Headline when everything was already moved.
cutover-repeated = Δεν προστέθηκαν νέα έργα, χώροι εργασίας ή συνεδρίες.

# Button that scans again.
cutover-try-again = Νέος έλεγχος

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Αυτό μπορεί να γίνει μόνο από εγκατεστημένο αντίγραφο του Ensemblr.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Αναμονή για το daemon του Ensemblr.

# Summary row label.
cutover-projects = Έργα

# Summary row label.
cutover-workspaces = Χώροι εργασίας

# Summary row label.
cutover-sessions = Συνεδρίες που μπορούν να συνεχιστούν

# Summary row label: items left behind.
cutover-skipped = Έμειναν στο Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = Δεν συμπεριλαμβάνονται

# A row's verdict before a run: the item will be moved.
cutover-adopt = Θα προστεθεί

# A row's verdict once cutover ran.
cutover-adopted = Προστέθηκε

# A row's verdict: the item is already here.
cutover-already-present = Υπάρχει ήδη

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = Προστέθηκαν { $projects } { $projects ->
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

# Heading for confirming the suggested root folder.
cutover-root-title = Επιβεβαιώστε τον ριζικό φάκελο

# Why the folder needs confirmation.
cutover-root-detail = Επιβεβαιώστε τον φάκελο που χρησιμοποιεί το Ensemblr 0.2. Αν επιλέξετε άλλον, η έκδοση 0.2 θα συνεχίσει να χρησιμοποιεί την παλιά θέση.

# Explains why the folder picker is unavailable.
cutover-environment-root = Ο φάκελος ορίζεται από μια μεταβλητή περιβάλλοντος.

# What Apply changes and what to close before continuing.
cutover-before-apply = Οι αλλαγές αρχίζουν με την επιλογή «Εφαρμογή». Το Ensemblr αφήνει ανέπαφη τη βάση δεδομένων της έκδοσης 0.2 και τα αρχεία των χώρων εργασίας σας. Κλείστε το Ensemblr 0.2 πριν συνεχίσετε.

# Explains which root Ensemblr uses after Apply.
cutover-root-after-apply = Μετά την εφαρμογή, το Ensemblr χρησιμοποιεί αυτόν τον φάκελο ως ριζικό φάκελο, ακόμη κι αν δεν υπάρχει τίποτα προς εισαγωγή.
cutover-fixed-root-recovery = Το Ensemblr δεν μπορεί να χρησιμοποιήσει αυτόν τον ριζικό φάκελο. Αλλάξτε τη μεταβλητή περιβάλλοντος που τον ορίζει και επανεκκινήστε το Ensemblr και την υπηρεσία του.

# Confirms the proposed folder and checks it.
cutover-confirm-root = Επιβεβαίωση φακέλου

# Opens the folder picker.
cutover-change-root = Επιλογή άλλου φακέλου

# Returns to the root selection step.
cutover-review-root = Αλλαγή φακέλου

# The proposed folder does not exist.
cutover-root-missing = Το Ensemblr δεν βρήκε αυτόν τον φάκελο. Επαναφέρετέ τον πριν τον επιβεβαιώσετε.

# The confirmed folder was replaced during Apply.
cutover-root-changed = Ο φάκελος αντικαταστάθηκε κατά την εφαρμογή.

# Some evidence about the old installation could not be read.
cutover-evidence = Το Ensemblr δεν μπόρεσε να ελέγξει μέρος της εγκατάστασης 0.2. Επιβεβαιώστε τον φάκελο για να δείτε τι μπορεί να προστεθεί.

# Recovery when some of the requested changes may already be in place.
cutover-review-again = Ορισμένες αλλαγές ίσως έχουν ήδη γίνει. Μπορείτε με ασφάλεια να ελέγξετε ξανά και να εξετάσετε το νέο σχέδιο.
cutover-root-interrupted = Ορισμένες αλλαγές μπορεί να έχουν ήδη εφαρμοστεί. Επιβεβαιώστε τον φάκελο και ελέγξτε το νέο σχέδιο. Κλείστε το Ensemblr 0.2 πριν συνεχίσετε. Η βάση δεδομένων του και τα αρχεία των χώρων εργασίας σας παραμένουν ανέπαφα.

# Opens the confirmation for turning off future offers.
cutover-decline = Να μην προταθεί ξανά

# Heading of the permanent decline confirmation.
cutover-decline-title = Να σταματήσει να προτείνεται αυτός ο έλεγχος;

# Explains how to open the review manually after declining.
cutover-decline-detail = Μπορείτε ακόμα να τον ανοίξετε από το μενού εφαρμογής ή την παλέτα εντολών με την επιλογή «Μετάβαση από το Ensemblr 0.2…».

# Turns off future offers.
cutover-decline-confirm = Να μην προταθεί ξανά

# Closes the permanent decline confirmation.
cutover-cancel = Ακύρωση

# Heading of the settings section.
cutover-settings = Ρυθμίσεις

# The same settings file is already in use.
cutover-settings-shared = Και οι δύο εκδόσεις χρησιμοποιούν το ίδιο αρχείο ρυθμίσεων. Οι υπάρχουσες ρυθμίσεις σας ισχύουν ήδη.
cutover-settings-source = Αρχείο ρυθμίσεων στο Ensemblr 0.2
cutover-settings-destination = Αρχείο ρυθμίσεων σε αυτήν την έκδοση

# Explains why imported executable settings need review.
cutover-settings-run-later = Τα σενάρια, οι εντολές και οι διαδρομές εκτελέσιμων που εισάγονται μπορούν να χρησιμοποιηθούν για εκτέλεση αργότερα. Ελέγξτε τις τιμές τους πριν από την εφαρμογή.

# Heading for settings that will be imported.
cutover-settings-imported = Ρυθμίσεις προς εισαγωγή

# Heading for settings already set in the destination.
cutover-settings-kept = Ήδη ορισμένες ρυθμίσεις

# Heading for settings the plan will skip.
cutover-settings-skipped = Ρυθμίσεις που παραλείπονται

# A managed setting needs separate setup.
cutover-settings-managed = Διαχειριζόμενη ρύθμιση. Ρυθμίστε την χωριστά σε αυτή την έκδοση.

# This version cannot use the value.
cutover-settings-invalid = Η έκδοση αυτή δεν υποστηρίζει την τιμή.

# An existing setting conflicts with the proposed value.
cutover-settings-conflict = Σε διένεξη με ρύθμιση που χρησιμοποιείται ήδη.

# Counts of Projects, Workspaces and resumable Sessions found.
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

# Counts by outcome before or after Apply.
cutover-outcome-summary = { $adopt } { $tense ->
        [applied] { $adopt ->
            [one] προστέθηκε
           *[other] προστέθηκαν
        }
       *[review] { $adopt ->
            [one] θα προστεθεί
           *[other] θα προστεθούν
        }
    } · { $present } { $present ->
        [one] υπάρχει ήδη
       *[other] υπάρχουν ήδη
    } · { $skipped } { $skipped ->
        [one] έμεινε στο 0.2
       *[other] έμειναν στο 0.2
    } · { $omitted } { $omitted ->
        [one] δεν συμπεριλήφθηκε
       *[other] δεν συμπεριλήφθηκαν
    }{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } ακόμη είδος δεν συμπεριλήφθηκε, ο αριθμός είναι άγνωστος
       *[other] { " · " }{ $unknown } ακόμη είδη δεν συμπεριλήφθηκαν, οι αριθμοί είναι άγνωστοι
    }

# Heading for settings imported by Apply.
cutover-settings-imported-done = Ρυθμίσεις που εισήχθησαν

# Heading for settings skipped by Apply.
cutover-settings-skipped-done = Ρυθμίσεις που παραλείφθηκαν
