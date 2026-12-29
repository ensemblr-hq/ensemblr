## Linear's view, account and failure words.

# What `failure` says. Case: linear-client-id-missing.
integrations-linear-failure-linear-client-id-missing = Αυτή η έκδοση δεν έχει ρυθμισμένη εφαρμογή Linear.
# What `failure` says. Case: linear-not-connected.
integrations-linear-failure-linear-not-connected = Συνδεθείτε με το Linear για να δείτε τα ζητήματά του.
# What `failure` says. Case: linear-reconnect-required.
integrations-linear-failure-linear-reconnect-required = Συνδεθείτε ξανά σε αυτόν τον λογαριασμό Linear.
# What `failure` says. Case: linear-ambiguous-account.
integrations-linear-failure-linear-ambiguous-account = Περισσότεροι από ένας οργανισμοί έχουν αυτό το ζήτημα. Επιλέξτε έναν οργανισμό.
# What `failure` says.
integrations-linear-failure-linear-not-found = Το Linear δεν έχει ζήτημα { $issue }.
# What `failure` says. Case: linear-rate-limited.
integrations-linear-failure-linear-rate-limited = Το Linear περιορίζει τα αιτήματα. Δοκιμάστε ξανά σε λίγο.
# What `failure` says. Case: linear-permission-denied.
integrations-linear-failure-linear-permission-denied = Το Linear δεν επέτρεψε αυτή την αλλαγή.
# What `failure` says. Case: linear-unreachable.
integrations-linear-failure-linear-unreachable = Δεν ήταν δυνατή η πρόσβαση στο Linear.
# What `failure` says. Case: linear-sign-in-timed-out.
integrations-linear-failure-linear-sign-in-timed-out = Η σύνδεση στο Linear έληξε.
# What `failure` says. Case: linear-sign-in-denied.
integrations-linear-failure-linear-sign-in-denied = Η σύνδεση στο Linear απορρίφθηκε.
# What `failure` says. Case: linear-sign-in-canceled.
integrations-linear-failure-linear-sign-in-canceled = Η σύνδεση στο Linear ακυρώθηκε.
# What `failure` says. Case: linear-sign-in-ports-busy.
integrations-linear-failure-linear-sign-in-ports-busy = Καμία τοπική θύρα επιστροφής δεν είναι ελεύθερη για τη σύνδεση στο Linear.
# What `failure` says. Case: linear-asset-host-refused.
integrations-linear-failure-linear-asset-host-refused = Αυτή η εικόνα δεν προήλθε από τον διακομιστή μεταφορτώσεων του Linear.
# Why an organization's issues didn't load, as the clause after its name. Case: reconnect-required.
integrations-linear-why-reconnect-required = συνδεθείτε ξανά στις Ρυθμίσεις
# Why an organization's issues didn't load, as the clause after its name. Case: rate-limited.
integrations-linear-why-rate-limited = το Linear περιορίζει τα αιτήματα
# Why an organization's issues didn't load, as the clause after its name. Case: permission-denied.
integrations-linear-why-permission-denied = το Linear αρνήθηκε την πρόσβαση
# Why an organization's issues didn't load, as the clause after its name. Case: unreachable.
integrations-linear-why-unreachable = δεν ήταν δυνατή η πρόσβαση στο Linear
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed-account = { $organization } ({ $why })
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed = Δεν ήταν δυνατή η φόρτωση νέων ζητημάτων από: { $who }. Εμφανίζονται τα ζητήματα που φορτώθηκαν πριν.
# Loads the list again after some organizations failed.
integrations-linear-retry = Επανάληψη
# What `notice` says. Case: linear-narrowed.
integrations-linear-notice-linear-narrowed = Δεν ήταν δυνατή η φόρτωση νέων ζητημάτων από κάθε οργανισμό. Εμφανίζονται τα ζητήματα που φορτώθηκαν πριν.
# What `notice` says. Case: linear-revoke-failed.
integrations-linear-notice-linear-revoke-failed = Ο λογαριασμός αφαιρέθηκε εδώ, αλλά το Linear δεν επιβεβαίωσε την ανάκληση.
# What `notice` says. Case: linear-close-out-skipped.
integrations-linear-notice-linear-close-out-skipped = Το συνδεδεμένο ζήτημα δεν μετακινήθηκε επειδή ο οργανισμός του δεν είναι συνδεδεμένος εδώ.
# Issues.
integrations-linear-issues = Ζητήματα
# Reset filters.
integrations-linear-reset-filters = Επαναφορά φίλτρων
# Refresh's tooltip: what it reloads.
integrations-linear-refresh = Επαναφόρτωση ζητημάτων
# The search box's placeholder: what it searches.
integrations-linear-search = Αναζήτηση τίτλου ή αριθμού
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = Αναζήτηση ζητημάτων…
# The empty search's way out.
integrations-linear-clear-search = Εκκαθάριση αναζήτησης
# The list's words when `query` matches no issue.
integrations-linear-no-match = Κανένα ζήτημα δεν ταιριάζει με «{ $query }».
# Connect.
integrations-linear-connect = Σύνδεση με το Linear
# Disconnect.
integrations-linear-disconnect = Αποσύνδεση
# The question before a Linear organization is disconnected.
integrations-linear-disconnect-title = Αποσύνδεση αυτού του οργανισμού Linear;
# What disconnecting removes.
integrations-linear-disconnect-body = Το token του και τα ζητήματα στην κρυφή μνήμη αφαιρούνται από αυτόν τον υπολογιστή.
# Reconnect.
integrations-linear-reconnect = Επανασύνδεση
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = Επεξεργασία ζητήματος
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = Άνοιγμα στο Linear
# Loading.
integrations-linear-loading = Φόρτωση ζητημάτων…
# Empty.
integrations-linear-empty = Κανένα ζήτημα δεν ταιριάζει με αυτά τα φίλτρα.
# Above the open issue when it replaces the list in a narrow window.
integrations-linear-back = Πίσω στα ζητήματα
# Pick.
integrations-linear-pick = Επιλέξτε ένα ζήτημα για να δείτε τις λεπτομέρειές του.
# Comments.
integrations-linear-comments = Σχόλια
# Description.
integrations-linear-description = Περιγραφή
# Priority.
integrations-linear-priority = Προτεραιότητα
# Accounts.
# Same as English.
integrations-linear-accounts = Linear
# Accounts line.
integrations-linear-accounts-line = Συνδεδεμένοι οργανισμοί. Επιλέξτε στο { settings-rows-repository } › { settings-pane-issues } ποια ζητήματά τους ανήκουν σε κάθε αποθετήριο.
# The connect row's name while no account is listed.
integrations-linear-not-connected = Δεν έχει συνδεθεί κανένας λογαριασμός Linear
# All organizations.
integrations-linear-all-organizations = Όλοι οι οργανισμοί
# Organization.
# All teams.
integrations-linear-all-teams = Όλες οι ομάδες
# Team.
integrations-linear-team = Ομάδα
# Any assignee.
integrations-linear-any-assignee = Οποιοσδήποτε υπεύθυνος
# Assigned to me.
integrations-linear-assigned-to-me = Ανατεθειμένα σε εμένα
# Unassigned.
integrations-linear-unassigned = Χωρίς υπεύθυνο
# State.
integrations-linear-state = Κατάσταση
# The state filter with none chosen.
integrations-linear-all-states = Όλες οι καταστάσεις
# A workflow type's name, where Linear's own state name isn't known. Case: triage.
integrations-linear-state-triage = Διαλογή
# A workflow type's name, where Linear's own state name isn't known. Case: backlog.
integrations-linear-state-backlog = Εκκρεμότητες
# A workflow type's name, where Linear's own state name isn't known. Case: unstarted.
integrations-linear-state-unstarted = Δεν ξεκίνησε
# A workflow type's name, where Linear's own state name isn't known. Case: started.
integrations-linear-state-started = Ξεκίνησε
# A workflow type's name, where Linear's own state name isn't known. Case: completed.
integrations-linear-state-completed = Ολοκληρώθηκε
# A workflow type's name, where Linear's own state name isn't known. Case: canceled.
integrations-linear-state-canceled = Ακυρώθηκε
# A workflow type's name, where Linear's own state name isn't known. Case: open.
integrations-linear-state-open = Ανοιχτό
# Assignee.
integrations-linear-assignee = Υπεύθυνος
# No states.
integrations-linear-no-states = Δεν υπάρχουν γνωστές καταστάσεις
# Title.
integrations-linear-title = Τίτλος
# Writes the title and the description, then leaves editing.
integrations-linear-save = Αποθήκευση
# Leaves editing, dropping what wasn't saved.
integrations-linear-cancel = Άκυρο
# The issue window's label. Case: window.
integrations-linear-scope-window = Πρόσφατα
# The issue window's label. Case: started.
integrations-linear-scope-started = Ξεκίνησε
# The issue window's label. Case: unstarted.
integrations-linear-scope-unstarted = Δεν ξεκίνησε
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-urgent = Επείγον
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-high = Υψηλή
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-medium = Μεσαία
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-low = Χαμηλή
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-no-priority = Χωρίς προτεραιότητα
# An issue with no description.
integrations-linear-no-description = Χωρίς περιγραφή.
# No comments.
integrations-linear-no-comments = Δεν υπάρχουν σχόλια ακόμη.
# An issue in no Linear project.
integrations-linear-no-project = Κανένα έργο Linear
# Why Connect Linear is off with no OAuth app.
integrations-linear-no-client-id = Αυτή η έκδοση δεν έχει εφαρμογή Linear για σύνδεση. Προσθέστε το client ID της εφαρμογής OAuth του Linear ως app.linear.clientId στο config.json.
# The Connect button while the sign-in starts.
integrations-linear-starting = Έναρξη…
# Why Connect Linear is off with no secret store.
integrations-linear-store-first = Επιλέξτε πρώτα έναν χώρο αποθήκευσης μυστικών παραπάνω.
# An organization whose token lapsed.
integrations-linear-reconnect-required = Απαιτείται επανασύνδεση
# An account that signs in fine.
integrations-linear-connected = Συνδεδεμένο
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = Ακύρωση σύνδεσης
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = Συνδεδεμένος ως { $viewer } · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = Συνδεδεμένος ως { $viewer } · { $state }. { $why }
# The Settings row's title: Linear's Work on issue → Custom script opening an issue here.
integrations-linear-script-title = Εργασία σε ζήτημα από το Linear
# The row's words while Linear's coding tools file is read.
integrations-linear-script-checking = Ανάγνωση του αρχείου εργαλείων κώδικα του Linear…
# The row's words when Linear's file has no Work on issue command.
integrations-linear-script-missing = Ρυθμίστε το Work on issue → Custom script του Linear για να ανοίγει ένα ζήτημα εδώ, σε νέο χώρο εργασίας με το ζήτημα σε πρόχειρο.
# The row's words when Linear's file runs this install.
integrations-linear-script-ensemblr = Το σενάριο εγκαταστάθηκε.
# The row's words when Linear's file runs an Ensemblr at another path.
integrations-linear-script-other-ensemblr = Το Custom script του Linear εκτελεί ένα Ensemblr στο { $path }. Ενημερώστε το ώστε να εκτελεί αυτό.
# The row's words when Linear's file runs another program's command.
integrations-linear-script-other = Το Custom script του Linear εκτελεί το { $path }. Αντικαταστήστε το για να ανοίγουν τα ζητήματα εδώ.
# The row's words when Linear's file can't be read as JSON.
integrations-linear-script-unreadable = Το αρχείο εργαλείων κώδικα του Linear στο { $path } δεν διαβάζεται ως JSON, γι' αυτό το Ensemblr το αφήνει ως έχει. Διορθώστε το ή αφαιρέστε το και ανοίξτε ξανά τις Ρυθμίσεις.
# The note that Custom script is also a switch in Linear's settings.
integrations-linear-script-turn-on = Ενεργοποιήστε το Custom script στις ρυθμίσεις του Linear.
# The link to Linear's coding tools settings.
integrations-linear-script-open-linear = Άνοιγμα των ρυθμίσεων του Linear
# The row's button when Linear's file has no entry.
integrations-linear-script-set-up = Ρύθμιση
# The row's button when the entry runs an Ensemblr at another path.
integrations-linear-script-update = Ενημέρωση
# The row's button when the entry runs another command, and the confirmation's button.
integrations-linear-script-replace = Αντικατάσταση
# The row's button while the file is written.
integrations-linear-script-working = Εγγραφή…
# The question before another command is replaced.
integrations-linear-script-replace-title = Αντικατάσταση του custom script του Linear;
# What replacing copies first and what it keeps.
integrations-linear-script-replace-body = Το Custom script του Linear εκτελεί το { $path }. Το Ensemblr αντιγράφει πρώτα το αρχείο του Linear στο coding-tools.json.bak και αλλάζει μόνο την εντολή Work on issue· τα υπόλοιπα στο αρχείο μένουν.
# A toast: no connected organization has the issue Linear passed.
integrations-linear-script-refused-not-found = Καμία συνδεδεμένη οργάνωση του Linear δεν έχει το { $identifier }.
# A toast: the issue is in more than one connected organization.
integrations-linear-script-refused-ambiguous = Περισσότερες από μία συνδεδεμένες οργανώσεις του Linear έχουν το { $identifier }. Επιλέξτε την οργάνωση του ζητήματος στην προβολή Ζητημάτων και μετά «{ integrations-linear-new-workspace }».
# A toast: no Project fits the issue.
integrations-linear-script-refused-no-project = Κανένα έργο δεν ταιριάζει με το { $identifier }. Διαλέξτε στο Linear έναν φάκελο σε έργο που δέχεται το ζήτημα ή προσθέστε την ομάδα ή το έργο του στις Ρυθμίσεις › { settings-rows-repository } › { settings-pane-issues }.
# A toast: several Projects fit the issue, named.
integrations-linear-script-refused-several-projects = Το { $identifier } ταιριάζει με πολλά έργα: { $projects }. Διαλέξτε στο Linear έναν φάκελο ενός από αυτά.
# A toast: several Projects fit the issue.
integrations-linear-script-refused-several-projects-unnamed = Το { $identifier } ταιριάζει με πολλά έργα. Διαλέξτε στο Linear έναν φάκελο ενός από αυτά.
# A toast: Linear's coding tools file can't be read and was left alone.
integrations-linear-script-refused-unreadable = Το Ensemblr δεν μπορεί να διαβάσει το αρχείο εργαλείων κώδικα του Linear στο { $path } και το άφησε ως έχει.
# A toast: another program's command is in Linear's file and was left alone.
integrations-linear-script-refused-other-command = Το Custom script του Linear εκτελεί το { $path }, γι' αυτό το Ensemblr το άφησε ως έχει. Αντικαταστήστε το από τις Ρυθμίσεις › Ενσωματώσεις › Linear.

integrations-linear-open-integrations = Άνοιγμα ενσωματώσεων
integrations-linear-new-workspace = Νέος χώρος εργασίας
# The Issues view's button when a live Workspace already holds the issue.
integrations-linear-open-workspace = Άνοιγμα χώρου εργασίας
integrations-linear-apply-immediately = Οι αλλαγές ισχύουν αμέσως
integrations-linear-open-in-view = Άνοιγμα στην προβολή Ζητημάτων
integrations-linear-open-in-browser = Άνοιγμα στο πρόγραμμα περιήγησης
integrations-linear-another-organization = Άλλος οργανισμός
integrations-linear-waiting-for-organization = Επιλέξτε { $organization } στο πρόγραμμα περιήγησης για επανασύνδεση.
integrations-issues-view-refused-project = Επιλέξτε έναν χώρο εργασίας σε έργο που δέχεται το { $identifier } και δοκιμάστε ξανά εδώ. Στις Ρυθμίσεις › { settings-rows-repository } › { settings-pane-issues } επιλέγετε ποια ζητήματα δέχεται ένα έργο.
integrations-issues-view-refused-several-projects = Το { $identifier } ταιριάζει με πολλά έργα: { $projects }. Επιλέξτε έναν χώρο εργασίας σε ένα από αυτά και δοκιμάστε ξανά εδώ.

integrations-linear-waiting = Αναμονή για το Fleet

integrations-linear-waiting-line = Το Linear απέρριψε αυτή τη σύνδεση, και ένα μηχάνημα του Fleet σας που ίσως έχει νεότερη δεν έχει απαντήσει.

integrations-linear-connect-again = Σύνδεση ξανά

integrations-linear-why-waiting = περιμένει το Fleet

integrations-linear-disconnect-body-fleet = Το token του και τα ζητήματα στην κρυφή μνήμη αφαιρούνται από κάθε μηχάνημα του Fleet σας.
integrations-linear-state-closed = Κλειστό
integrations-issues-all-repositories = Όλα τα αποθετήρια
integrations-issues-all-containers = Όλες οι ομάδες και τα αποθετήρια
integrations-issues-capped-one = Για το { $repository } εμφανίζονται τα 100 πιο πρόσφατα ενημερωμένα ανοιχτά ζητήματα. Τα υπόλοιπα τα βρίσκει η αναζήτηση.
integrations-issues-capped-many = { $count ->
    [one] Για { $count } αποθετήριο εμφανίζονται μόνο τα 100 πιο πρόσφατα ενημερωμένα ανοιχτά ζητήματα. Τα υπόλοιπα τα βρίσκει η αναζήτηση.
   *[other] Για { $count } αποθετήρια εμφανίζονται μόνο τα 100 πιο πρόσφατα ενημερωμένα ανοιχτά ζητήματα. Τα υπόλοιπα τα βρίσκει η αναζήτηση.
}
integrations-issues-read-only = Δεν μπορείτε να αλλάξετε αυτό το ζήτημα.
integrations-issues-picture = Εικόνα
integrations-issues-repositories = { $count ->
    [one] { $count } αποθετήριο
   *[other] { $count } αποθετήρια
}
integrations-issues-saving = Αποθήκευση…
integrations-issues-stale = Η σύνδεση διακόπηκε, οπότε το ζήτημα δεν αλλάζει μέχρι να διαβαστεί ξανά. Όσα πληκτρολογήσατε διατηρούνται.
integrations-issues-replaced = Στη διεύθυνσή του βρίσκεται πλέον άλλο ζήτημα, οπότε δεν μπορεί να ανοίξει ούτε να αλλάξει εδώ.
integrations-issues-switched = Έχετε αλλάξει λογαριασμό από τότε που ανοίξατε το ζήτημα. Επιστρέψτε στον προηγούμενο για να το αλλάξετε ή ανοίξτε το ξανά.
integrations-issues-switched-editing = Έχετε αλλάξει λογαριασμό από τότε που ανοίξατε το ζήτημα. Επιστρέψτε στον προηγούμενο για να αποθηκεύσετε το πρόχειρο ή πατήστε Ακύρωση για να ξεκινήσετε από την αρχή.
integrations-issues-search-capped-one = Το { $repository } έχει περισσότερα αποτελέσματα από όσα εμφανίζονται. Προσθέστε λέξεις για να περιορίσετε την αναζήτηση.
integrations-issues-search-capped-many = { $count ->
    [one] { $count } αποθετήριο έχει περισσότερα αποτελέσματα από όσα εμφανίζονται. Προσθέστε λέξεις για να περιορίσετε την αναζήτηση.
   *[other] { $count } αποθετήρια έχουν περισσότερα αποτελέσματα από όσα εμφανίζονται. Προσθέστε λέξεις για να περιορίσετε την αναζήτηση.
}
integrations-issues-conflict-title = Κάποιος άλλος άλλαξε τον τίτλο. Το πρόχειρό σας διατηρείται· αν αποθηκεύσετε ξανά, αντικαθιστά τη δική του αλλαγή.
integrations-issues-conflict-description = Κάποιος άλλος άλλαξε την περιγραφή. Το πρόχειρό σας διατηρείται· αν αποθηκεύσετε ξανά, αντικαθιστά τη δική του αλλαγή.
integrations-issues-conflict-both = Κάποιος άλλος άλλαξε τον τίτλο και την περιγραφή. Το πρόχειρό σας διατηρείται· αν αποθηκεύσετε ξανά, αντικαθιστά τις δικές του αλλαγές.
integrations-issues-current-title = { $forge ->
    [gitlab] Ο τίτλος στο GitLab τώρα
   *[other] Ο τίτλος στο GitHub τώρα
}
integrations-issues-current-description = { $forge ->
    [gitlab] Η περιγραφή στο GitLab τώρα
   *[other] Η περιγραφή στο GitHub τώρα
}
integrations-issues-dropped = { $field ->
    [title] Ο νέος τίτλος δεν έγινε δεκτός.
    [description] Η νέα περιγραφή δεν έγινε δεκτή.
    [state] Η αλλαγή κατάστασης δεν έγινε δεκτή.
   *[assignee] Η αλλαγή στους υπεύθυνους δεν έγινε δεκτή.
}
integrations-issues-failure-unknown-repository = Αυτό το ζήτημα δεν ανήκει σε αποθετήριο κάποιου έργου εδώ.
integrations-issues-failure-not-found = Το ζήτημα δεν υπάρχει πια.
integrations-issues-failure-not-an-issue = Αυτό δεν είναι ζήτημα.
integrations-issues-failure-denied = Δεν σας επιτρέπεται να αλλάξετε αυτό το ζήτημα.
integrations-issues-failure-sign-in-changed = Έχετε αλλάξει λογαριασμό από τότε που ανοίξατε το ζήτημα.
integrations-issues-failure-unread-missing = { $forge ->
    [gitlab] Το glab δεν είναι εγκατεστημένο.
   *[other] Το gh δεν είναι εγκατεστημένο.
}
integrations-issues-failure-unread-signed-out = { $forge ->
    [gitlab] Το glab δεν είναι συνδεδεμένο.
   *[other] Το gh δεν είναι συνδεδεμένο.
}
integrations-issues-failure-unread-limited = { $forge ->
    [gitlab] Το GitLab περιορίζει τα αιτήματα. Δοκιμάστε ξανά αργότερα.
   *[other] Το GitHub περιορίζει τα αιτήματα. Δοκιμάστε ξανά αργότερα.
}
integrations-issues-failure-unread-failed = { $forge ->
    [gitlab] Το glab απέτυχε. Η αιτία φαίνεται στο αρχείο καταγραφής του.
   *[other] Το gh απέτυχε. Η αιτία φαίνεται στο αρχείο καταγραφής του.
}
