## Builder C's words (ADR 0115): the Backlog's and the Workspaces from issues' codes, the Board's issue cards and toolbar, and the new Workspace dialog's Issues tab.

# What `failure` says. Case: no-linked-issue.
integrations-trackers-failure-no-linked-issue = Αυτός ο χώρος εργασίας δεν δημιουργήθηκε από ζήτημα.
# What `failure` says. Case: issue-not-taken.
integrations-trackers-failure-issue-not-taken = Αυτό το ζήτημα δεν ανήκει σε αυτό το αποθετήριο. Επιλέξτε άλλο αποθετήριο ή προσθέστε την ομάδα ή το έργο του ζητήματος στις Ρυθμίσεις › { settings-rows-repository } › { settings-pane-issues }.
integrations-trackers-failure-issue-links-unreadable = Η επιλογή για αυτό το αποθετήριο στις Ρυθμίσεις › { settings-rows-repository } › { settings-pane-issues } δεν διαβάζεται. Δεν δέχεται ζητήματα και δεν μπορεί να αλλάξει σε αυτό το μηχάνημα.
# A change under Repository → Issues was refused, because it would have copied a list the settings file has a mistake in. $key is where, such as linear.projects.
integrations-trackers-failure-issue-links-file-unread = Δεν άλλαξε τίποτα: το { $key } στο .ensemblr/settings.toml δεν διαβάζεται. Διορθώστε το εκεί και δοκιμάστε ξανά.
# The same for a settings file that doesn't parse at all.
integrations-trackers-failure-issue-links-file-unparseable = Δεν άλλαξε τίποτα: το .ensemblr/settings.toml δεν διαβάζεται. Διορθώστε το αρχείο και δοκιμάστε ξανά.
# What `notice` says.
integrations-trackers-notice-team-key-ambiguous = Το κλειδί ομάδας { $key } χρησιμοποιείται σε { $organizations }. Επιλέξτε την ομάδα που εννοείτε στις Ρυθμίσεις › { settings-rows-repository } › { settings-pane-issues }.
# The toast after a dismissal.
integrations-trackers-dismissed = Το ζήτημα αποκρύφθηκε από το Backlog αυτού του υπολογιστή.
# The source facet's choices. Case: all.
integrations-trackers-source-all = Όλα τα ζητήματα
# The source facet's choices. Case: linear.
# Same as English.
integrations-trackers-source-linear = Linear
# The source facet's choices. Case: github.
# Same as English.
integrations-trackers-source-github = GitHub
# The source facet's choices. Case: gitlab.
# Same as English.
integrations-trackers-source-gitlab = GitLab
# The sort's choices. Case: priority.
integrations-trackers-sort-priority = Προτεραιότητα
# The sort's choices. Case: updated.
integrations-trackers-sort-updated = Τελευταία ενημέρωση
# The Assignee filter with nobody chosen.
integrations-trackers-anyone = Οποιοσδήποτε
# The Assignee filter's signed-in user.
integrations-trackers-me = Εγώ
# The Assignee filter's nobody.
integrations-trackers-unassigned = Χωρίς υπεύθυνο
# The Assignee menu's heading over the people.
integrations-trackers-assignee = Υπεύθυνος
# The issue view menu's heading over its sources.
integrations-trackers-source = Πηγή
# The issue view menu's heading over its sorts.
integrations-trackers-sort-by = Ταξινόμηση κατά
# Refresh, the toolbar's.
integrations-trackers-refresh = Ανανέωση ζητημάτων
# The toolbar's Refresh tooltip with when the issues were last refreshed. $stamp says it.
integrations-trackers-refresh-stamped = Ανανέωση ζητημάτων · { $stamp }
# The stamp before the sources answered once.
integrations-trackers-never-updated = Δεν έχει ενημερωθεί ακόμη
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-stale = Τελευταία λήψη { $ago }
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-fresh = Ενημερώθηκε { $ago }
# One banner: the sources folded, and why they couldn't be read.
integrations-trackers-banner-sources = { $count } πηγές
# One banner: the sources folded, and why they couldn't be read. Case: forge-missing. $forge is github or gitlab; gh and glab are the forges' command-line tools and stay as written.
integrations-trackers-banner-forge-missing = { $forge ->
    [gitlab] Δεν ήταν δυνατή η ανάγνωση: { $what }. Το glab δεν είναι εγκατεστημένο. Εμφανίζονται τα τελευταία ζητήματα που ελήφθησαν.
   *[other] Δεν ήταν δυνατή η ανάγνωση: { $what }. Το gh δεν είναι εγκατεστημένο. Εμφανίζονται τα τελευταία ζητήματα που ελήφθησαν.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-not-authenticated. $forge is github or gitlab.
integrations-trackers-banner-forge-not-authenticated = { $forge ->
    [gitlab] Δεν ήταν δυνατή η ανάγνωση: { $what }. Το glab δεν είναι συνδεδεμένο. Εμφανίζονται τα τελευταία ζητήματα που ελήφθησαν.
   *[other] Δεν ήταν δυνατή η ανάγνωση: { $what }. Το gh δεν είναι συνδεδεμένο. Εμφανίζονται τα τελευταία ζητήματα που ελήφθησαν.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-rate-limited. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-banner-forge-rate-limited = { $forge ->
    [gitlab] Δεν ήταν δυνατή η ανάγνωση: { $what }. Το GitLab περιορίζει τα αιτήματα. Δοκιμάστε ξανά αργότερα. Εμφανίζονται τα τελευταία ζητήματα που ελήφθησαν.
   *[other] Δεν ήταν δυνατή η ανάγνωση: { $what }. Το GitHub περιορίζει τα αιτήματα. Δοκιμάστε ξανά αργότερα. Εμφανίζονται τα τελευταία ζητήματα που ελήφθησαν.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-failed. $forge is github or gitlab.
integrations-trackers-banner-forge-failed = { $forge ->
    [gitlab] Δεν ήταν δυνατή η ανάγνωση: { $what }. Το glab απέτυχε και το αρχείο καταγραφής του λέει γιατί. Εμφανίζονται τα τελευταία ζητήματα που ελήφθησαν.
   *[other] Δεν ήταν δυνατή η ανάγνωση: { $what }. Το gh απέτυχε και το αρχείο καταγραφής του λέει γιατί. Εμφανίζονται τα τελευταία ζητήματα που ελήφθησαν.
}
# One banner: the sources folded, and why they couldn't be read. Case: linear.
integrations-trackers-banner-linear = Δεν ήταν δυνατή η ανάγνωση: { $what }. Το Linear δεν απάντησε. Εμφανίζονται τα τελευταία ζητήματα που ελήφθησαν.
# A priority's name, Linear's scale.
integrations-trackers-priority-urgent = Επείγον
# A priority's name, Linear's scale.
integrations-trackers-priority-high = Υψηλή
# A priority's name, Linear's scale.
integrations-trackers-priority-medium = Μεσαία
# A priority's name, Linear's scale.
integrations-trackers-priority-low = Χαμηλή
# A priority's name, Linear's scale.
integrations-trackers-priority-no-priority = Χωρίς προτεραιότητα
# The empty Backlog when no tracker is connected.
integrations-trackers-no-trackers = Δεν υπάρχουν ακόμη ζητήματα. Συνδέστε έναν λογαριασμό Linear ή Kaneo στις Ρυθμίσεις ή προσθέστε ένα αποθετήριο GitHub ή GitLab.
# Where a card's issue comes from: its tracker, then its Linear project, else its team's key, or its GitHub repository's name, short enough to stay whole on a narrow card.
integrations-trackers-origin = { $tracker } · { $place }
# The card menu's.
integrations-trackers-open-in-linear = Άνοιγμα στο Linear
# The card menu's. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-open-in-forge = { $forge ->
    [gitlab] Άνοιγμα στο GitLab
   *[other] Άνοιγμα στο GitHub
}
# The card menu's.
integrations-trackers-create-workspace = Δημιουργία χώρου εργασίας από ζήτημα…
# The card menu's.
integrations-trackers-dismiss = Αφαίρεση από το Backlog
# How to start work on a Board issue.
integrations-trackers-issue-card-tip = Κάντε διπλό κλικ ή σύρετε την κάρτα στη στήλη «{ board-column-in-progress }» για να δημιουργήσετε χώρο εργασίας.
# A card waiting for its Workspace.
integrations-trackers-creating = Δημιουργία χώρου εργασίας…
# The repository choice's title.
integrations-trackers-choose-repository = Για ποιο αποθετήριο προορίζεται;
# The Issues dialog's title.
integrations-trackers-picker-title = Νέος χώρος εργασίας από ζήτημα
# Its repository picker's label.
# Its button.
integrations-trackers-picker-create = Δημιουργία χώρου εργασίας
# Its cancel button.
integrations-trackers-picker-cancel = Άκυρο
# Its list with nothing in it.
integrations-trackers-picker-empty = Δεν υπάρχουν ζητήματα στο αποθετήριο που περιμένουν να ξεκινήσουν.
# Its list when the search matches nothing.
integrations-trackers-picker-no-match = Δεν βρέθηκαν ζητήματα που να ταιριάζουν και να περιμένουν έναρξη στο αποθετήριο.
# Its list with no Project yet.
integrations-trackers-picker-no-project = Ανοίξτε πρώτα ένα έργο.
# Why no Workspace was made on another Machine. $machine is its name.
integrations-trackers-issue-not-signed-in = Το «{ $machine }» δεν είναι συνδεδεμένο στον λογαριασμό αυτού του ζητήματος, οπότε δεν δημιουργήθηκε Workspace εκεί. Συνδέσου εκεί και δοκίμασε ξανά.
# How many issues the picker lists.
integrations-trackers-picker-count = { $count ->
        [one] { $count } ζήτημα
       *[other] { $count } ζητήματα
    }

# The chip of a linked issue from a tracker the app has no name for; keep it short.
integrations-trackers-linked-issue-label = Ζήτημα
# Same as English.
integrations-trackers-source-kaneo = Kaneo
integrations-trackers-open-in-kaneo = Άνοιγμα στο Kaneo
integrations-trackers-kaneo-column = Στήλη
integrations-trackers-kaneo-labels = Ετικέτες

integrations-trackers-kaneo-due = Προθεσμία
integrations-trackers-kaneo-no-due = Χωρίς προθεσμία
