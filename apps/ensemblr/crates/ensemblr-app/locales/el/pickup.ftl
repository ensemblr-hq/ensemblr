## Issue pickup in Repository → Scripts (ADR 0275): its rows, its Add and Edit dialog, the ready marker's menu and a run's record. Tracker names, branches, Workspace names, spans and file names stay as written.

# The section's title.
pickup-title = Ανάληψη ζητημάτων
# What the section is for.
pickup-intro = Ξεκινά πράκτορες για τα έτοιμα ζητήματα.
pickup-empty = Αυτό το έργο δεν αναλαμβάνει ζητήματα.
pickup-loading = Ανάγνωση των αναλήψεων…
# Button that opens the dialog for a new pickup.
pickup-add = Προσθήκη ανάληψης
pickup-edit = Επεξεργασία
# Menu item of a row.
pickup-remove = Αφαίρεση…
# Menu item on a pickup the Workspace removes: puts the block back.
pickup-keep = Διατήρηση
# Button that opens the menu of statuses and labels.
pickup-choose = Επιλογή
# Tooltip of a row's ⋯ button.
pickup-more = Περισσότερα
# A refused write: somebody else changed settings.toml meanwhile.
pickup-file-changed = Το αρχείο άλλαξε μετά την ανάγνωση, οπότε δεν αποθηκεύτηκε τίποτα. Κάντε ξανά την αλλαγή.
pickup-file-unwritable = Δεν αποθηκεύτηκε τίποτα. Η εγγραφή θα έχανε κάτι από το settings.toml, οπότε κάντε την αλλαγή στο αρχείο.

# The card of teams and projects whose issues are picked up.
pickup-scope-title = Ζητήματα από
pickup-scope-linear-teams = Ομάδες Linear
pickup-scope-linear-teams-hint = Καθορίζει επίσης ποια ζητήματα Linear εμφανίζει εδώ το Backlog.
pickup-scope-linear-teams-all = Όλες οι ομάδες αυτών των έργων
pickup-scope-linear-projects = Έργα Linear
pickup-scope-linear-projects-all = Όλα τα έργα αυτών των ομάδων
pickup-scope-kaneo-projects = Έργα Kaneo
# A list of teams or projects with nothing in it. $tracker is Linear or Kaneo.
pickup-scope-none = Κανένα: δεν αναλαμβάνονται ζητήματα από το { $tracker }
pickup-scope-add-team = Προσθήκη ομάδας
pickup-scope-add-linear-project = Προσθήκη έργου Linear
pickup-scope-add-kaneo-project = Προσθήκη έργου Kaneo
# Tooltip of a chip's × button. $name is the team or project.
pickup-scope-remove-tip = Αφαίρεση { $name }
# Under a list that the Workspace changes. $entries is the list on the base branch.
pickup-scope-merged = Στον βασικό κλάδο: { $entries }
pickup-scope-merged-none = Στον βασικό κλάδο: κανένα
# Under a list of the file that isn't used, because the user picked links for the tracker in Repository → Issues. $tracker is Linear or Kaneo.
pickup-scope-picked = Δεν χρησιμοποιείται: ισχύει η επιλογή για το { $tracker } στα { settings-pane-issues }.
pickup-scope-from-app = Επιλέχθηκαν στα { settings-pane-issues }.
# Tooltip of a chip no connected account knows.
pickup-scope-unknown = Κανένας συνδεδεμένος λογαριασμός δεν γνωρίζει αυτό το στοιχείο.
pickup-scope-repository = Αποθετήριο

# Before the ready status or label of a row, which follows it.
pickup-row-marked = Ζητήματα με σήμανση
# $active is how many picked-up Sessions are at work, $limit how many are allowed.
pickup-row-at-work = { $active } από { $limit } σε εργασία
# $limit is the most Sessions at once, 1 to 10.
pickup-row-at-most = Έως { $limit } ταυτόχρονα
pickup-row-batched = Μία συνεδρία για όλα τα έτοιμα ζητήματα
pickup-row-unbatched = Μία συνεδρία για κάθε ζήτημα
# $ago is a span such as 4m. $started and $left are counts of issues.
pickup-row-latest = Τελευταία εκτέλεση πριν από { $ago }: ξεκίνησαν { $started }, παραλείφθηκαν { $left }
# $ago is a span such as 4m.
pickup-row-latest-none = Τελευταία εκτέλεση πριν από { $ago }: κανένα ζήτημα δεν ήταν έτοιμο
pickup-row-latest-checked = Τελευταία εκτέλεση πριν από { $ago }: έλεγχος για αρχειοθέτηση
pickup-row-changed = Η κατάσταση ή το prompt άλλαξε από την ενεργοποίηση. Ελέγξτε τα και ενεργοποιήστε ξανά την ανάληψη.
# Under a pickup that is off because what is picked under Repository → Issues is no longer what it was when the user turned it on.
pickup-row-links-changed = Η επιλογή στα { settings-pane-issues } άλλαξε από την ενεργοποίηση. Ελέγξτε την και ενεργοποιήστε ξανά την ανάληψη.
pickup-repository-changed = Όταν την ενεργοποιήσατε, τα ζητήματα προέρχονταν από το { $approved }. Τώρα προέρχονται από το { $now }. Ενεργοποιήστε ξανά την ανάληψη για να χρησιμοποιηθεί αυτό.
pickup-repository-gone = Όταν την ενεργοποιήσατε, τα ζητήματα προέρχονταν από το { $approved }. Τώρα δεν διαβάζεται κανένα αποθετήριο. Ενεργοποιήστε ξανά την ανάληψη.
pickup-repository-new = Όταν την ενεργοποιήσατε, δεν διαβαζόταν κανένα αποθετήριο. Τώρα τα ζητήματα προέρχονται από το { $now }. Ενεργοποιήστε ξανά την ανάληψη για να χρησιμοποιηθεί αυτό.
pickup-row-not-merged = Δεν έχει γίνει merge
# Over the keys the Workspace changes. $branch is the Workspace's branch.
pickup-row-after-merge = Μετά το merge του { $branch }:
# A pickup the Workspace removes. $branch is its branch.
pickup-row-removed = Ο κλάδος { $branch } την αφαιρεί. Εκτελείται μέχρι να γίνει merge.
# Tooltip of the switch of a pickup that isn't merged.
pickup-row-switch-not-merged = Κάντε πρώτα merge: εκτελείται μόνο ό,τι υπάρχει στον βασικό κλάδο.

pickup-skip-linear = Δεν αναλαμβάνονται ζητήματα Linear: ορίστε τουλάχιστον μία ομάδα ή ένα έργο.
pickup-skip-kaneo = Δεν αναλαμβάνονται ζητήματα Kaneo: ορίστε τουλάχιστον ένα έργο.
# $tracker is Linear or Kaneo. The pick made in Repository → Issues is damaged on that Machine.
pickup-skip-links-unreadable = Δεν αναλαμβάνονται ζητήματα από το { $tracker }: η επιλογή στα { settings-pane-issues } δεν διαβάζεται.
# $key is a Linear team's key.
pickup-skip-team-ambiguous = Το { $key } ορίζει ομάδα σε περισσότερους από έναν οργανισμούς Linear, οπότε παραλείπεται. Επιλέξτε τη σωστή ομάδα από τη λίστα.
# $key is a Kaneo project's key.
pickup-skip-project-ambiguous = Το { $key } ορίζει έργο σε περισσότερους από έναν οργανισμούς Kaneo, οπότε παραλείπεται. Επιλέξτε το σωστό έργο από τη λίστα.
pickup-forge-unknown = Δεν ήταν δυνατό να αναγνωριστεί το forge του αποθετηρίου. Αν χρησιμοποιείτε μόνο Linear ή Kaneo, ορίστε git.forge = "none".
pickup-skip-unknown-link = Κανένας συνδεδεμένος λογαριασμός { $tracker } δεν έχει το { $name }, οπότε δεν αναλαμβάνεται ζήτημα από αυτό.
pickup-skip-unknown-marker = Δεν υπάρχει ετικέτα ούτε ανοιχτή κατάσταση με το όνομα { $marker } ({ $trackers }), οπότε κανένα ζήτημα δεν είναι έτοιμο.

pickup-form-add-title = Προσθήκη ανάληψης ζητημάτων
# $name is the pickup.
pickup-form-edit-title = Επεξεργασία { $name }
pickup-form-name = Όνομα
pickup-form-status = Κατάσταση ετοιμότητας
pickup-form-label = Ετικέτα ετοιμότητας
pickup-form-status-or-label = Κατάσταση ή ετικέτα ετοιμότητας
# Same as English.
pickup-form-prompt = Prompt
pickup-form-prompt-hint = Ο σύνδεσμος του ζητήματος προστίθεται μετά από αυτό.
# Field label: how often it looks for issues.
pickup-form-every = Κάθε
# Field label: the most Sessions at once.
pickup-form-at-most = Έως
# After the At most field.
pickup-form-at-most-unit = ζητήματα ταυτόχρονα
pickup-form-at-most-unit-batched = συνεδρίες ταυτόχρονα
pickup-form-batch = Ανάληψη των έτοιμων ζητημάτων μαζί
pickup-form-batch-help = Μία συνεδρία αναλαμβάνει όλα τα έτοιμα ζητήματα, έως { $count } τη φορά.
# $workspace is the Workspace whose settings.toml is written.
pickup-form-saved-in = Αποθηκεύεται στο { $workspace }. Ισχύει όταν γίνει merge αυτός ο κλάδος.
pickup-form-turns-off = Απενεργοποιείται με το merge, μέχρι να την ενεργοποιήσετε ξανά.
pickup-form-stale = Το αρχείο άλλαξε από τότε που άνοιξε αυτό το παράθυρο. Κλείστε το και ανοίξτε το ξανά.
pickup-form-add = Προσθήκη
pickup-form-save = Αποθήκευση
pickup-form-saving = Αποθήκευση…

pickup-problem-name = Χρησιμοποιήστε γράμματα, ψηφία και παύλες, έως 64 χαρακτήρες.
pickup-problem-name-taken = Άλλος αυτοματισμός έχει αυτό το όνομα.
pickup-problem-marker = Γράψτε την κατάσταση ή την ετικέτα.
pickup-problem-prompt = Γράψτε ένα prompt.
pickup-problem-goal = Το prompt δεν μπορεί να είναι εντολή /goal. Στόχο ορίζετε μόνο εσείς.
pickup-problem-every = Γράψτε έναν ακέραιο και s, m ή h, όπως 15m.
pickup-problem-every-short = Το μικρότερο διάστημα είναι 1m.
pickup-problem-at-most = Γράψτε έναν αριθμό από 1 έως 10.

# A group of the ready marker's menu. $forge is GitHub or GitLab.
pickup-choices-labels = Ετικέτες { $forge }
pickup-choices-reading = Ανάγνωση καταστάσεων…
pickup-choices-reading-labels = Γίνεται ανάγνωση των labels…
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-choices-failed = Δεν είναι δυνατή η ανάγνωση του { $tracker } τώρα. Μπορείτε να πληκτρολογήσετε το όνομα.
pickup-choices-no-team = Ορίστε πρώτα μια ομάδα.
pickup-choices-no-project = Ορίστε πρώτα ένα έργο.
# $tracker is Linear or Kaneo. Every link was removed under Repository → Issues, which counts instead of the file.
pickup-choices-none-picked = Δεν αναλαμβάνονται ζητήματα από το { $tracker }: δεν έχει επιλεγεί τίποτα στα { settings-pane-issues }.
pickup-choices-no-status = Το { $tracker } δεν έχει ανοιχτή κατάσταση με αυτό το όνομα.
pickup-choices-no-label = Το { $tracker } δεν έχει ετικέτα με αυτό το όνομα.
# $teams is a list of team or project keys.
pickup-choices-partly = Δεν υπάρχει σε όλες τις ομάδες: λείπει από { $teams }.
pickup-choices-partly-projects = Δεν υπάρχει σε όλα τα project: λείπει από { $projects }.

pickup-remove-title = Αφαίρεση του { $name };
# $workspace is the Workspace whose settings.toml is written.
pickup-remove-body = Αφαιρείται από το settings.toml του { $workspace }. Η ανάληψη εκτελείται μέχρι να γίνει merge αυτός ο κλάδος.
pickup-remove-body-unmerged = Αφαιρείται από το settings.toml του { $workspace }.
pickup-remove-ok = Αφαίρεση

pickup-run-show = Προβολή εκτέλεσης
# $name is the pickup.
pickup-run-title = Τελευταία εκτέλεση του { $name }
pickup-run-started = Ξεκίνησαν
pickup-run-left-out = Παραλείφθηκαν
# A reason issues were left out; their identifiers follow it.
pickup-run-taken = Έχει ήδη χώρο εργασίας
pickup-run-over-limit = Πάνω από το όριο
# $reason says why.
pickup-run-not-created = Δεν δημιουργήθηκε ο χώρος εργασίας του: { $reason }
pickup-run-interrupted = Σταμάτησε πριν ξεκινήσει
# After the first identifiers of a long list.
pickup-run-more = και { $count } ακόμη
pickup-run-more-left-out = { $count ->
        [one] Παραλείφθηκε ακόμη { $count } ζήτημα.
       *[other] Παραλείφθηκαν ακόμη { $count } ζητήματα.
    }
pickup-run-none-ready = Κανένα ζήτημα δεν ήταν έτοιμο.
pickup-run-archive-check = Έγινε έλεγχος αν οι ολοκληρωμένοι χώροι εργασίας μπορούν να αρχειοθετηθούν. Τα νέα ζητήματα περιμένουν το διάστημα.
pickup-run-looking = Αναζήτηση έτοιμων ζητημάτων…
# After an issue whose agent never started. $reason says why.
pickup-run-not-started = Ο πράκτοράς του δεν ξεκίνησε: { $reason }
pickup-run-starting = Εκκίνηση του πράκτορά του…
# Where an issue's Workspace name would be once it is gone.
pickup-run-gone = Ο χώρος εργασίας αφαιρέθηκε
pickup-run-archived = { $workspace } (αρχειοθετημένος)
pickup-run-not-connected = Δεν έχει γίνει σύνδεση στο { $tracker } εκεί.
pickup-run-truncated = Το { $tracker } έχει περισσότερα ζητήματα από όσα διαβάζει μία εκτέλεση.
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-run-unread = Δεν ήταν δυνατή η ανάγνωση του { $tracker }.
# $tool is gh or glab.
pickup-run-unread-missing = Δεν ήταν δυνατή η ανάγνωση του { $tracker }: το { $tool } δεν είναι εγκατεστημένο.
pickup-run-unread-signed-out = Δεν ήταν δυνατή η ανάγνωση του { $tracker }: το { $tool } δεν είναι συνδεδεμένο.
pickup-run-unread-limited = Δεν ήταν δυνατή η ανάγνωση του { $tracker }: περιορίζει τα αιτήματα.