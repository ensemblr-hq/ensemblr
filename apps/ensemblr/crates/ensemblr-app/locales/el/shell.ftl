## The shell's words: the title band, History, the empty and error states (phase 7, Builder A).

# The product's name, beside its mark when nothing else is named.
# Same as English.
shell-product = Ensemblr
# What the breadcrumb calls a view that isn't one Workspace. Case: workspace.
shell-view-workspace = Χώρος εργασίας
# What the breadcrumb calls a view that isn't one Workspace. Case: board.
shell-view-board = Πίνακας εργασιών
# What the breadcrumb calls a view that isn't one Workspace. Case: history.
shell-view-history = Ιστορικό
# What the breadcrumb calls a view that isn't one Workspace. Case: linear.
# Same as English.
shell-view-issues = Ζητήματα
# What the breadcrumb calls a view that isn't one Workspace. Case: cutover.
shell-view-cutover = Έλεγχος
# What the breadcrumb calls a view that isn't one Workspace. Case: settings.
shell-view-settings = Ρυθμίσεις
# What the breadcrumb calls a view that isn't one Workspace. Case: onboarding.
shell-view-onboarding = Εγκατάσταση
# A disabled command's tooltip: what it is, and why it can't run now.
shell-disabled = { $label }: { $reason }
# The Linux title band's menu button.
shell-main-menu = Μενού
# The welcome screen's line under the wordmark, with no Project yet.
shell-welcome-first = Εκτελέστε πράκτορες κώδικα δίπλα-δίπλα, τον καθένα στο δικό του worktree.
# The line with Projects but no Workspace shown.
shell-welcome-again = Διαλέξτε έναν χώρο εργασίας στην πλαϊνή στήλη ή προσθέστε άλλο έργο.
# The failure's action: connect again now.
shell-retry = Επανάληψη
# The centre when the daemon can't be reached; the app keeps trying.
shell-unreachable = Δεν είναι δυνατή η επικοινωνία με το daemon του Ensemblr.
# Unreachable next.
shell-unreachable-next = Το Ensemblr συνεχίζει να προσπαθεί και περιμένει περισσότερο ανάμεσα στις προσπάθειες όσο δεν αλλάζει κάτι.
# The button that copies the path a refusal shows, and what it says once it has.
shell-copy-path = Αντιγραφή διαδρομής
# Path copied.
shell-path-copied = Αντιγράφηκε.
# Said once a command is copied.
shell-copied = Αντιγράφηκε
# The local history couldn't be opened: what the screen says.
shell-history-unreadable = Το Ensemblr δεν μπορεί να ανοίξει το τοπικό ιστορικό του.
# History unreadable next.
shell-history-unreadable-next = Το αρχείο της βάσης δεδομένων του είναι κατεστραμμένο ή δεν διαβάζεται. Η «Βοήθεια ανάκτησης» δείχνει το αρχείο: μετακινήστε το στην άκρη και δοκιμάστε ξανά, και το Ensemblr θα ξεκινήσει νέο, κενό ιστορικό. Τα αποθετήριά σας και τα worktree τους μένουν ως έχουν.
# Shows the database file in the file manager.
shell-recovery-help = Βοήθεια ανάκτησης
# The disclosure over the log's last lines.
shell-details = Λεπτομέρειες
# Hide details.
shell-hide-details = Απόκρυψη λεπτομερειών
# The buttons beside Retry when the daemon left a log: open it, and copy what the screen says with the log's end, to paste in a report.
shell-open-log = Άνοιγμα αρχείου καταγραφής
# Copy diagnostics.
shell-copy-diagnostics = Αντιγραφή διαγνωστικών
# Diagnostics copied.
shell-diagnostics-copied = Αντιγράφηκε.
# The no-daemon screen as text: what it says, the log's path and end.
shell-diagnostics = Αρχείο καταγραφής: { $display }
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-reason = Είπε: { $why }. Διορθώστε το και δοκιμάστε ξανά.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-forbidden-place-next = Κλείστε το Ensemblr, ορίστε το { $dirs } σε δικό του φάκελο ή αφαιρέστε το, και ανοίξτε ξανά το Ensemblr.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-places-next = Ελέγξτε ότι το HOME είναι ορισμένο και ότι το { $dirs } περιέχει απόλυτη διαδρομή, κλείστε το Ensemblr και ανοίξτε το ξανά.
# The centre when the daemon speaks another protocol version.
shell-incompatible = Το daemon που εκτελείται είναι από άλλη έκδοση του Ensemblr.
# Incompatible next.
shell-incompatible-next = Σταματήστε το εκτελώντας αυτό σε τερματικό και δοκιμάστε ξανά. Το Ensemblr ξεκινά το daemon που ταιριάζει.
# The command that stops it. The app can't ask it to stop: it refuses this version's handshake.
# Same as English.
shell-stop-old-daemon = pkill -x ensemblr-daemon
# An archived Workspace's changes when it changed nothing.
shell-no-changes = Καμία αλλαγή
# The button that widens History back to every Project.
shell-every-project = Εμφάνιση όλων των έργων
# History with nothing archived.
shell-nothing-archived = Τίποτα αρχειοθετημένο ακόμη
# Nothing archived line.
shell-nothing-archived-line = Ένας αρχειοθετημένος χώρος εργασίας κρατά τον κλάδο και τη δουλειά του και επιστρέφει από εδώ.
shell-lock = Κλείδωμα από μαζική διαγραφή
shell-unlock = Ξεκλείδωμα
shell-locked-no-tick = Κλειδωμένο από μαζική διαγραφή. Ξεκλειδώστε το για να το επιλέξετε.
# The box over History's rows, with none ticked.
shell-select-all = Επιλογή όλων
# The same box once some are ticked.
shell-selected = { $count } επιλεγμένα
# The button that deletes the ticked Workspaces, after asking.
shell-delete-selected = Διαγραφή { $count }
# Its dialog's title, for more than one; one alone asks as its row's Delete does.
shell-delete-many-title = Διαγραφή { $count } χώρων εργασίας;
# Its body.
shell-delete-many-body = Η αρχειοθετημένη δουλειά τους, τα worktree τους και οι κλάδοι που δημιούργησαν χάνονται οριστικά.

# The right panel's tab for the agents; keep it short.
shell-right-panel-tab-agents = Πράκτορες
# The right panel's tab for every file in the Workspace; keep it short.
shell-right-panel-tab-all-files = Όλα τα αρχεία
# The right panel's tab for the changes; keep it short.
shell-right-panel-tab-changes = Αλλαγές
# The right panel's tab for the pull request's checks; keep it short.
shell-right-panel-tab-checks = Έλεγχοι
# The dock's tab that runs the setup script; keep it short.
shell-dock-tab-setup = Εγκατάσταση
# The dock's tab that runs the run script; keep it short.
shell-dock-tab-run = Εκτέλεση
# The dock's tab for a terminal; keep it short.
shell-dock-tab-terminal = Τερματικό

# Why the daemon is down, in the no-daemon screen: it is the generic next step.
shell-down-log-says = Το αρχείο καταγραφής του λέει γιατί. Διορθώστε το και δοκιμάστε ξανά.
# The no-daemon screen's headline when the daemon stopped as it started.
shell-down-stopped = Το daemon του Ensemblr σταμάτησε μόλις ξεκίνησε.
# What to do when Ensemblr couldn't run the daemon at all.
shell-down-not-run = Το Ensemblr δεν μπόρεσε να το εκτελέσει. Ελέγξτε ότι είναι εγκατεστημένο και δοκιμάστε ξανά.
# The no-daemon screen's headline when the daemon refused the folder it was given.
shell-down-forbidden-place = Το daemon δεν θα χρησιμοποιήσει αυτόν τον φάκελο. Ανήκει σε άλλο κανάλι του Ensemblr, στο Ensemblr 0.2 ή στο Concierge.
# The no-daemon screen's headline when something else sits where the daemon's socket goes.
shell-down-socket-occupied = Κάτι που δεν είναι το socket του daemon βρίσκεται εκεί όπου πρέπει να μπει το socket του.
# What to do when something else sits where the daemon's socket goes.
shell-down-socket-occupied-next = Μετακινήστε το ή διαγράψτε το και δοκιμάστε ξανά.
# The no-daemon screen's headline when the daemon couldn't listen on its socket.
shell-down-listen = Το daemon δεν μπόρεσε να ακούσει στο socket του.
# The no-daemon screen's headline when the daemon couldn't prepare one of its folders.
shell-down-directory = Το daemon δεν μπόρεσε να προετοιμάσει έναν από τους φακέλους του.
# What to do when the daemon couldn't prepare one of its folders.
shell-down-directory-next = Το αρχείο καταγραφής του ονομάζει τον φάκελο και το σφάλμα. Διορθώστε το και δοκιμάστε ξανά.
# The no-daemon screen's headline when the daemon couldn't start watching files.
shell-down-watch = Το daemon δεν μπόρεσε να αρχίσει την παρακολούθηση αρχείων.
# The no-daemon screen's headline when the daemon couldn't read an environment variable.
shell-down-environment = Το daemon δεν μπόρεσε να διαβάσει μία από τις μεταβλητές περιβάλλοντός του.
# What to do when the daemon couldn't read an environment variable.
shell-down-environment-next = Το αρχείο καταγραφής του ονομάζει τη μεταβλητή. Διορθώστε την ή αφαιρέστε την, κλείστε το Ensemblr και ανοίξτε το ξανά.
# The no-daemon screen's headline when the daemon couldn't work out where to keep its files.
shell-down-places = Το daemon δεν μπόρεσε να καθορίσει πού θα κρατά τα αρχεία του.

# A Workspace with no changes against its Base branch, in the title band.
shell-changes-none = Καμία αλλαγή ακόμη
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-files = { $files ->
        [one] { $files } αρχείο
       *[other] { $files } αρχεία
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added = +{ $added } · { $files ->
        [one] { $files } αρχείο
       *[other] { $files } αρχεία
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-removed = −{ $removed } · { $files ->
        [one] { $files } αρχείο
       *[other] { $files } αρχεία
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added-removed = +{ $added } −{ $removed } · { $files ->
        [one] { $files } αρχείο
       *[other] { $files } αρχεία
    }
# History's title line: how many Workspaces are archived.
shell-archived = { $count ->
        [one] { $count } αρχειοθετημένος χώρος εργασίας
       *[other] { $count } αρχειοθετημένοι χώροι εργασίας
    }
# History's title line narrowed to one Project.
shell-archived-in = { $count ->
        [one] { $count } αρχειοθετημένος χώρος εργασίας στο { $project }
       *[other] { $count } αρχειοθετημένοι χώροι εργασίας στο { $project }
    }
