## Builder C's words (phase 11): the attach-and-link button and its menu, the linked row, the offer to link a folder outside the Workspace, the prompt's Restore item, the checkpoint picker, and the restore dialog.

# The attach-and-link button's tooltip.
agent-files-menu = Επισύναψη φακέλου ή περίληψης, ή σύνδεση καταλόγου
# The attach-and-link button's label while no directory is linked.
agent-files-add = Προσθήκη φακέλου
# The menu's heading over the directories linked lately.
agent-files-recent = Πρόσφατα
# The menu's heading over the Workspace's saved Session summaries, shown only when there is one to attach.
agent-files-summaries = Περιλήψεις
# A summary's row: its title and when it was saved.
agent-files-summary-row = { $title } · { $ago }
# The menu's Recent heading with nothing under it.
agent-files-no-recent = Δεν έχουν συνδεθεί ακόμη κατάλογοι
# The folder picker's accept button for Attach Folder….
agent-files-pick-attach = Επισύναψη
# The folder picker's accept button for Link Directory….
agent-files-pick-link = Σύνδεση
# The linked row's label.
agent-files-linked = Συνδεδεμένα
# The linked row's tooltip: what a link lets the agent do, and what it doesn't hold back (ADR 0109).
agent-files-linked-tooltip = Ο πράκτορας μπορεί να διαβάζει αυτούς τους φακέλους. Τα εργαλεία αρχείων του δεν μπορούν να γράψουν σε αυτούς· μια εντολή κελύφους μπορεί, εκτός αν η λειτουργία δικαιωμάτων σας ζητά πρώτα έγκριση.
# The linked row while a turn runs and the change waits.
agent-files-pending = Ισχύει στην επόμενη αποστολή
# A linked directory's remove button.
agent-files-unlink = Αποσύνδεση
# The offer's button.
agent-files-link-it = Σύνδεση καταλόγου
# The offer's dismiss button.
agent-files-dismiss = Απόρριψη
# The offer beside a folder the Workspace doesn't hold.
agent-files-outside = Το { $path } βρίσκεται εκτός αυτού του χώρου εργασίας.
# A prompt's menu item.
agent-files-restore-item = Επαναφορά αρχείων πριν από αυτόν τον γύρο…
# Why a prompt's Restore item is off. Case: turns-running.
agent-files-blocked-turns-running = Περιμένετε να τελειώσουν οι πράκτορες αυτού του χώρου εργασίας.
# Why a prompt's Restore item is off. Case: disconnected.
agent-files-blocked-disconnected = Το Ensemblr δεν είναι συνδεδεμένο με το daemon του.
# Why a prompt's Restore item is off. Case: pruned.
agent-files-blocked-pruned = Αυτό το σημείο ελέγχου δεν υπάρχει πια: διατηρούνται μόνο τα 200 νεότερα.
# The restore dialog's title once the restore failed.
agent-files-restore-failed = Δεν ήταν δυνατή η επαναφορά των αρχείων
# The picker's title.
agent-files-picker-title = Επαναφορά σημείου ελέγχου
# The picker's line under its title.
agent-files-picker-note = Κάθε γύρος αποθηκεύει τα αρχεία του χώρου εργασίας όταν ξεκινά. Επιλέξτε τον γύρο πριν από τον οποίο θέλετε να γυρίσετε.
# The picker with nothing to list.
agent-files-picker-empty = Δεν υπάρχουν ακόμη σημεία ελέγχου. Ένα αποθηκεύεται με την έναρξη κάθε γύρου.
# A backup's line in the picker: the files as they were before a restore.
agent-files-backup = Τα αρχεία σας πριν από μια επαναφορά
# A checkpoint whose chat is gone.
agent-files-no-chat = Κλειστή συνομιλία
# How long ago, in the picker's words.
agent-files-ago-just-now = μόλις τώρα
# How long ago, in the picker's words.
agent-files-ago-minutes = πριν από { $minutes } λ.
# How long ago, in the picker's words.
agent-files-ago-hours = πριν από { $hours } ω.
# How long ago, in the picker's words.
agent-files-ago-yesterday = χθες
# How long ago, in the picker's words.
agent-files-ago-days = πριν από { $days } ημέρες
# `files` files.
agent-files-count-files = { $files ->
        [one] { $files } αρχείο
       *[other] { $files } αρχεία
    }
# The restore dialog's title.
agent-files-restore-title-some = Επαναφορά αρχείων πριν από «{ $prompt }»;
# The restore dialog's title. Case: none.
agent-files-restore-title-none = Επαναφορά αρχείων πριν από αυτόν τον γύρο;
# The dialog's heading over the files.
agent-files-files-change-none = Καμία αλλαγή αρχείων: τα αρχεία είναι όπως ήταν.
# The dialog's heading over the files.
agent-files-files-change = { $files ->
        [one] Αλλάζει { $files } αρχείο
       *[other] Αλλάζουν { $files } αρχεία
    }
# The dialog's promise.
agent-files-backup-note = Τα τρέχοντα αρχεία σας αποθηκεύονται πρώτα ως σημείο ελέγχου, ώστε να μπορείτε να αναιρέσετε την ενέργεια.
# The commits since the checkpoint, which stay.
agent-files-commits-since = { $commits ->
        [one] Το { $commits } commit που έγινε έκτοτε παραμένει· οι αλλαγές του θα εμφανιστούν ως unstaged.
       *[other] Τα { $commits } commits που έγιναν έκτοτε παραμένουν· οι αλλαγές τους θα εμφανιστούν ως unstaged.
    }
# What a restore does to one file. Case: remove.
agent-files-undo-remove = αφαιρέθηκε
# What a restore does to one file. Case: revert.
agent-files-undo-revert = επανήλθε
# What a restore does to one file. Case: bring-back.
agent-files-undo-bring-back = επαναφέρθηκε
# The checkbox under the files.
agent-files-branch = Δημιουργία κλάδου της συνομιλίας από εδώ
# Asks the daemon again after a load failed.
agent-files-retry = Επανάληψη
# The dialog's Cancel.
agent-files-cancel = Άκυρο
# The dialog's confirm.
agent-files-restore = Επαναφορά αρχείων
# The confirm while the restore runs.
agent-files-restoring = Επαναφορά…
# The toast once it's done.
agent-files-restored = { $files ->
        [one] Έγινε επαναφορά { $files } αρχείου. Τα προηγούμενα αρχεία βρίσκονται σε ένα σημείο ελέγχου.
       *[other] Έγινε επαναφορά { $files } αρχείων. Τα προηγούμενα αρχεία βρίσκονται σε ένα σημείο ελέγχου.
    }
