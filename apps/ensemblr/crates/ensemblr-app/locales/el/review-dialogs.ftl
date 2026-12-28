## The merge and discard dialogs, and what a merge did.

# The summary's labels.
review-dialogs-checks = Έλεγχοι

# Unresolved comments.
review-dialogs-comments = Σχόλια

# Open todos.
# Same as English.
review-dialogs-todos = Todos

# What follows.
review-dialogs-after = Μετά το merge

# The branches.
review-dialogs-branch = Κλάδος

# Deleting a comment.
review-dialogs-delete-comment-title = Διαγραφή αυτού του σχολίου;

# What goes with it.
review-dialogs-delete-comment-body = Οι απαντήσεις του διαγράφονται μαζί του. Δεν μπορεί να αναιρεθεί.

# How.
review-dialogs-method = Μέθοδος

# The merge dialog's Method row on GitLab: the project's merge method, which no per-merge choice changes. $method is merge-commit, semi-linear (a merge commit, only after a rebase) or fast-forward.
review-dialogs-gitlab-method = { $method ->
    [merge-commit] Merge commit
    [semi-linear] Merge commit, με rebase πρώτα
   *[fast-forward] Fast-forward
}

# The merge dialog's squash toggle (GitLab): squash the commits into one.
review-dialogs-squash = Squash των commits

# Beside the squash toggle when the project's settings make it always squash.
review-dialogs-squash-always = Αυτό το αποθετήριο κάνει πάντα squash.

# Beside the squash toggle when the project's settings never allow a squash.
review-dialogs-squash-never = Αυτό το αποθετήριο δεν κάνει squash.

# The card's step.
review-dialogs-card-done = Η κάρτα μετακινείται στο Done.

# The override, with its warning.
review-dialogs-override = Merge ούτως ή άλλως· το GitHub μπορεί και πάλι να αρνηθεί

# Merge.
# Same as English.
review-dialogs-merge = Merge

# While it merges.
review-dialogs-merging = Merge σε εξέλιξη…

# The discard confirm while the discard runs.
review-dialogs-discarding = Απόρριψη…

# The summary is on its way.
review-dialogs-preparing = Ρωτάμε { $forge ->
    [github] το GitHub
    [gitlab] το GitLab
   *[other] την πλατφόρμα
} τι θα κάνει ένα merge…

# The discard dialog's title once it couldn't ask: the daemon is gone.
review-dialogs-discard-failed = Δεν ήταν δυνατή η απόρριψη των αλλαγών

# The discard dialog's button while it asks for the counts; keep it short.
review-dialogs-discard = Απόρριψη

# The merge dialog's title once its summary couldn't be made.
review-dialogs-merge-failed = Δεν ήταν δυνατή η προετοιμασία του merge

# The same, leading the reason under Merge… in Checks.
review-dialogs-merge-failed-line = Δεν ήταν δυνατή η προετοιμασία του merge.

# The files changed between the preview and the confirm.
review-dialogs-stale = Τα αρχεία άλλαξαν από τότε που άνοιξε αυτό. Δείτε τι κάνει τώρα η απόρριψη.

# The merge dialog's title. $number is the pull request's number.
review-dialogs-merge-title = { $forge ->
    [gitlab] Merge του MR !{ $number }
   *[other] Merge του pull request #{ $number }
}

# A merge method in the dialog: squash the commits into one.
# Same as English.
review-dialogs-method-squash = Squash

# A merge method in the dialog: a merge commit.
# Same as English.
review-dialogs-method-merge = Merge commit

# A merge method in the dialog: rebase.
# Same as English.
review-dialogs-method-rebase = Rebase

# The merge summary's Comments row when no comment is unresolved.
review-dialogs-comments-none = Κανένα ανοιχτό

# The merge summary's Comments row. $count is the number of unresolved comments.
review-dialogs-comments-count = { $count } ανοιχτά

# The merge summary's Todos row when every todo is done.
review-dialogs-todos-none = Όλα ολοκληρώθηκαν

# The merge summary's Todos row. $count is the number of open todos.
review-dialogs-todos-count = { $count } ανοιχτά

# Why a pull request can't merge: it is a draft.
review-dialogs-blocker-draft = Είναι πρόχειρο. Σημειώστε το πρώτα ως έτοιμο.

# Why a pull request can't merge: checks fail. $names is a comma-separated list of check names.
review-dialogs-blocker-checks-failing = Αποτυγχάνουν: { $names }.

# Why a pull request can't merge: checks are still running. $count is how many.
review-dialogs-blocker-checks-pending = { $count ->
    [one] { $count } έλεγχος εκτελείται ακόμη.
   *[other] { $count } έλεγχοι εκτελούνται ακόμη.
}

# Why a pull request can't merge: it conflicts with its base.
review-dialogs-blocker-conflicts = Συγκρούεται με { $forge ->
    [gitlab] τον κλάδο-στόχο του· το GitLab δεν θα κάνει merge.
    [github] τη βάση του· το GitHub δεν θα κάνει merge.
   *[other] τη βάση του· η πλατφόρμα δεν θα κάνει merge.
}

# Why a pull request can't merge: it isn't open.
review-dialogs-blocker-not-open = Δεν είναι ανοιχτό.

# A line in the merge summary: the issue the pull request closes. $url is the issue's address.
review-dialogs-closes = Κλείνει το { $url }.

# A line in the merge summary: further issues the merge also closes. $names is a comma-separated list of issue keys.
review-dialogs-closing-closes = Κλείνει επίσης: { $names }.

# A sentence in the post-merge toast: the further issues that were closed. $names is a comma-separated list of issue keys.
review-dialogs-closing-closed = Έκλεισαν επίσης: { $names }.

# The merge summary and toast: further issues that were completed or canceled already. $names is a comma-separated list.
review-dialogs-closing-already-done = Ήδη ολοκληρωμένα: { $names }.

# The merge summary and toast: further issues left open because the repository's Issue links don't take them. $names is a comma-separated list.
review-dialogs-closing-out-of-scope = Δεν περιλαμβάνονται στην επιλογή του αποθετηρίου στα { settings-pane-issues }, οπότε μένουν ανοιχτά: { $names }.

# The merge summary and toast: further issues past the limit. $limit is the limit, $names a comma-separated list.
review-dialogs-closing-over-limit = Πάνω από το όριο των { $limit } ζητημάτων, οπότε μένουν ανοιχτά: { $names }.

# The merge summary and toast: keys more than one connected account knows. $names is a comma-separated list.
review-dialogs-closing-ambiguous = Υπάρχουν σε περισσότερους από έναν συνδεδεμένους λογαριασμούς, οπότε μένουν ανοιχτά: { $names }.

# The merge summary and toast: keys or pages no connected account knows. $names is a comma-separated list.
review-dialogs-closing-not-found = Δεν βρέθηκαν σε συνδεδεμένο λογαριασμό: { $names }.

# The merge summary: further issues that couldn't be checked before the merge. $names is a comma-separated list, $reason says why.
review-dialogs-closing-unread = Δεν μπόρεσαν να ελεγχθούν, οπότε μένουν ανοιχτά: { $names }. { $reason ->
    [not-connected] Δεν αντιστοιχούν ακριβώς σε έναν συνδεδεμένο λογαριασμό.
    [sign-in] Συνδεθείτε ξανά στον λογαριασμό του συστήματος παρακολούθησης.
    [refused] Το σύστημα παρακολούθησης ζητημάτων αρνήθηκε την πρόσβαση.
    [rate-limited] Το σύστημα παρακολούθησης ζητημάτων περιορίζει τα αιτήματα.
    [unreachable] Δεν ήταν δυνατή η πρόσβαση στο σύστημα παρακολούθησης ζητημάτων.
    [rejected] Το σύστημα παρακολούθησης ζητημάτων δεν δέχτηκε την αλλαγή.
    [no-done-state] Δεν υπάρχει κατάσταση ολοκλήρωσης για να μετακινηθούν.
    [timed-out] Ο χρόνος εξαντλήθηκε.
   *[other] Το αρχείο καταγραφής του Ensemblr λέει γιατί.
}

# A sentence in the post-merge toast: further issues that couldn't be closed. $names is a comma-separated list, $reason says why.
review-dialogs-closing-failed = Δεν μπόρεσαν να κλείσουν: { $names }. { $reason ->
    [not-connected] Δεν αντιστοιχούν ακριβώς σε έναν συνδεδεμένο λογαριασμό.
    [sign-in] Συνδεθείτε ξανά στον λογαριασμό του συστήματος παρακολούθησης.
    [refused] Το σύστημα παρακολούθησης ζητημάτων αρνήθηκε την πρόσβαση.
    [rate-limited] Το σύστημα παρακολούθησης ζητημάτων περιορίζει τα αιτήματα.
    [unreachable] Δεν ήταν δυνατή η πρόσβαση στο σύστημα παρακολούθησης ζητημάτων.
    [rejected] Το σύστημα παρακολούθησης ζητημάτων δεν δέχτηκε την αλλαγή.
    [no-done-state] Δεν υπάρχει κατάσταση ολοκλήρωσης για να μετακινηθούν.
    [timed-out] Ο χρόνος εξαντλήθηκε.
   *[other] Το αρχείο καταγραφής του Ensemblr λέει γιατί.
}

# The merge summary and toast: how many further issues past the named ones stay open. $count is the number.
review-dialogs-closing-unnamed = { $count ->
    [one] { $count } ακόμη ζήτημα μένει ανοιχτό.
   *[other] { $count } ακόμη ζητήματα μένουν ανοιχτά.
}

# The merge summary on the local base branch: it will be fast-forwarded. $base is the branch name.
review-dialogs-base-fast-forward = Ο τοπικός { $base } θα προχωρήσει με fast-forward.

# The merge summary on the local base branch: already up to date. $base is the branch name.
review-dialogs-base-up-to-date = Ο τοπικός { $base } είναι ήδη ενημερωμένος.

# The merge summary on the local base branch: it has its own commits. $base is the branch name.
review-dialogs-base-diverged = Ο τοπικός { $base } έχει δικά του commits· μένει ως έχει.

# The merge summary on the local base branch: checked out in another worktree. $base is the branch name.
review-dialogs-base-checked-out-elsewhere = Ο τοπικός { $base } είναι checked out σε άλλο worktree· μένει ως έχει.

# The merge summary on the local base branch: the setting is off. $base is the branch name.
review-dialogs-base-disabled = Ο τοπικός { $base } μένει ως έχει (Ρυθμίσεις).

# The merge summary on the local base branch: it has no upstream. $base is the branch name.
review-dialogs-base-no-upstream = Ο τοπικός { $base } δεν έχει upstream να ακολουθήσει.

# The merge summary on the local base branch: not known until the merge. $base is the branch name.
review-dialogs-base-unknown = Αν ο τοπικός { $base } μπορεί να ακολουθήσει, θα φανεί μετά το merge.

# The merge dialog's line, and a toast sentence: the Workspace is archived.
review-dialogs-archive-yes = Ο χώρος εργασίας αρχειοθετείται.

# The merge dialog's line: the Workspace stays open.
review-dialogs-archive-no = Ο χώρος εργασίας μένει ανοιχτός.

# A toast: the pull request joined the merge queue. $number is its number.
review-dialogs-merged-queued = { $forge ->
    [gitlab] Το αίτημα συγχώνευσης !{ $number } μπήκε στο merge train. Τα υπόλοιπα ακολουθούν μόλις γίνει το merge.
   *[other] Το pull request #{ $number } μπήκε στην ουρά merge. Τα υπόλοιπα ακολουθούν μόλις γίνει το merge.
}

# The first sentence of the toast after a merge. $number is the pull request's number. Later sentences are appended after a space.
review-dialogs-merged = { $forge ->
    [gitlab] Έγινε merge του !{ $number }.
   *[other] Έγινε merge του #{ $number }.
}

# A sentence in the post-merge toast: the linked issue was closed.
review-dialogs-issue-closed = Το ζήτημά του έκλεισε.

# A sentence in the post-merge toast: the linked issue was already done.
review-dialogs-issue-already-done = Το ζήτημά του ήταν ήδη ολοκληρωμένο.

# A sentence in the post-merge toast: the issue stayed open, with no reason on record (an old merge).
review-dialogs-issue-deferred = Το ζήτημά του έμεινε ανοιχτό.

# A sentence in the post-merge toast: the Linear issue stayed open because its account isn't connected.
review-dialogs-issue-unconnected-linear = Το ζήτημά του στο Linear έμεινε ανοιχτό: δεν έχει συνδεθεί λογαριασμός Linear για αυτό.

# A sentence in the post-merge toast: the Kaneo issue stayed open because no account, or more than one, matches it.
review-dialogs-issue-unconnected-kaneo = Το ζήτημά του στο Kaneo έμεινε ανοιχτό: δεν αντιστοιχεί ακριβώς σε έναν συνδεδεμένο λογαριασμό Kaneo.

# A sentence in the post-merge toast: the issue couldn't be closed.
review-dialogs-issue-failed = Το ζήτημά του δεν μπόρεσε να κλείσει· το αρχείο καταγραφής του Ensemblr λέει γιατί.

# A sentence in the post-merge toast: the local base was fast-forwarded.
review-dialogs-local-base-fast-forwarded = Η τοπική βάση προχώρησε με fast-forward.

# A sentence in the post-merge toast: the local base has its own commits.
review-dialogs-local-base-diverged = Η τοπική βάση έχει δικά της commits, γι' αυτό έμεινε ως έχει.

# A sentence in the post-merge toast: the base's checkout has changes.
review-dialogs-local-base-blocked = Η τοπική βάση δεν μπόρεσε να προχωρήσει με fast-forward: το checkout της έχει αλλαγές.

# A sentence in the post-merge toast: the base is checked out elsewhere.
review-dialogs-local-base-elsewhere = Η τοπική βάση είναι checked out αλλού, γι' αυτό έμεινε ως έχει.

# A sentence in the post-merge toast: the base couldn't be updated.
review-dialogs-local-base-unavailable = Η τοπική βάση δεν μπόρεσε να ενημερωθεί· το αρχείο καταγραφής του Ensemblr λέει γιατί.

# A sentence in the post-merge toast: the base has no upstream.
review-dialogs-local-base-no-upstream = Η τοπική βάση δεν έχει upstream να ακολουθήσει.

# The discard dialog's title for every uncommitted change.
review-dialogs-discard-title-all = Απόρριψη όλων των αλλαγών χωρίς commit;

# The discard dialog's title for one file. $file is its path.
review-dialogs-discard-title-file = Απόρριψη των αλλαγών στο { $file };

# The discard dialog's body when there is nothing to discard.
review-dialogs-discard-body-nothing = Δεν υπάρχει τίποτα προς απόρριψη.

# The discard dialog's body: tracked files go back to the last commit. $count is how many.
review-dialogs-discard-body-tracked = { $count ->
    [one] Επαναφέρει { $count } αρχείο
   *[other] Επαναφέρει { $count } αρχεία
} στο τελευταίο commit. Δεν μπορεί να αναιρεθεί.

# The discard dialog's body: untracked files are deleted. $count is how many.
review-dialogs-discard-body-untracked = { $count ->
    [one] Διαγράφει { $count } αρχείο
   *[other] Διαγράφει { $count } αρχεία
}, που δεν παρακολουθεί το git. Δεν μπορεί να αναιρεθεί.

# The discard dialog's body: tracked files revert, untracked ones are deleted. $tracked and $untracked are the counts.
review-dialogs-discard-body-both = { $tracked ->
    [one] Επαναφέρει { $tracked } αρχείο
   *[other] Επαναφέρει { $tracked } αρχεία
} στο τελευταίο commit και { $untracked ->
    [one] διαγράφει { $untracked } αρχείο
   *[other] διαγράφει { $untracked } αρχεία
}, που δεν παρακολουθεί το git. Δεν μπορεί να αναιρεθεί.

# The agents that work in the Workspace while a discard is asked. $count is how many.
review-dialogs-running = { $count ->
    [one] Ένας πράκτορας δουλεύει σε αυτόν τον χώρο εργασίας και μπορεί να γράψει ξανά.
   *[other] { $count } πράκτορες δουλεύουν σε αυτόν τον χώρο εργασίας και μπορεί να γράψουν ξανά.
}

# The discard dialog's confirm button. $count is the number of files.
review-dialogs-discard-button = { $count ->
    [one] Απόρριψη { $count } αρχείου
   *[other] Απόρριψη { $count } αρχείων
}
