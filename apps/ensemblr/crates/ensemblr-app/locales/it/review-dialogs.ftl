## The merge and discard dialogs, and what a merge did.

# The summary's labels.
review-dialogs-checks = Controlli

# Unresolved comments.
review-dialogs-comments = Commenti

# Open todos.
review-dialogs-todos = Da fare

# What follows.
review-dialogs-after = Dopo il merge

# The branches.
# Same as English.
review-dialogs-branch = Branch

# Deleting a comment.
review-dialogs-delete-comment-title = Eliminare questo commento?

# What goes with it.
review-dialogs-delete-comment-body = Verranno eliminate anche le risposte. L’operazione è irreversibile.

# How.
review-dialogs-method = Metodo
# The merge dialog's Method row on GitLab: the project's merge method, which no per-merge choice changes. $method is merge-commit, semi-linear (a merge commit, only after a rebase) or fast-forward.
review-dialogs-gitlab-method = { $method ->
    [merge-commit] Commit di merge
    [semi-linear] Commit di merge, dopo un rebase
   *[fast-forward] Fast-forward
}
# The merge dialog's squash toggle (GitLab): squash the commits into one.
review-dialogs-squash = Squash dei commit
# Beside the squash toggle when the project's settings make it always squash.
review-dialogs-squash-always = Questo repository esegue sempre lo squash.
# Beside the squash toggle when the project's settings never allow a squash.
review-dialogs-squash-never = Questo repository non esegue lo squash.

# The card's step.
review-dialogs-card-done = La scheda passa a «Completati».

# The override, with its warning.
review-dialogs-override = Unisci comunque. GitHub potrebbe rifiutare

# Merge.
review-dialogs-merge = Unisci

# While it merges.
review-dialogs-merging = Merge in corso…

# The discard confirm while the discard runs.
review-dialogs-discarding = Scarto delle modifiche…

# The summary is on its way.
review-dialogs-preparing = Verifica del merge su { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la piattaforma
}…

# The discard dialog's title once it couldn't ask: the daemon is gone.
review-dialogs-discard-failed = Impossibile scartare le modifiche

# The discard dialog's button while it asks for the counts; keep it short.
review-dialogs-discard = Scarta

# The merge dialog's title once its summary couldn't be made.
review-dialogs-merge-failed = Impossibile preparare il merge

# The same, leading the reason under Merge… in Checks.
review-dialogs-merge-failed-line = Impossibile preparare il merge.

# The files changed between the preview and the confirm.
review-dialogs-stale = I file sono cambiati dall’apertura. Ecco cosa verrebbe scartato ora.

# The merge dialog's title. $number is the pull request's number.
review-dialogs-merge-title = { $forge ->
    [gitlab] Unisci richiesta di merge !{ $number }
   *[other] Unisci pull request n. { $number }
}

# A merge method in the dialog: squash the commits into one.
# Same as English.
review-dialogs-method-squash = Squash

# A merge method in the dialog: a merge commit.
review-dialogs-method-merge = Commit di merge

# A merge method in the dialog: rebase.
# Same as English.
review-dialogs-method-rebase = Rebase

# The merge summary's Comments row when no comment is unresolved.
review-dialogs-comments-none = Nessuno da risolvere

# The merge summary's Comments row. $count is the number of unresolved comments.
review-dialogs-comments-count = { $count } da risolvere

# The merge summary's Todos row when every todo is done.
review-dialogs-todos-none = Tutto fatto

# The merge summary's Todos row. $count is the number of open todos.
review-dialogs-todos-count = { $count } aperte

# Why a pull request can't merge: it is a draft.
review-dialogs-blocker-draft = È una bozza. Prima segna che è pronta.

# Why a pull request can't merge: checks fail. $names is a comma-separated list of check names.
review-dialogs-blocker-checks-failing = Non superati: { $names }.

# Why a pull request can't merge: checks are still running. $count is how many.
review-dialogs-blocker-checks-pending = { $count ->
    [one] { $count } controllo è ancora in corso.
   *[other] { $count } controlli sono ancora in corso.
}

# Why a pull request can't merge: it conflicts with its base.
review-dialogs-blocker-conflicts = { $forge ->
    [gitlab] È in conflitto con il branch di destinazione; GitLab non eseguirà il merge.
    [github] È in conflitto con la base; GitHub non eseguirà il merge.
   *[other] È in conflitto con la base; la piattaforma non eseguirà il merge.
}

# Why a pull request can't merge: it isn't open.
review-dialogs-blocker-not-open = Non è aperta.

# A line in the merge summary: the issue the pull request closes. $url is the issue's address.
review-dialogs-closes = Chiude { $url }.

# A line in the merge summary: further issues the merge also closes. $names is a comma-separated list of issue keys.
review-dialogs-closing-closes = Chiude anche { $names }.

# A sentence in the post-merge toast: the further issues that were closed. $names is a comma-separated list of issue keys.
review-dialogs-closing-closed = Chiuse anche: { $names }.

# The merge summary and toast: further issues that were completed or canceled already. $names is a comma-separated list.
review-dialogs-closing-already-done = Già completate: { $names }.

# The merge summary and toast: further issues left open because the repository's Issue links don't take them. $names is a comma-separated list.
review-dialogs-closing-out-of-scope = Non comprese nella scelta fatta in { settings-pane-issues } per questo repository, quindi lasciate aperte: { $names }.

# The merge summary and toast: further issues past the limit. $limit is the limit, $names a comma-separated list.
review-dialogs-closing-over-limit = Oltre il limite di { $limit } issue, quindi lasciate aperte: { $names }.

# The merge summary and toast: keys more than one connected account knows. $names is a comma-separated list.
review-dialogs-closing-ambiguous = Presenti in più di un account collegato, quindi lasciate aperte: { $names }.

# The merge summary and toast: keys or pages no connected account knows. $names is a comma-separated list.
review-dialogs-closing-not-found = Non trovate in un account collegato: { $names }.

# The merge summary: further issues that couldn't be checked before the merge. $names is a comma-separated list, $reason says why.
review-dialogs-closing-unread = Impossibile controllarle, quindi restano aperte: { $names }. { $reason ->
    [not-connected] Non corrispondono a un solo account collegato.
    [sign-in] Accedi di nuovo all'account del tracker.
    [refused] Il tracker ha negato l'accesso.
    [rate-limited] Il tracker sta limitando le richieste.
    [unreachable] Impossibile raggiungere il tracker.
    [rejected] Il tracker non ha accettato la modifica.
    [no-done-state] Non c'è uno stato completato in cui spostarle.
    [timed-out] Il tempo è scaduto.
   *[other] Il log di Ensemblr riporta il motivo.
}

# A sentence in the post-merge toast: further issues that couldn't be closed. $names is a comma-separated list, $reason says why.
review-dialogs-closing-failed = Impossibile chiudere: { $names }. { $reason ->
    [not-connected] Non corrispondono a un solo account collegato.
    [sign-in] Accedi di nuovo all'account del tracker.
    [refused] Il tracker ha negato l'accesso.
    [rate-limited] Il tracker sta limitando le richieste.
    [unreachable] Impossibile raggiungere il tracker.
    [rejected] Il tracker non ha accettato la modifica.
    [no-done-state] Non c'è uno stato completato in cui spostarle.
    [timed-out] Il tempo è scaduto.
   *[other] Il log di Ensemblr riporta il motivo.
}

# The merge summary and toast: how many further issues past the named ones stay open. $count is the number.
review-dialogs-closing-unnamed = { $count ->
    [one] { $count } altra issue resta aperta.
   *[other] { $count } altre issue restano aperte.
}

# The merge summary on the local base branch: it will be fast-forwarded. $base is the branch name.
review-dialogs-base-fast-forward = Il branch locale { $base } verrà aggiornato in fast-forward.

# The merge summary on the local base branch: already up to date. $base is the branch name.
review-dialogs-base-up-to-date = Il branch locale { $base } è già aggiornato.

# The merge summary on the local base branch: it has its own commits. $base is the branch name.
review-dialogs-base-diverged = Il branch locale { $base } ha commit propri e resta invariato.

# The merge summary on the local base branch: checked out in another worktree. $base is the branch name.
review-dialogs-base-checked-out-elsewhere = Il branch locale { $base } è in checkout in un altro worktree e resta invariato.

# The merge summary on the local base branch: the setting is off. $base is the branch name.
review-dialogs-base-disabled = Il branch locale { $base } resta invariato (impostazioni).

# The merge summary on the local base branch: it has no upstream. $base is the branch name.
review-dialogs-base-no-upstream = Il branch locale { $base } non ha un upstream configurato.

# The merge summary on the local base branch: not known until the merge. $base is the branch name.
review-dialogs-base-unknown = Dopo il merge saprai se il branch locale { $base } può essere aggiornato.

# The merge dialog's line, and a toast sentence: the Workspace is archived.
review-dialogs-archive-yes = Lo spazio di lavoro viene archiviato.

# The merge dialog's line: the Workspace stays open.
review-dialogs-archive-no = Lo spazio di lavoro rimane aperto.

# A toast: the pull request joined the merge queue. $number is its number.
review-dialogs-merged-queued = { $forge ->
    [gitlab] La richiesta di merge !{ $number } è entrata nel merge train. Il resto avverrà dopo il merge.
   *[other] La pull request n. { $number } è in coda per il merge. Il resto avverrà dopo il merge.
}

# The first sentence of the toast after a merge. $number is the pull request's number. Later sentences are appended after a space.
review-dialogs-merged = { $forge ->
    [gitlab] Unita !{ $number }.
   *[other] Pull request n. { $number } unita.
}

# A sentence in the post-merge toast: the linked issue was closed.
review-dialogs-issue-closed = La sua issue è chiusa.

# A sentence in the post-merge toast: the linked issue was already done.
review-dialogs-issue-already-done = La sua issue era già completata.

# A sentence in the post-merge toast: the issue stayed open, with no reason on record (an old merge).
review-dialogs-issue-deferred = La sua issue è rimasta aperta.

# A sentence in the post-merge toast: the Linear issue stayed open because its account isn't connected.
review-dialogs-issue-unconnected-linear = La sua issue di Linear è rimasta aperta: non è collegato alcun account Linear per questa issue.

# A sentence in the post-merge toast: the Kaneo issue stayed open because no account, or more than one, matches it.
review-dialogs-issue-unconnected-kaneo = La sua issue di Kaneo è rimasta aperta: non corrisponde a un solo account Kaneo collegato.

# A sentence in the post-merge toast: the issue couldn't be closed.
review-dialogs-issue-failed = Impossibile chiudere la sua issue. Il log di Ensemblr riporta il motivo.

# A sentence in the post-merge toast: the local base was fast-forwarded.
review-dialogs-local-base-fast-forwarded = La base locale è stata aggiornata in fast-forward.

# A sentence in the post-merge toast: the local base has its own commits.
review-dialogs-local-base-diverged = La base locale ha commit propri ed è rimasta invariata.

# A sentence in the post-merge toast: the base's checkout has changes.
review-dialogs-local-base-blocked = Impossibile aggiornare la base locale in fast-forward: il suo checkout contiene modifiche.

# A sentence in the post-merge toast: the base is checked out elsewhere.
review-dialogs-local-base-elsewhere = La base locale è in checkout altrove ed è rimasta invariata.

# A sentence in the post-merge toast: the base couldn't be updated.
review-dialogs-local-base-unavailable = Impossibile aggiornare la base locale. Il log di Ensemblr riporta il motivo.

# A sentence in the post-merge toast: the base has no upstream.
review-dialogs-local-base-no-upstream = Il branch di base locale non ha un upstream configurato.

# The discard dialog's title for every uncommitted change.
review-dialogs-discard-title-all = Scartare tutte le modifiche senza commit?

# The discard dialog's title for one file. $file is its path.
review-dialogs-discard-title-file = Scartare le modifiche a { $file }?

# The discard dialog's body when there is nothing to discard.
review-dialogs-discard-body-nothing = Non ci sono modifiche da scartare.

# The discard dialog's body: tracked files go back to the last commit. $count is how many.
review-dialogs-discard-body-tracked = Ripristina { $count ->
    [one] { $count } file
   *[other] { $count } file
} all’ultimo commit. L’operazione è irreversibile.

# The discard dialog's body: untracked files are deleted. $count is how many.
review-dialogs-discard-body-untracked = Elimina { $count ->
    [one] { $count } file
   *[other] { $count } file
}, non tracciati da git. L’operazione è irreversibile.

# The discard dialog's body: tracked files revert, untracked ones are deleted. $tracked and $untracked are the counts.
review-dialogs-discard-body-both = Ripristina { $tracked ->
    [one] { $tracked } file
   *[other] { $tracked } file
} all’ultimo commit ed elimina { $untracked ->
    [one] { $untracked } file
   *[other] { $untracked } file
}, non tracciati da git. L’operazione è irreversibile.

# The agents that work in the Workspace while a discard is asked. $count is how many.
review-dialogs-running = { $count ->
    [one] Un agente sta lavorando in questo spazio di lavoro e potrebbe apportare altre modifiche.
   *[other] { $count } agenti stanno lavorando in questo spazio di lavoro e potrebbero apportare altre modifiche.
}

# The discard dialog's confirm button. $count is the number of files.
review-dialogs-discard-button = Scarta { $count ->
    [one] { $count } file
   *[other] { $count } file
}
