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
integrations-linear-refresh = Επαναφόρτωση ζητημάτων από το Linear
# The search box's placeholder: what it searches.
integrations-linear-search = Αναζήτηση τίτλου ή αριθμού
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = Αναζήτηση στο Linear…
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
integrations-linear-disconnect-body = Το token του και τα ζητήματα στην κρυφή μνήμη αφαιρούνται από αυτό το μηχάνημα.
# Confirm disconnect.
integrations-linear-confirm-disconnect = Επιβεβαίωση αποσύνδεσης
# Reconnect.
integrations-linear-reconnect = Επανασύνδεση
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = Επεξεργασία ζητήματος
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = Άνοιγμα στο Linear
# Loading.
integrations-linear-loading = Φόρτωση ζητημάτων του Linear…
# Empty.
integrations-linear-empty = Κανένα ζήτημα του Linear δεν ταιριάζει με αυτά τα φίλτρα.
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
integrations-linear-accounts-line = Οργανισμοί συνδεδεμένοι σε αυτό το μηχάνημα.
# Not connected.
integrations-linear-not-connected = Δεν έχει συνδεθεί κανένας λογαριασμός Linear.
# All organizations.
integrations-linear-all-organizations = Όλοι οι οργανισμοί
# Organization.
integrations-linear-organization = Οργανισμός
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
# The sign-in row's name.
integrations-linear-sign-in = Σύνδεση στο Linear
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = Ακύρωση σύνδεσης
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = Συνδεδεμένος ως { $viewer } · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = Συνδεδεμένος ως { $viewer } · { $state }. { $why }
