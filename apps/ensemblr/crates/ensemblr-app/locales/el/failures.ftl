## What each daemon failure code says to the user, in a toast or beside the
## control that failed. One message per code.

# What a code a group doesn't expect says; it never shows while the codes are sorted right.
failures-any = Το daemon του Ensemblr το απέρριψε.

# Toast: the connection to Ensemblr's own daemon dropped.
failures-lost-daemon = Το Ensemblr έχασε το daemon του. Επανασυνδέεται· δοκιμάστε ξανά σε λίγο.
# Toast: a request to another computer could not be routed. "Its entry in the sidebar" is that computer's row.
failures-unroutable = Το Ensemblr δεν μπόρεσε να φτάσει αυτόν τον υπολογιστή. Η καταχώρισή του στην πλαϊνή στήλη εξηγεί γιατί.
# Toast: the running daemon's version differs from the app's.
failures-incompatible = Το daemon που εκτελείται είναι άλλης έκδοσης. Κλείστε το Ensemblr και σταματήστε το daemon ώστε να ξεκινήσει το σωστό.
# Toast: an agent's process started Ensemblr, which turns it away from the daemon's socket.
failures-agent-process = Ένας πράκτορας εκκίνησε το Ensemblr. Οι πράκτορες επικοινωνούν με το Ensemblr μέσω των εργαλείων ελέγχου του, όχι μέσω του socket του.
# Toast: the daemon could not be started.
failures-daemon-start = Το Ensemblr δεν μπόρεσε να ξεκινήσει το daemon του. Η καταγραφή του εξηγεί γιατί.

# Toast: the Harness refused a request.
failures-refused = Το Harness απέρριψε το αίτημα.
failures-command-unavailable = Το Harness δεν φόρτωσε το { $command } του Ensemblr σε αυτήν τη συνεδρία, οπότε το μήνυμα δεν στάλθηκε.
# Toast: a background run's output was cleaned up.
failures-background-run-gone = Η έξοδος αυτής της εκτέλεσης δεν είναι πια διαθέσιμη.
# Toast: clearing a Goal needs the turn to stop first, and it did not in time.
failures-goal-clear-timed-out = Ο γύρος που διακόπηκε δεν τελείωσε εγκαίρως ώστε να διαγραφεί ο στόχος.

# Toast: why a read of a file on another computer was refused.
failures-blob-not-found = Αυτό το αρχείο δεν υπάρχει πια.
failures-blob-outside-reach = Το Ensemblr δεν μπορεί να ανοίξει αυτό το αρχείο.
failures-blob-changed = Το αρχείο άλλαξε ενώ διαβαζόταν. Δοκιμάστε ξανά.
failures-blob-too-large = Το αρχείο είναι πολύ μεγάλο για να ανοίξει εδώ.

# Toast: why an upload to another computer was refused. $max is the limit in megabytes.
failures-upload-too-large = Το αρχείο υπερβαίνει το όριο των { $max } MB ανά συνημμένο.
failures-upload-unknown = Αυτή η μεταφόρτωση δεν υπάρχει πια. Επισυνάψτε ξανά το αρχείο.
failures-upload-garbled = Το αρχείο δεν έφτασε ακέραιο. Δοκιμάστε να το επισυνάψετε ξανά.
failures-upload-disk = Ο άλλος υπολογιστής δεν μπόρεσε να αποθηκεύσει το αρχείο.

# Toast: why a folder on another computer couldn't be listed.
failures-folder-not-found = Ο φάκελος δεν υπάρχει.
failures-folder-not-a-folder = Η διαδρομή δεν αντιστοιχεί σε φάκελο.
failures-folder-denied = Το Ensemblr δεν μπορεί να διαβάσει αυτόν τον φάκελο.

# Why the one-time move from Ensemblr 0.2 was refused.
failures-cutover-wrong-channel = Αυτό μπορεί να γίνει μόνο από εγκατεστημένο αντίγραφο του Ensemblr.
failures-cutover-legacy-running = Κλείστε το Ensemblr 0.2 και ελέγξτε ξανά.
failures-cutover-stale-plan = Τα αρχεία του Ensemblr 0.2 άλλαξαν μετά τον έλεγχο. Ελέγξτε τα ξανά πριν την εφαρμογή.
failures-cutover-unsafe-source = Ο φάκελος του Ensemblr 0.2 έχει μη ασφαλή διαδρομή. Επιλέξτε άλλον φάκελο.
failures-cutover-scan = Το Ensemblr δεν μπόρεσε να ελέγξει την εγκατάσταση 0.2. Η καταγραφή του daemon εξηγεί γιατί.
failures-cutover-apply = Το Ensemblr δεν μπόρεσε να ολοκληρώσει την προσθήκη. Τα αρχεία της έκδοσης 0.2 παραμένουν στη θέση τους. Περισσότερες πληροφορίες υπάρχουν στο αρχείο καταγραφής του δαίμονα.

# Toast: a request the daemon couldn't take.
failures-request-invalid = Το daemon του Ensemblr δεν δέχτηκε αυτό το αίτημα. Ενημερώστε μαζί την εφαρμογή και το daemon.
failures-internal = Παρουσιάστηκε σφάλμα στο daemon. Δείτε τις λεπτομέρειες στην καταγραφή του.
failures-unknown-project = Αυτό το έργο δεν υπάρχει πια.
failures-unknown-workspace = Αυτός ο χώρος εργασίας δεν υπάρχει πια.
failures-workspace-busy = Αυτός ο χώρος εργασίας είναι απασχολημένος με κάτι άλλο. Δοκιμάστε ξανά όταν τελειώσει.
failures-no-live-workspace = Αυτός ο χώρος εργασίας δεν έχει worktree.
failures-already-archived = Αυτός ο χώρος εργασίας είναι ήδη αρχειοθετημένος.
failures-not-archived = Αυτός ο χώρος εργασίας δεν είναι αρχειοθετημένος.
failures-not-merged = Το pull request ή το αίτημα συγχώνευσης αυτού του χώρου εργασίας δεν έχει γίνει merge, γι' αυτό δεν υπάρχει από πού να συνεχίσετε.
# Toast: $files names up to three files, then how many more.
failures-uncommitted-overwrite = Αν συνεχίσετε, θα αντικατασταθούν αλλαγές χωρίς commit σε αρχεία: { $files }. Κάντε commit ή απορρίψτε τις αλλαγές και δοκιμάστε ξανά.
failures-capture-failed = Η εργασία του χώρου εργασίας δεν μπόρεσε να διατηρηθεί, γι' αυτό δεν αφαιρέθηκε τίποτα.
failures-project-has-locked-workspaces = Το έργο περιέχει ακόμα κλειδωμένους αρχειοθετημένους χώρους εργασίας ({ $count }).
failures-workspace-locked = Αυτός ο αρχειοθετημένος χώρος εργασίας είναι κλειδωμένος.
failures-project-has-workspaces = { $count ->
    [one] Το έργο έχει ακόμη { $count } ενεργό χώρο εργασίας.
   *[other] Το έργο έχει ακόμη { $count } ενεργούς χώρους εργασίας.
}

# Part of a sentence naming changed files, when none are known.
failures-files-none = ορισμένα αρχεία
# Two or three files: $first is the comma-joined leading files, $last the final one.
failures-files-and = { $first } και { $last }
# More files than are named: $shown is the comma-joined files, $rest how many more.
failures-files-more = { $shown } και ακόμη { $rest }

# Toast: a place on disk that doesn't suit. $path is a path.
failures-not-a-repository = Το { $path } δεν είναι αποθετήριο git.
failures-not-repository-root = Ανοίξτε αντί γι' αυτό τη ρίζα του checkout: { $root }.
failures-path-exists = Το { $path } υπάρχει ήδη.
failures-settings-unparseable = Το { $path } δεν αναλύεται.
failures-forbidden-place = Το { $path } ανήκει στο Ensemblr 0.2 ή στο Concierge.

# Toast: git, GitHub, branches and names.
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-unavailable = { $forge ->
    [gitlab] Το GitLab CLI, glab, δεν είναι εγκατεστημένο ή δεν είναι συνδεδεμένο.
   *[other] Το GitHub CLI, gh, δεν είναι εγκατεστημένο ή δεν είναι συνδεδεμένο.
}
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-failed = { $forge ->
    [gitlab] Το GitLab CLI απέτυχε. Εκτελέστε glab auth status για να δείτε γιατί.
   *[other] Το GitHub CLI απέτυχε. Εκτελέστε gh auth status για να δείτε γιατί.
}
failures-git-failed = Το git απέτυχε. Η καταγραφή του daemon έχει την έξοδό του.
failures-branch-not-found = Δεν υπάρχει κλάδος { $branch }.
failures-branch-checked-out-workspace = Το { $branch } έχει γίνει checkout σε άλλον χώρο εργασίας.
failures-branch-checked-out-root = Το { $branch } έχει γίνει checkout στον ίδιο τον φάκελο του έργου. Αλλάξτε αυτόν τον φάκελο σε άλλον κλάδο ή ξεκινήστε νέο κλάδο από αυτόν.
failures-branch-checked-out-elsewhere = Το { $branch } έχει γίνει checkout στο { $path }. Αλλάξτε αυτόν τον φάκελο σε άλλον κλάδο ή αφαιρέστε το worktree, ή ξεκινήστε νέο κλάδο από αυτόν.
failures-branch-exists = Ο κλάδος { $branch } υπάρχει ήδη.
failures-branch-pinned = Το { $branch } δεν δημιουργήθηκε από αυτόν τον χώρο εργασίας, γι' αυτό κρατά το όνομά του.
failures-invalid-branch-name = Το { $branch } δεν είναι έγκυρο όνομα κλάδου.
failures-base-branch-missing = Το έργο δεν έχει βασικό κλάδο από τον οποίο να ξεκινήσει.
failures-pull-request-not-found = Δεν υπάρχει pull request ή αίτημα συγχώνευσης #{ $number }.
failures-fork-asks = Αυτό το αίτημα προέρχεται από αποθετήριο που δεν είναι δικό σας. Το Ensemblr ρωτά πριν εκτελέσει τον κώδικά του.
failures-issue-not-found = Δεν υπάρχει ζήτημα #{ $number }.
failures-issue-not-open = Το ζήτημα #{ $number } δεν είναι πλέον ανοιχτό και χωρίς υπεύθυνο σε αυτό το αποθετήριο.
failures-not-nameable = Δώσατε εσείς το όνομα σε αυτόν τον χώρο εργασίας, γι' αυτό οι πράκτορες δεν το αλλάζουν.

# Toast: why a name was refused.
failures-name-empty = Το όνομα δεν μπορεί να είναι κενό.
failures-name-too-long = Το όνομα είναι πολύ μεγάλο: έως 64 χαρακτήρες.
failures-name-leading-dot = Το όνομα δεν μπορεί να ξεκινά με τελεία.
failures-name-disallowed = Χρησιμοποιήστε στο όνομα γράμματα, ψηφία, κενά, τελείες, παύλες και κάτω παύλες.

# Toast: agents and their chats.
failures-chat-closed = Αυτή η συνομιλία είναι κλειστή.
# $model is a model name.
failures-unknown-model = Κανένας πράκτορας δεν εκτελεί το μοντέλο { $model }.
# $harness is a Harness's name.
failures-harness-unavailable = Το { $harness } δεν είναι διαθέσιμο.
failures-chat-not-running = Αυτή η συνομιλία δεν εκτελείται.
failures-model-on-other-harness = Το { $model } εκτελείται στο { $harness }.
failures-branch-unsupported = Το { $harness } δεν μπορεί να δημιουργήσει κλάδο συνομιλίας.
failures-branch-point-missing = Δεν υπάρχει prompt εκεί για να δημιουργηθεί κλάδος.
failures-harness-timed-out = Το { $harness } δεν απάντησε εγκαίρως. Δοκιμάστε ξανά.
failures-no-reset-waiting = Δεν είναι γνωστό πότε θα επανέλθει το όριο συχνότητας αιτημάτων.
failures-update-in-progress = Το Ensemblr εγκαθιστά μια ενημέρωση. Δοκιμάστε να στείλετε ξανά το μήνυμα σε λίγο.
failures-turn-running = Περιμένετε να τελειώσει ο πράκτορας τον γύρο του.
failures-unknown-prompt = Αυτή η ερώτηση έχει ήδη απαντηθεί.
failures-invalid-reply = Αυτές οι απαντήσεις δεν ταιριάζουν με τις ερωτήσεις.

# The composer's strip when a Harness refused a change to a Session setting, with the value asked for.
failures-change-refused-value = Το { $harness } δεν δέχτηκε { $setting ->
    [model] το μοντέλο
   *[thinking] το επίπεδο σκέψης
} { $value }.
# The same, when the value isn't known.
failures-change-refused = Το { $harness } δεν δέχτηκε { $setting ->
    [model] την αλλαγή του μοντέλου
   *[thinking] την αλλαγή του επιπέδου σκέψης
}.

failures-move-moving = Αυτό το Workspace μεταφέρεται αυτή τη στιγμή.
failures-move-refused = Δεν ήταν δυνατή η μεταφορά του Workspace.
failures-fleet-not-joined = Αυτός ο υπολογιστής δεν ανήκει σε Fleet.
failures-fleet-keyring = Η κλειδοθήκη αυτού του υπολογιστή δεν μπορεί να κρατήσει το κλειδί του Fleet.
failures-fleet-unknown-member = Το Fleet δεν έχει τέτοιο μέλος.
