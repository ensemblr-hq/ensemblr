## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Μετάβαση από το Ensemblr 0.2

# Closes the review.
cutover-close = Κλείσιμο

# Copies the review as a text report.
cutover-copy-report = Αντιγραφή αναφοράς

# Button that runs the reviewed plan.
cutover-run = Εκτέλεση μετάβασης

# Leaves a review with nothing left to run.
cutover-done = Τέλος

# Shown while the old installation is scanned.
cutover-scanning = Έλεγχος της υπάρχουσας εγκατάστασης…

# Shown while the plan runs.
cutover-applying = Μεταφορά των στοιχείων που ελέγξατε…

# Headline when the plan is ready.
cutover-ready = Έτοιμο για μεταφορά

# Explains the ready plan.
cutover-ready-detail = Ελέγξτε κάθε στοιχείο παρακάτω. Η εκτέλεση μετάβασης εφαρμόζει ακριβώς αυτό το σχέδιο. Αν αλλάξει η πηγή, το Ensemblr σταματά πριν γράψει.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Κλείστε το Ensemblr 0.2 πριν συνεχίσετε.

# Explains the blocked state.
cutover-blocked-detail = Το Ensemblr θα ελέγξει ξανά αφού σταματήσουν η παλαιότερη εφαρμογή και το daemon της.

# Headline when there is nothing to move.
cutover-empty = Δεν υπάρχει τίποτα για μεταφορά

# Explains the empty state.
cutover-empty-detail = Δεν βρέθηκαν έργα, χώροι εργασίας ή συνεδρίες που μπορούν να συνεχιστούν στους φακέλους του Ensemblr 0.2.

# Headline when the scan failed.
cutover-failed = Το Ensemblr δεν μπόρεσε να ελέγξει την υπάρχουσα εγκατάσταση.

# Headline after the plan ran.
cutover-applied = Η μετάβαση ολοκληρώθηκε

# Headline when everything was already moved.
cutover-repeated = Όλα ήταν ήδη στη θέση τους

# Button that scans again.
cutover-try-again = Νέος έλεγχος

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Μόνο μια έκδοση Release μπορεί να εκτελέσει τη μετάβαση.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Αναμονή για το daemon του Ensemblr.

# How to go back to Ensemblr 0.2 after cutover.
cutover-rollback = Τα αρχεία του Ensemblr 0.2 βρίσκονται ακόμη εκεί που ήταν. Για να γυρίσετε πίσω, κλείστε αυτό το Ensemblr και ανοίξτε ξανά το 0.2.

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

# The summary's labels, read after their number: "3 will move".
cutover-already-present-count = υπάρχουν ήδη

cutover-skipped-count = έμειναν στο 0.2

# The summary's two rows: what the scan found, and what happens to it.
cutover-found = Βρέθηκαν

cutover-outcome = Αποτέλεσμα

cutover-not-migrated-count = δεν μεταφέρθηκαν

# The summary's label for moved items, after a run: "3 moved".
cutover-adopt-count-moved = μεταφέρθηκαν

# The summary's label for items that will move, before a run: "3 will move".
cutover-adopt-count-will = θα μεταφερθούν

# The noun after a number of Projects in the summary; singular.
cutover-project-one = έργο

# The noun after a number of Projects in the summary; plural.
cutover-project-other = έργα

# The noun after a number of Workspaces in the summary; singular.
cutover-workspace-one = χώρος εργασίας

# The noun after a number of Workspaces in the summary; plural.
cutover-workspace-other = χώροι εργασίας

# The noun after a number of resumable Sessions in the summary; singular.
cutover-session-one = συνεδρία που μπορεί να συνεχιστεί

# The noun after a number of resumable Sessions in the summary; plural.
cutover-session-other = συνεδρίες που μπορούν να συνεχιστούν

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

# One kind of data not moved, whose count Ensemblr 0.2 never kept; singular. Shown after a number of kinds.
cutover-not-counted-one = ακόμη είδος δεν μεταφέρθηκε, ο αριθμός είναι άγνωστος

# The same, plural.
cutover-not-counted-other = ακόμη είδη δεν μεταφέρθηκαν, οι αριθμοί είναι άγνωστοι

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
