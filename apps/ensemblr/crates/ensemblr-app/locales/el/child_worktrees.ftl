## Child worktrees' words (phase 21, ADR 0205, 0206, 0208): what the mark in.

# A button's label: throws the child away, keeping a snapshot.
child-worktrees-discard = Απόρριψη

# A row menu's item: merges the row's worktree back into the root.
child-worktrees-row-merge = Επιστροφή με merge

# A row menu's item: throws the row's worktree away, after asking.
child-worktrees-row-discard = Απόρριψη worktree…

# A row menu's item: a terminal in the row's worktree.
child-worktrees-row-terminal = Άνοιγμα τερματικού εδώ

# A row menu's item: shows the row's worktree folder.
child-worktrees-row-reveal = Εμφάνιση φακέλου

# Why a row menu's terminal can't open: the daemon hasn't said where the
# worktree is.
child-worktrees-no-folder = Ο φάκελος αυτού του worktree δεν είναι ακόμη γνωστός

# Why a row menu's Reveal can't run: the folder is on another computer.
child-worktrees-folder-elsewhere = Ο φάκελος αυτού του worktree βρίσκεται σε άλλον υπολογιστή

# A mark's tooltip, its state line: the child that is cut and idle.
child-worktrees-mark-idle = Τίποτα δεν εκτελείται εδώ και τίποτα δεν προηγείται του βασικού

# A mark's state line: a Session works in the child.
child-worktrees-mark-working = Ένας πράκτορας εργάζεται εδώ

# A mark's state line: commits wait to merge, nothing runs.
child-worktrees-mark-ready = Έτοιμο για merge

# A mark's state line: the last merge back was refused for conflicts.
child-worktrees-mark-conflicts = Η τελευταία επιστροφή με merge είχε συγκρούσεις

# A mark's state line: merged back into the root.
child-worktrees-mark-merged = Έγινε merge στο βασικό

# A mark's state line: discarded.
child-worktrees-mark-discarded = Απορρίφθηκε

# The confirm before a discard: what happens to the work.
child-worktrees-discard-body = Οι συνεδρίες του κλείνουν και το worktree του αφαιρείται. Η εργασία παραμένει στο git ως αναφορά στιγμιότυπου. Τα αρχεία που αγνοεί το git δεν περιλαμβάνονται και διαγράφονται.

# The new chat's dialog: its title.
child-worktrees-new-chat-title = Νέα συνομιλία σε θυγατρικό worktree

# The new chat's dialog: its name field's note.
child-worktrees-new-chat-note = Το όνομα του worktree. Ο κλάδος του δημιουργείται από το τρέχον commit του βασικού.

# The new chat's dialog: its button.
child-worktrees-new-chat-ok = Δημιουργία και συνομιλία

# The merge picker's title.
child-worktrees-merge-title = Merge ενός worktree

# The discard picker's title.
child-worktrees-discard-pick-title = Απόρριψη ενός worktree

# The terminal picker's title.
child-worktrees-terminal-pick-title = Άνοιγμα τερματικού σε worktree

# The reveal picker's title.
child-worktrees-reveal-pick-title = Εμφάνιση του φακέλου ενός worktree

# The pickers' note when the Workspace has no live child.
child-worktrees-no-children = Αυτός ο χώρος εργασίας δεν έχει θυγατρικά worktrees.

# The worktree picker's tooltip, on All files and Changes.
child-worktrees-picker-tip = Επιλέξτε το worktree του οποίου τα αρχεία και οι αλλαγές θα εμφανίζονται

# The worktree picker's entry and label for the root worktree.
child-worktrees-picker-root = Βασικό

# The confirm before a discard: its title. $name is the Child worktree's name.
child-worktrees-discard-title = Απόρριψη του { $name };

# The confirm before a Merge Back: its title. $name is the Child worktree's name.
child-worktrees-merge-confirm-title = Επιστροφή του { $name } με merge;

# The confirm before a Merge Back: what is deleted and what stays.
child-worktrees-merge-confirm-body = Μετά το merge, το Ensemblr αφαιρεί το θυγατρικό worktree. Τα αρχεία που αγνοεί το git εκεί, όπως το .env, διαγράφονται. Ο χώρος εργασίας κρατά το .context.

# A mark's drift, one part: commits the child is ahead of the root. Parts are joined with ' · '.
child-worktrees-drift-ahead = { $count } μπροστά

# A mark's drift, one part: commits the child is behind the root.
child-worktrees-drift-behind = { $count } πίσω

# A mark's drift when the child and the root are level.
child-worktrees-drift-level = Στο ίδιο σημείο με το βασικό

# A mark's uncommitted files. $count is how many.
child-worktrees-uncommitted = { $count ->
    [one] { $count } αρχείο χωρίς commit
   *[other] { $count } αρχεία χωρίς commit
}

# The line after a refusal's file list when it was cut. $count is how many files the list leaves out.
child-worktrees-more-line = και ακόμη { $count }

# Why merging back was refused: git is too old.
child-worktrees-refusal-git-too-old = Η επιστροφή με merge απαιτεί git 2.38 ή νεότερο, και το git αυτού του υπολογιστή είναι παλαιότερο.

# Why merging back was refused: the root worktree has no branch checked out.
child-worktrees-refusal-root-detached = Το βασικό worktree δεν βρίσκεται σε κλάδο. Κάντε checkout σε έναν κλάδο εκεί και μετά merge.

# Why merging back was refused: agents still work in the child. $count is how many.
child-worktrees-refusal-child-busy = { $count ->
    [one] Ένας πράκτορας εργάζεται ακόμη σε αυτό το worktree. Διακόψτε τον και μετά κάντε merge.
   *[other] { $count } πράκτορες εργάζονται ακόμη σε αυτό το worktree. Διακόψτε τους και μετά κάντε merge.
}

# Why merging back was refused: the child has uncommitted changes. A file list follows.
child-worktrees-refusal-child-dirty = Αυτό το worktree έχει αλλαγές χωρίς commit. Κάντε commit ή απορρίψτε τις και μετά merge.

# Why merging back was refused: the child has no new commits.
child-worktrees-refusal-nothing-to-merge = Δεν υπάρχει τίποτα για merge: αυτό το worktree δεν έχει commits που λείπουν από το βασικό.

# Why merging back was refused: it would conflict. A file list follows.
child-worktrees-refusal-conflicts = Το merge θα είχε συγκρούσεις, γι' αυτό δεν άλλαξε τίποτα. Αυτά τα αρχεία διαφέρουν και στις δύο πλευρές.

# Why merging back was refused: the root worktree has uncommitted changes. A file list follows.
child-worktrees-refusal-root-dirty = Το βασικό worktree έχει αλλαγές χωρίς commit. Κάντε commit ή απορρίψτε τις και μετά merge.

# Why merging back was refused: the child is already merged or discarded.
child-worktrees-refusal-not-live = Αυτό το worktree έχει ήδη γίνει merge ή έχει απορριφθεί.

# What a cut says when the root's uncommitted files stayed behind. $count is how many.
child-worktrees-cut-without = { $count ->
    [one] Δημιουργήθηκε από το τελευταίο commit. { $count } αρχείο χωρίς commit έμεινε στο βασικό.
   *[other] Δημιουργήθηκε από το τελευταίο commit. { $count } αρχεία χωρίς commit έμειναν στο βασικό.
}

# A toast: the worktree couldn't be cut. $message is the daemon's reason.
child-worktrees-failure-cut-refused = Δεν ήταν δυνατή η δημιουργία του worktree: { $message }

# A toast: the worktree no longer exists.
child-worktrees-failure-not-found = Αυτό το worktree δεν υπάρχει πια.
