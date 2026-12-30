## Settings, Memory: what agents remember (ADR 0318).

# Label of the Shared memory switch.
memory-switch = Κοινή μνήμη

# Under that label: what the switch does.
memory-switch-line = Τα Claude Code, Codex και Pi μοιράζονται μία μνήμη σε όλο το Fleet σας. Όταν είναι ανενεργή, το καθένα χρησιμοποιεί ξανά τη δική του.

# Under the switch while it is off.
memory-restart = Οι συνομιλίες που εκτελούνται ήδη συνεχίζουν να τη χρησιμοποιούν μέχρι να επανεκκινηθούν.

# On a repository’s page while the switch is off.
memory-off = Η κοινή μνήμη είναι ανενεργή.

# In place of an empty list under All repositories while the switch is off.
memory-nothing = Τίποτα ακόμη.

# Button that adds a memory.
memory-add = Προσθήκη

# Title of the dialog that adds a memory.
memory-add-title = Προσθήκη μνήμης

# Title of the dialog that edits a memory.
memory-edit-title = Επεξεργασία μνήμης

# Button that saves the dialog.
memory-save = Αποθήκευση

# Label of the field with one line that says what to remember.
memory-summary = Σύνοψη

# What the empty Summary field shows.
memory-summary-hint = Τι πρέπει να θυμούνται οι πράκτορες;

# Label of the field with the memory’s full text.
memory-details = Λεπτομέρειες (προαιρετικά)

# What the empty Details field shows.
memory-details-hint = Τι άλλο πρέπει να γνωρίζουν οι πράκτορες;

# Label of the picker of where a memory applies.
memory-place = Ισχύει για

# A group title and a choice: memories that every repository gets.
memory-all = Όλα τα αποθετήρια

# The choice and the timeline word for the repository at hand.
memory-this-repository = Αυτό το αποθετήριο

# On a repository’s page while no repository is picked.
memory-no-repository = Δεν έχει επιλεγεί αποθετήριο.

# Shown before the list arrives.
memory-loading = Φόρτωση…

# Menu item that opens the edit dialog.
memory-edit = Επεξεργασία

# Menu item and button that moves memories elsewhere.
memory-move = Μετακίνηση σε…

# Menu item and button that deletes a memory.
memory-delete = Διαγραφή

# Title of the question before a memory is deleted.
memory-delete-title = Διαγραφή αυτής της μνήμης;

# What a screen reader calls a row’s menu button. $name is the memory’s summary.
memory-actions-for = Ενέργειες για { $name }

# Why a change failed.
memory-failure-gone = Αυτή η μνήμη διαγράφηκε ή μετακινήθηκε.

# Why a save failed.
memory-failure-description = Η σύνοψη είναι μία γραμμή έως 1.000 χαρακτήρες.

# Why a save failed.
memory-failure-text = Οι λεπτομέρειες δεν μπορούν να ξεπερνούν τα 16 KB.

# Why a save failed.
memory-failure-secret = Φαίνεται ότι περιέχει μυστικό ή διακριτικό. Αφαιρέστε το και αποθηκεύστε ξανά.

# Shown in place of the list when nothing is remembered there.
memory-empty = Τίποτα ακόμη. Οι πράκτορες αποθηκεύουν εδώ όταν τους διορθώνετε ή ορίζετε έναν μόνιμο κανόνα.

# Title of one row and its dialog: memories that no repository’s page shows.
memory-unsorted = Αταξινόμητες

# Under the Unsorted title: where these came from, and that sorting them is optional.
memory-unsorted-line = Από παλιούς φακέλους του Claude Code που δεν ταιριάζουν με κανένα αποθετήριο. Οι πράκτορες τις βρίσκουν όταν ψάχνουν, οπότε μπορείτε να τις αφήσετε εδώ.

# The same line while the Shared memory switch is off.
memory-unsorted-line-off = Από παλιούς φακέλους του Claude Code που δεν ταιριάζουν με κανένα αποθετήριο.

# Button on the Unsorted row. $count is how many memories it holds.
memory-count = { $count ->
    [one] { $count } μνήμη
   *[other] { $count } μνήμες
}

# Who saved a row and when: $who is a product name such as Claude Code, or memory-you; $when such as "2 days ago".
memory-by = { $who }, { $when }

# The user, as the one who saved a memory.
memory-you = Εσείς

# Who saved a row that was brought in from a Harness’s own memory files.
memory-imported = Εισαγμένη

# Shown when the daemon that keeps the memories doesn’t answer.
memory-unanswered = Ο δαίμονας του Ensemblr δεν απαντά, οπότε οι μνήμες δεν μπορούν να διαβαστούν ή να αλλάξουν.

# What a screen reader calls a group’s Move to… button. $folder is its name.
memory-move-folder = Μετακίνηση όλων από το { $folder }
