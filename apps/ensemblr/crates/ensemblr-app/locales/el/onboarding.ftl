## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Καλώς ήρθατε στο Ensemblr
onboarding-title-harness = Επιλέξτε πράκτορα
onboarding-title-forge = Σύνδεση πλατφόρμας Git
onboarding-title-linear = Συστήματα ζητημάτων
onboarding-title-ready = Έτοιμοι για εκκίνηση

# The sentence under a step's title.
onboarding-line-welcome = Κάθε πράκτορας δουλεύει στον δικό του χώρο εργασίας. Πώς θέλετε να ξεκινήσετε;
onboarding-line-harness = Το Ensemblr οδηγεί τα προγράμματα πρακτόρων που ήδη χρησιμοποιείτε. Αρκεί ένα εγκατεστημένο και συνδεδεμένο.
onboarding-line-forge = Το Ensemblr χρησιμοποιεί το git, μαζί με το gh για το GitHub ή το glab για το GitLab, για να κλωνοποιεί τα αποθετήριά σας και να ανοίγει pull request ή αιτήματα συγχώνευσης από έναν χώρο εργασίας. Αρκεί μία πλατφόρμα εγκατεστημένη και συνδεδεμένη.

onboarding-line-linear = Συνδέστε Linear ή Kaneo για να εργαστείτε σε ζητήματα. Μπορείτε να το κάνετε αργότερα.
onboarding-line-ready = Δείτε τι έχει ρυθμιστεί. Μπορείτε να αλλάξετε οτιδήποτε αργότερα στις Ρυθμίσεις.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Βήμα { $number } από { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved } από { $of } έτοιμα
# A start card's title.
onboarding-start-remote = Κλωνοποίηση έργου

onboarding-start-folder = Άνοιγμα έργου
onboarding-start-new = Γρήγορη εκκίνηση
# The line under a start card's title.
onboarding-start-line-remote = Από το GitHub, το GitLab ή οποιοδήποτε URL git.

onboarding-start-line-folder = Ένα checkout που υπάρχει ήδη σε αυτόν τον υπολογιστή, όπως βρίσκεται.
onboarding-start-line-new = Ένα νέο ιδιωτικό αποθετήριο, που δημιουργείται για εσάς.
# Ready's primary button for the start picked.
onboarding-perform-remote = Κλωνοποίηση έργου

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
# Why Continue is off on the forge step.
onboarding-blocked-forge = Εγκαταστήστε πρώτα το git, μετά το gh ή το glab, και συνδεθείτε.

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Δεν ελέγχθηκε
onboarding-state-running = Έλεγχος…
onboarding-state-passed = Έτοιμο

# What an agent card says when its program isn't there.
onboarding-no-program = Δεν βρέθηκε στο PATH

# A line on Muse Code's card. Settings and Harnesses are the names of the window and its pane.
onboarding-muse-training = Με συνδρομή, η Meta μπορεί να εκπαιδεύει μοντέλα με όσα στέλνετε. Μπορείτε να το απενεργοποιήσετε στις Ρυθμίσεις, στην ενότητα Harness.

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
onboarding-summary-forge = Μια πλατφόρμα Git
# Same as English.
onboarding-summary-linear = Συστήματα ζητημάτων

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = Το { $harness } είναι έτοιμο.
# Forge step resolved, in Ready's summary. $forge is the forge that is ready: github, gitlab, or other when both.
onboarding-done-forge = { $forge ->
    [github] Το GitHub είναι έτοιμο.
    [gitlab] Το GitLab είναι έτοιμο.
   *[other] Τα GitHub και GitLab είναι έτοιμα.
}
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Συνδεδεμένο.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Ρυθμίστηκε.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Σχεδόν έτοιμο

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = Κανένας πράκτορας δεν μπορεί να ξεκινήσει μέχρι να εγκατασταθεί και να συνδεθεί ένας.
onboarding-consequence-pull-requests = Τα pull request και τα αιτήματα συγχώνευσης δεν θα λειτουργούν μέχρι να εγκατασταθεί και να συνδεθεί το gh ή το glab.
onboarding-consequence-issues = Οι χώροι εργασίας δεν θα συνδέονται με ζητήματα Linear ή Kaneo.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Άνοιγμα

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Επιλέξτε αποθήκη μυστικών στις Ρυθμίσεις πριν συνδέσετε το Linear.

# The forge step's button that opens a forge the user doesn't use, to set it up on purpose. $forge is github, gitlab or other.
onboarding-forge-set-up-too = { $forge ->
    [github] Ρύθμιση και του GitHub
    [gitlab] Ρύθμιση και του GitLab
   *[other] Ρύθμιση και άλλου παρόχου
}
