## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Καλώς ήρθατε στο Ensemblr
onboarding-title-harness = Επιλέξτε πράκτορα
onboarding-title-forge = { $forge ->
    [github] Ρύθμιση του GitHub
    [gitlab] Ρύθμιση του GitLab
   *[other] Ρύθμιση των GitHub και GitLab
}
onboarding-title-linear = Σύνδεση του Linear
onboarding-title-ready = Έτοιμοι για εκκίνηση

# The sentence under a step's title.
onboarding-line-welcome = Κάθε πράκτορας δουλεύει στον δικό του χώρο εργασίας. Πώς θέλετε να ξεκινήσετε;
onboarding-line-harness = Το Ensemblr οδηγεί τα προγράμματα πρακτόρων που ήδη χρησιμοποιείτε. Αρκεί ένα εγκατεστημένο και συνδεδεμένο.
onboarding-line-forge = { $forge ->
    [github] Το Ensemblr χρησιμοποιεί το git και το gh για να κλωνοποιεί τα αποθετήριά σας και να ανοίγει pull requests από έναν χώρο εργασίας. Και τα δύο πρέπει να είναι εγκατεστημένα και το gh συνδεδεμένο.
    [gitlab] Το Ensemblr χρησιμοποιεί το git και το glab για να κλωνοποιεί τα αποθετήριά σας και να ανοίγει αιτήματα συγχώνευσης από έναν χώρο εργασίας. Και τα δύο πρέπει να είναι εγκατεστημένα και το glab συνδεδεμένο.
   *[other] Το Ensemblr χρησιμοποιεί τα git, gh και glab για να κλωνοποιεί τα αποθετήριά σας και να ανοίγει pull requests και αιτήματα συγχώνευσης από έναν χώρο εργασίας. Πρέπει να είναι εγκατεστημένα και συνδεδεμένα.
}

# The forge step's question, over its choice.
onboarding-forge-label = Πού βρίσκονται τα αποθετήριά σας;
# The forge step's choices: the forge to set up. "Both" sets up GitHub and GitLab.
# Same as English.
onboarding-forge-github = GitHub
# Same as English.
onboarding-forge-gitlab = GitLab
onboarding-forge-both = Και τα δύο
onboarding-line-linear = Προαιρετικό. Οι πράκτορες μπορούν να διαβάζουν το ζήτημα στο οποίο δουλεύουν και να το προωθούν.
onboarding-line-ready = Δείτε τι έχει ρυθμιστεί. Μπορείτε να αλλάξετε οτιδήποτε αργότερα στις Ρυθμίσεις.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Βήμα { $number } από { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved } από { $of } έτοιμα

# A start card's title. $forge is the forge picked on the forge step: github, gitlab, or other when none or both.
onboarding-start-forge = { $forge ->
    [github] Άνοιγμα έργου GitHub
    [gitlab] Άνοιγμα έργου GitLab
   *[other] Άνοιγμα φιλοξενούμενου έργου
}
onboarding-start-folder = Άνοιγμα έργου
onboarding-start-new = Γρήγορη εκκίνηση

# The line under a start card's title.
onboarding-start-line-github = Κλωνοποιήστε ένα από τα αποθετήριά σας ή οποιοδήποτε με το URL του.
onboarding-start-line-folder = Ένα checkout που υπάρχει ήδη σε αυτόν τον υπολογιστή, όπως βρίσκεται.
onboarding-start-line-new = Ένα νέο ιδιωτικό αποθετήριο, που δημιουργείται για εσάς.

# Ready's primary button for the start picked. $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-perform-forge = { $forge ->
    [github] Άνοιγμα έργου GitHub
    [gitlab] Άνοιγμα έργου GitLab
   *[other] Κλωνοποίηση έργου
}
onboarding-perform-folder = Άνοιγμα φακέλου
onboarding-perform-new = Δημιουργία έργου

# Ready's primary button when no start was picked: finishes the wizard.
onboarding-open-ensemblr = Άνοιγμα του Ensemblr

# Footer button: goes back a step.
onboarding-back = Πίσω
# Footer button: defers a step.
onboarding-later = Αργότερα
# Footer button: runs the checks again.
onboarding-check-again = Νέος έλεγχος
# Footer button: goes on.
onboarding-continue = Συνέχεια
# Welcome's one way out: finishes the wizard at once, leaving every step. Settings opens it again.
onboarding-skip = Παράλειψη προς το παρόν

# Why Continue is off on the agent step. Sits beside "Do this later".
onboarding-blocked-harness = Ετοιμάστε πρώτα έναν πράκτορα.
# Why Continue is off on the forge step. $forge is the forge picked: github, gitlab, or other when both.
onboarding-blocked-forge = { $forge ->
    [github] Εγκαταστήστε πρώτα το git και το gh και συνδεθείτε στο GitHub.
    [gitlab] Εγκαταστήστε πρώτα το git και το glab και συνδεθείτε στο GitLab.
   *[other] Εγκαταστήστε πρώτα τα git, gh και glab και συνδεθείτε στο GitHub και στο GitLab.
}

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Δεν ελέγχθηκε
onboarding-state-running = Έλεγχος…
onboarding-state-passed = Έτοιμο

# What an agent card says when its program isn't there.
onboarding-no-program = Δεν βρέθηκε στο PATH

# A fix's button; keep it short. Copy puts a command on the clipboard.
onboarding-fix-copy = Αντιγραφή
onboarding-fix-open-guide = Άνοιγμα οδηγού
onboarding-fix-open-settings = Άνοιγμα ρυθμίσεων
onboarding-fix-open-file = Άνοιγμα αρχείου

# Linear's row name on its step.
# Same as English.
onboarding-linear = Linear
# What a disconnected Linear row says.
onboarding-linear-later = Συνδεθείτε τώρα ή αργότερα από τις Ρυθμίσεις.
# Linear, connected.
onboarding-connected = Συνδεδεμένο
# Linear, not connected.
onboarding-not-connected = Μη συνδεδεμένο

# A gated step's name in Ready's summary.
onboarding-summary-harness = Ένας πράκτορας
onboarding-summary-forge = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] GitHub και GitLab
}
# Same as English.
onboarding-summary-linear = Linear

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = Το { $harness } είναι έτοιμο.
# Forge step resolved, in Ready's summary.
onboarding-done-forge = Συνδεδεμένο.
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Συνδεδεμένο.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Ρυθμίστηκε.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Σχεδόν έτοιμο

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = Κανένας πράκτορας δεν μπορεί να ξεκινήσει μέχρι να εγκατασταθεί και να συνδεθεί ένας.
onboarding-consequence-pull-requests = { $forge ->
    [github] Τα pull request δεν θα λειτουργούν μέχρι να συνδεθείτε στο GitHub.
    [gitlab] Τα αιτήματα συγχώνευσης δεν θα λειτουργούν μέχρι να συνδεθείτε στο GitLab.
   *[other] Τα pull request και τα αιτήματα συγχώνευσης δεν θα λειτουργούν μέχρι να συνδεθείτε στο GitHub και στο GitLab.
}
onboarding-consequence-issues = Οι χώροι εργασίας δεν θα συνδέονται με ζητήματα του Linear.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Άνοιγμα

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Επιλέξτε αποθήκη μυστικών στις Ρυθμίσεις πριν συνδέσετε το Linear.
