## The merge and discard dialogs, and what a merge did.

# The summary's labels.
# Same as English.
review-dialogs-checks = Checks

# Unresolved comments.
review-dialogs-comments = Kommentare

# Open todos.
review-dialogs-todos = Aufgaben

# What follows.
review-dialogs-after = Nach dem Mergen

# The branches.
# Same as English.
review-dialogs-branch = Branch

# Deleting a comment.
review-dialogs-delete-comment-title = Diesen Kommentar löschen?

# What goes with it.
review-dialogs-delete-comment-body = Seine Antworten werden mitgelöscht. Das lässt sich nicht rückgängig machen.

# How.
review-dialogs-method = Methode
# The merge dialog's Method row on GitLab: the project's merge method, which no per-merge choice changes. $method is merge-commit, semi-linear (a merge commit, only after a rebase) or fast-forward.
review-dialogs-gitlab-method = { $method ->
    [merge-commit] Merge-Commit
    [semi-linear] Merge-Commit, zuvor rebased
   *[fast-forward] Fast-Forward
}
# The merge dialog's squash toggle (GitLab): squash the commits into one.
review-dialogs-squash = Commits zusammenfassen (Squash)
# Beside the squash toggle when the project's settings make it always squash.
review-dialogs-squash-always = Dieses Repository fasst Commits immer zusammen.
# Beside the squash toggle when the project's settings never allow a squash.
review-dialogs-squash-never = Dieses Repository fasst keine Commits zusammen.

# The card's step.
review-dialogs-card-done = Die Karte wechselt zu „Erledigt“.

# The override, with its warning.
review-dialogs-override = Trotzdem mergen; GitHub lehnt womöglich ab

# Merge.
review-dialogs-merge = Mergen

# While it merges.
review-dialogs-merging = Mergt…

# The discard confirm while the discard runs.
review-dialogs-discarding = Verwirft…

# The summary is on its way.
review-dialogs-preparing = Merge-Vorschau wird { $forge ->
    [github] von GitHub
    [gitlab] von GitLab
   *[other] von der Forge
} abgerufen…

# The discard dialog's title once it couldn't ask: the daemon is gone.
review-dialogs-discard-failed = Änderungen ließen sich nicht verwerfen

# The discard dialog's button while it asks for the counts; keep it short.
review-dialogs-discard = Verwerfen

# The merge dialog's title once its summary couldn't be made.
review-dialogs-merge-failed = Merge ließ sich nicht vorbereiten

# The same, leading the reason under Merge… in Checks.
review-dialogs-merge-failed-line = Merge ließ sich nicht vorbereiten.

# The files changed between the preview and the confirm.
review-dialogs-stale = Die Dateien haben sich seit dem Öffnen geändert. So wirkt das Verwerfen jetzt.

# The merge dialog's title. $number is the pull request's number.
review-dialogs-merge-title = { $forge ->
    [gitlab] MR !{ $number } mergen
   *[other] Pull Request #{ $number } mergen
}

# A merge method in the dialog: squash the commits into one.
# Same as English.
review-dialogs-method-squash = Squash

# A merge method in the dialog: a merge commit.
review-dialogs-method-merge = Merge-Commit

# A merge method in the dialog: rebase.
# Same as English.
review-dialogs-method-rebase = Rebase

# The merge summary's Comments row when no comment is unresolved.
review-dialogs-comments-none = Alle gelöst

# The merge summary's Comments row. $count is the number of unresolved comments.
review-dialogs-comments-count = { $count } ungelöst

# The merge summary's Todos row when every todo is done.
review-dialogs-todos-none = Alle erledigt

# The merge summary's Todos row. $count is the number of open todos.
review-dialogs-todos-count = { $count } offen

# Why a pull request can't merge: it is a draft.
review-dialogs-blocker-draft = Markieren Sie den Entwurf zuerst als bereit.

# Why a pull request can't merge: checks fail. $names is a comma-separated list of check names.
review-dialogs-blocker-checks-failing = Fehlgeschlagen: { $names }.

# Why a pull request can't merge: checks are still running. $count is how many.
review-dialogs-blocker-checks-pending = { $count ->
    [one] { $count } Check läuft noch.
   *[other] { $count } Checks laufen noch.
}

# Why a pull request can't merge: it conflicts with its base.
review-dialogs-blocker-conflicts = { $forge ->
    [gitlab] Er hat Konflikte mit seinem Ziel-Branch; GitLab mergt ihn nicht.
    [github] Er hat Konflikte mit seiner Basis; GitHub mergt ihn nicht.
   *[other] Er hat Konflikte mit seiner Basis; die Forge mergt ihn nicht.
}

# Why a pull request can't merge: it isn't open.
review-dialogs-blocker-not-open = Er ist nicht offen.

# A line in the merge summary: the issue the pull request closes. $url is the issue's address.
review-dialogs-closes = Schließt { $url }.

# A line in the merge summary: further issues the merge also closes. $names is a comma-separated list of issue keys.
review-dialogs-closing-closes = Schließt außerdem { $names }.

# A sentence in the post-merge toast: the further issues that were closed. $names is a comma-separated list of issue keys.
review-dialogs-closing-closed = Außerdem geschlossen: { $names }.

# The merge summary and toast: further issues that were completed or canceled already. $names is a comma-separated list.
review-dialogs-closing-already-done = Bereits erledigt: { $names }.

# The merge summary and toast: further issues left open because the repository's Issue links don't take them. $names is a comma-separated list.
review-dialogs-closing-out-of-scope = Nicht in der Auswahl dieses Repositorys unter { settings-pane-issues }, daher offen gelassen: { $names }.

# The merge summary and toast: further issues past the limit. $limit is the limit, $names a comma-separated list.
review-dialogs-closing-over-limit = Über dem Limit von { $limit } Issues, daher offen gelassen: { $names }.

# The merge summary and toast: keys more than one connected account knows. $names is a comma-separated list.
review-dialogs-closing-ambiguous = In mehr als einem verbundenen Konto vorhanden, daher offen gelassen: { $names }.

# The merge summary and toast: keys or pages no connected account knows. $names is a comma-separated list.
review-dialogs-closing-not-found = In keinem verbundenen Konto gefunden: { $names }.

# The merge summary: further issues that couldn't be checked before the merge. $names is a comma-separated list, $reason says why.
review-dialogs-closing-unread = Ließ sich nicht prüfen, daher offen gelassen: { $names }. { $reason ->
    [not-connected] Sie passen nicht zu genau einem verbundenen Konto.
    [sign-in] Melden Sie sich beim Konto des Trackers erneut an.
    [refused] Der Issue-Tracker hat den Zugriff verweigert.
    [rate-limited] Der Issue-Tracker begrenzt Anfragen.
    [unreachable] Der Issue-Tracker war nicht erreichbar.
    [rejected] Der Issue-Tracker hat die Änderung nicht angenommen.
    [no-done-state] Es gibt keinen Erledigt-Status, in den sie verschoben werden können.
    [timed-out] Die Zeit dafür war abgelaufen.
   *[other] Das Log von Ensemblr nennt den Grund.
}

# A sentence in the post-merge toast: further issues that couldn't be closed. $names is a comma-separated list, $reason says why.
review-dialogs-closing-failed = Ließ sich nicht schließen: { $names }. { $reason ->
    [not-connected] Sie passen nicht zu genau einem verbundenen Konto.
    [sign-in] Melden Sie sich beim Konto des Trackers erneut an.
    [refused] Der Issue-Tracker hat den Zugriff verweigert.
    [rate-limited] Der Issue-Tracker begrenzt Anfragen.
    [unreachable] Der Issue-Tracker war nicht erreichbar.
    [rejected] Der Issue-Tracker hat die Änderung nicht angenommen.
    [no-done-state] Es gibt keinen Erledigt-Status, in den sie verschoben werden können.
    [timed-out] Die Zeit dafür war abgelaufen.
   *[other] Das Log von Ensemblr nennt den Grund.
}

# The merge summary and toast: how many further issues past the named ones stay open. $count is the number.
review-dialogs-closing-unnamed = { $count ->
    [one] { $count } weiteres Issue bleibt offen.
   *[other] { $count } weitere Issues bleiben offen.
}

# The merge summary on the local base branch: it will be fast-forwarded. $base is the branch name.
review-dialogs-base-fast-forward = Lokaler { $base } wird vorgespult.

# The merge summary on the local base branch: already up to date. $base is the branch name.
review-dialogs-base-up-to-date = Lokaler { $base } ist schon aktuell.

# The merge summary on the local base branch: it has its own commits. $base is the branch name.
review-dialogs-base-diverged = Lokaler { $base } hat eigene Commits; er bleibt unberührt.

# The merge summary on the local base branch: checked out in another worktree. $base is the branch name.
review-dialogs-base-checked-out-elsewhere = Lokaler { $base } ist in einem anderen Worktree ausgecheckt; er bleibt unberührt.

# The merge summary on the local base branch: the setting is off. $base is the branch name.
review-dialogs-base-disabled = Lokaler { $base } bleibt, wie er ist (Einstellungen).

# The merge summary on the local base branch: it has no upstream. $base is the branch name.
review-dialogs-base-no-upstream = Lokaler { $base } hat keinen Upstream zum Nachziehen.

# The merge summary on the local base branch: not known until the merge. $base is the branch name.
review-dialogs-base-unknown = Ob lokaler { $base } nachziehen kann, zeigt sich nach dem Merge.

# The merge dialog's line, and a toast sentence: the Workspace is archived.
review-dialogs-archive-yes = Der Workspace wird archiviert.

# The merge dialog's line: the Workspace stays open.
review-dialogs-archive-no = Der Workspace bleibt offen.

# A toast: the pull request joined the merge queue. $number is its number.
review-dialogs-merged-queued = { $forge ->
    [gitlab] Merge-Request !{ $number } ist dem Merge-Train beigetreten. Der Rest folgt nach dem Merge.
   *[other] Pull Request #{ $number } ist in die Merge-Warteschlange gekommen. Der Rest folgt nach dem Merge.
}

# The first sentence of the toast after a merge. $number is the pull request's number. Later sentences are appended after a space.
review-dialogs-merged = { $forge ->
    [gitlab] !{ $number } gemergt.
   *[other] #{ $number } gemergt.
}

# A sentence in the post-merge toast: the linked issue was closed.
review-dialogs-issue-closed = Das Issue ist geschlossen.

# A sentence in the post-merge toast: the linked issue was already done.
review-dialogs-issue-already-done = Das Issue war schon erledigt.

# A sentence in the post-merge toast: the issue stayed open, with no reason on record (an old merge).
review-dialogs-issue-deferred = Das Issue blieb offen.

# A sentence in the post-merge toast: the Linear issue stayed open because its account isn't connected.
review-dialogs-issue-unconnected-linear = Das Linear-Issue blieb offen: Dafür ist kein Linear-Konto verbunden.

# A sentence in the post-merge toast: the Kaneo issue stayed open because no account, or more than one, matches it.
review-dialogs-issue-unconnected-kaneo = Das Kaneo-Issue blieb offen: Es passt nicht zu genau einem verbundenen Kaneo-Konto.

# A sentence in the post-merge toast: the issue couldn't be closed.
review-dialogs-issue-failed = Das Issue ließ sich nicht schließen; das Log von Ensemblr nennt den Grund.

# A sentence in the post-merge toast: the local base was fast-forwarded.
review-dialogs-local-base-fast-forwarded = Die lokale Basis wurde vorgespult.

# A sentence in the post-merge toast: the local base has its own commits.
review-dialogs-local-base-diverged = Die lokale Basis hat eigene Commits und blieb daher unberührt.

# A sentence in the post-merge toast: the base's checkout has changes.
review-dialogs-local-base-blocked = Die lokale Basis ließ sich nicht vorspulen: Ihr Checkout hat Änderungen.

# A sentence in the post-merge toast: the base is checked out elsewhere.
review-dialogs-local-base-elsewhere = Die lokale Basis ist anderswo ausgecheckt und blieb daher unberührt.

# A sentence in the post-merge toast: the base couldn't be updated.
review-dialogs-local-base-unavailable = Die lokale Basis ließ sich nicht aktualisieren; das Log von Ensemblr nennt den Grund.

# A sentence in the post-merge toast: the base has no upstream.
review-dialogs-local-base-no-upstream = Die lokale Basis hat keinen Upstream zum Nachziehen.

# The discard dialog's title for every uncommitted change.
review-dialogs-discard-title-all = Alle nicht committeten Änderungen verwerfen?

# The discard dialog's title for one file. $file is its path.
review-dialogs-discard-title-file = Änderungen an { $file } verwerfen?

# The discard dialog's body when there is nothing to discard.
review-dialogs-discard-body-nothing = Es gibt nichts zu verwerfen.

# The discard dialog's body: tracked files go back to the last commit. $count is how many.
review-dialogs-discard-body-tracked = { $count ->
    [one] Setzt { $count } Datei auf den letzten Commit zurück. Das lässt sich nicht rückgängig machen.
   *[other] Setzt { $count } Dateien auf den letzten Commit zurück. Das lässt sich nicht rückgängig machen.
}

# The discard dialog's body: untracked files are deleted. $count is how many.
review-dialogs-discard-body-untracked = { $count ->
    [one] Löscht { $count } Datei, die git nicht verfolgt. Das lässt sich nicht rückgängig machen.
   *[other] Löscht { $count } Dateien, die git nicht verfolgt. Das lässt sich nicht rückgängig machen.
}

# The discard dialog's body: tracked files revert, untracked ones are deleted. $tracked and $untracked are the counts.
review-dialogs-discard-body-both = { $tracked ->
    [one] Setzt { $tracked } Datei
   *[other] Setzt { $tracked } Dateien
} auf den letzten Commit zurück und löscht { $untracked ->
    [one] { $untracked } Datei
   *[other] { $untracked } Dateien
}, die git nicht verfolgt. Das lässt sich nicht rückgängig machen.

# The agents that work in the Workspace while a discard is asked. $count is how many.
review-dialogs-running = { $count ->
    [one] Ein Agent arbeitet in diesem Workspace und schreibt womöglich erneut.
   *[other] { $count } Agenten arbeiten in diesem Workspace und schreiben womöglich erneut.
}

# The discard dialog's confirm button. $count is the number of files.
review-dialogs-discard-button = { $count ->
    [one] { $count } Datei verwerfen
   *[other] { $count } Dateien verwerfen
}
