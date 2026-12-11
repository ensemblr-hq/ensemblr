## What a review action says once it is done, in a quiet toast; a refusal.

# The Session was busy and the Workspace holds follow-ups back.
review-said-refused-while-busy = Der Agent ist beschäftigt, und dieser Workspace hält Folgeanfragen zurück, bis sein Turn endet.

# Nothing was unresolved to attach.
review-said-nothing-to-attach = Es gibt nichts Offenes anzuhängen.

# Nothing conflicts, so there was nothing to resolve.
review-said-nothing-conflicts = Keine Konflikte.

# A toast: the branch was pushed and its upstream set.
review-said-pushed-with-upstream = Branch gepusht und Upstream gesetzt.

# A toast: the branch was pushed.
review-said-pushed = Branch gepusht.

# A toast: the agent was asked to commit and push.
review-said-asked-commit-and-push = Den Agenten gebeten, zu committen und zu pushen.

# A toast: the agent was asked to open a draft pull request.
review-said-asked-create-draft-pr = { $forge ->
    [gitlab] Den Agenten gebeten, einen Merge-Request-Entwurf zu öffnen.
   *[other] Den Agenten gebeten, einen PR-Entwurf zu öffnen.
}

# A toast: the agent was asked to open the pull request.
review-said-asked-create-pr = { $forge ->
    [gitlab] Den Agenten gebeten, den Merge-Request zu öffnen.
   *[other] Den Agenten gebeten, den Pull Request zu öffnen.
}

# A toast: the agent was asked to update the pull request.
review-said-asked-update-pr = { $forge ->
    [gitlab] Den Agenten gebeten, den Merge-Request zu aktualisieren.
   *[other] Den Agenten gebeten, den Pull Request zu aktualisieren.
}

# A toast: the agent was asked to resolve the conflicts.
review-said-asked-resolve-conflicts = Den Agenten gebeten, die Konflikte zu lösen.

# A toast: the agent was asked to fix the failing checks.
review-said-asked-fix-errors = Den Agenten gebeten, die fehlgeschlagenen Checks zu beheben.

# A toast: a review of the changes was started.
review-said-asked-review = Review der Änderungen gestartet.

# A toast: Add all to chat took ten threads. $of is how many were unresolved.
review-said-capped = Die ersten 10 von { $of } offenen Threads angehängt.

# A toast: a discard found nothing to discard.
review-said-discarded-nothing = Es gab nichts zu verwerfen.

# A toast: tracked files were reverted. $count is how many.
review-said-discarded-reverted = { $count ->
    [one] { $count } Datei zurückgesetzt
   *[other] { $count } Dateien zurückgesetzt
}.

# A toast: untracked files were deleted. $count is how many.
review-said-discarded-deleted = { $count ->
    [one] { $count } Datei gelöscht
   *[other] { $count } Dateien gelöscht
}.

# A toast: some files were reverted and others deleted. $tracked and $untracked are the counts.
review-said-discarded-both = { $tracked ->
    [one] { $tracked } Datei zurückgesetzt
   *[other] { $tracked } Dateien zurückgesetzt
} und { $untracked ->
    [one] { $untracked } Datei gelöscht
   *[other] { $untracked } Dateien gelöscht
}.
