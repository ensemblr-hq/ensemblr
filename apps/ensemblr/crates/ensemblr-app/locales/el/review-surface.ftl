## The code surface's words: its toolbar, its notices, a gap's buttons.

# The toolbar's toggles.
review-surface-unified = Ενοποιημένη

# Side by side.
review-surface-split = Δίπλα-δίπλα

# Why split is off.
review-surface-split-narrow = Η προβολή δίπλα-δίπλα χρειάζεται πλάτος 900 px. Μεγαλώστε το παράθυρο ή κλείστε ένα πάνελ.

# The wrap toggle's tooltip: long lines wrap.
review-surface-wrap = Αναδίπλωση μεγάλων γραμμών

# The hidden characters toggle's tooltip.
review-surface-hidden = Εμφάνιση κρυφών χαρακτήρων

# The whole file toggle's tooltip: the whole file around the changes.
review-surface-whole = Εμφάνιση ολόκληρου του αρχείου

# The file is viewed.
review-surface-viewed = Προβλήθηκε

# The menu that holds wrap, hidden characters and whole file on a narrow
# surface.
review-surface-view = Προβολή

# Its items, in Title Case as menu items are.
review-surface-menu-wrap = Αναδίπλωση γραμμών

# Hidden characters, in the View menu.
review-surface-menu-hidden = Εμφάνιση κρυφών χαρακτήρων

# The whole file, in the View menu.
review-surface-menu-whole = Εμφάνιση ολόκληρου του αρχείου

# A Markdown file's source.
review-surface-source = Πηγή

# A Markdown file's preview.
review-surface-preview = Προεπισκόπηση

# A file outside the worktree: read-only.
review-surface-outside = Εκτός χώρου εργασίας

# A gap's buttons.
# Same as English.
review-surface-gap-up = ↑ 20

# From its bottom.
# Same as English.
review-surface-gap-down = ↓ 20

# The document is on its way.
review-surface-loading = Άνοιγμα…

# Nothing changed in it.
review-surface-no-diff = Δεν υπάρχουν αλλαγές σε αυτό το αρχείο.

# A picture whose file couldn't be read from its Machine.
review-surface-picture-unfetched = Δεν ήταν δυνατή η φόρτωση αυτής της εικόνας.

# An empty file.
review-surface-empty-file = Αυτό το αρχείο είναι κενό.

# The composer.
review-surface-composer-placeholder = Αφήστε ένα σχόλιο

# Its send button.
review-surface-post = Σχόλιο

# Its cancel button.
review-surface-cancel = Άκυρο

# While it sends.
review-surface-posting = Δημοσίευση…

# A comment on the whole file.
review-surface-on-file = Σε αυτό το αρχείο

# A thread's actions.
review-surface-resolve = Επίλυση

# Open it again.
review-surface-reopen = Επανάνοιγμα

# Answer it.
review-surface-reply = Απάντηση

# The reply field, empty.
review-surface-reply-placeholder = Γράψτε μια απάντηση…

# To the chat.
review-surface-to-chat = Προσθήκη στη συνομιλία

# The file's diff, from a thread.
review-surface-open-diff = Άνοιγμα diff

# Gone.
review-surface-delete = Διαγραφή

# A thread's action: open it on its forge. $forge is github, gitlab or other.
review-surface-on-forge = Άνοιγμα { $forge ->
    [github] στο GitHub
    [gitlab] στο GitLab
   *[other] στην πλατφόρμα
}

# The row menu's copy items.
review-surface-copy-line = Αντιγραφή γραμμής

# The whole hunk.
review-surface-copy-hunk = Αντιγραφή hunk

# A comment on the line.
review-surface-comment-here = Σχόλιο στη γραμμή

# Its one action.
review-surface-ask-agent = Ζητήστε από τον πράκτορα να το επιλύσει

# A dialog that couldn't load: asks again.
review-surface-try-again = Δοκιμή ξανά

# A notice: a side is over the display limit. $lines is the side's line count, already formatted with separators.
review-surface-truncated = Εμφανίζονται οι πρώτες 20.000 από { $lines } γραμμές· τα υπόλοιπα είναι πολύ μεγάλα για να εμφανιστούν εδώ.

# A binary file's line. $old and $new are the sizes before and after, such as 14.2 KB.
review-surface-binary-changed = Δυαδικό αρχείο: { $old } πριν, { $new } μετά.

# A binary file's line when it is new. $size is its size.
review-surface-binary-added = Δυαδικό αρχείο, { $size }.

# A binary file's line when it was deleted. $size is its former size.
review-surface-binary-deleted = Δυαδικό αρχείο, { $size }, διαγράφηκε.

# A binary file's line with no sizes.
review-surface-binary = Δυαδικό αρχείο.

# A gap's button when one line is hidden.
review-surface-gap-all-one = Εμφάνιση 1 κρυμμένης γραμμής

# A gap's button for all of its hidden lines. $lines is the count, formatted with separators.
review-surface-gap-all = Εμφάνιση { $lines } κρυμμένων γραμμών

# The reply dialog's title when the user answers their own comment.
review-surface-reply-to-you = Απάντηση στο σχόλιό σας

# The reply dialog's title. $author is whoever wrote the comment, such as @mkovacs.
review-surface-reply-to = Απάντηση στον { $author }

# A resolved thread, collapsed. $by is who resolved it.
review-surface-resolved-by = Επιλύθηκε από { $by }

# The conflict view's line during a merge or rebase, with the sides next to each other.
review-surface-conflict-in-progress-split = Μη συγχωνευμένο: το δικό μας αριστερά, το δικό τους δεξιά.

# The conflict view's line during a merge or rebase, with one side above the other.
review-surface-conflict-in-progress = Μη συγχωνευμένο: πρώτα το δικό μας, μετά το δικό τους.

# The conflict view's line for a branch that would conflict with its base, sides next to each other.
review-surface-conflict-against-base-split = Θα συγκρουόταν με τη βάση: αυτός ο κλάδος αριστερά, η βάση δεξιά.

# The conflict view's line for a branch that would conflict with its base, one side above the other.
review-surface-conflict-against-base = Θα συγκρουόταν με τη βάση: πρώτα αυτός ο κλάδος, μετά η βάση.
