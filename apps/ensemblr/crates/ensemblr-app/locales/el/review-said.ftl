## What a review action says once it is done, in a quiet toast; a refusal.

# The Session was busy and the Workspace holds follow-ups back.
review-said-refused-while-busy = Ο πράκτορας είναι απασχολημένος και ο χώρος εργασίας κρατά τα επόμενα μηνύματα μέχρι να τελειώσει η σειρά του.

# Nothing was unresolved to attach.
review-said-nothing-to-attach = Δεν υπάρχει ανοιχτό νήμα για επισύναψη.

# Nothing conflicts, so there was nothing to resolve.
review-said-nothing-conflicts = Δεν υπάρχουν συγκρούσεις.

# A toast: the branch was pushed and its upstream set.
review-said-pushed-with-upstream = Έγινε push του κλάδου και ορίστηκε το upstream του.

# A toast: the branch was pushed.
review-said-pushed = Έγινε push του κλάδου.

# A toast: the agent was asked to commit and push.
review-said-asked-commit-and-push = Ζητήθηκε από τον πράκτορα να κάνει commit και push.

# A toast: the agent was asked to open a draft pull request.
review-said-asked-create-draft-pr = { $forge ->
    [gitlab] Ζητήθηκε από τον πράκτορα να ανοίξει πρόχειρο αίτημα συγχώνευσης.
   *[other] Ζητήθηκε από τον πράκτορα να ανοίξει πρόχειρο pull request.
}

# A toast: the agent was asked to open the pull request.
review-said-asked-create-pr = { $forge ->
    [gitlab] Ζητήθηκε από τον πράκτορα να ανοίξει το αίτημα συγχώνευσης.
   *[other] Ζητήθηκε από τον πράκτορα να ανοίξει το pull request.
}

# A toast: the agent was asked to update the pull request.
review-said-asked-update-pr = { $forge ->
    [gitlab] Ζητήθηκε από τον πράκτορα να ενημερώσει το αίτημα συγχώνευσης.
   *[other] Ζητήθηκε από τον πράκτορα να ενημερώσει το pull request.
}

# A toast: the agent was asked to resolve the conflicts.
review-said-asked-resolve-conflicts = Ζητήθηκε από τον πράκτορα να επιλύσει τις συγκρούσεις.

# A toast: the agent was asked to fix the failing checks.
review-said-asked-fix-errors = Ζητήθηκε από τον πράκτορα να διορθώσει τους ελέγχους που αποτυγχάνουν.

# A toast: a review of the changes was started.
review-said-asked-review = Ξεκίνησε αξιολόγηση των αλλαγών.

# A toast: Add all to chat took ten threads. $of is how many were unresolved.
review-said-capped = Επισυνάφθηκαν τα πρώτα 10 από { $of } ανοιχτά νήματα.

# A toast: a discard found nothing to discard.
review-said-discarded-nothing = Δεν υπήρχε τίποτα προς απόρριψη.

# A toast: tracked files were reverted. $count is how many.
review-said-discarded-reverted = { $count ->
    [one] Επαναφέρθηκε { $count } αρχείο
   *[other] Επαναφέρθηκαν { $count } αρχεία
}.

# A toast: untracked files were deleted. $count is how many.
review-said-discarded-deleted = { $count ->
    [one] Διαγράφηκε { $count } αρχείο
   *[other] Διαγράφηκαν { $count } αρχεία
}.

# A toast: some files were reverted and others deleted. $tracked and $untracked are the counts.
review-said-discarded-both = { $tracked ->
    [one] Επαναφέρθηκε { $tracked } αρχείο
   *[other] Επαναφέρθηκαν { $tracked } αρχεία
} και { $untracked ->
    [one] διαγράφηκε { $untracked } αρχείο
   *[other] διαγράφηκαν { $untracked } αρχεία
}.
