# The Project's remote is on neither GitHub nor GitLab: the Checks tab's first line.
review-checks-no-forge = Nessun remoto GitHub o GitLab: niente da seguire
## The Checks tab's words: the pull request and its pill, the sections.

# The tab is on its way.
review-checks-loading = Richiesta a { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la piattaforma
}…

# The title field.
review-checks-title-placeholder = Titolo

# The description field.
review-checks-body-placeholder = Descrizione

# The buttons.
review-checks-create-pr = { $forge ->
    [gitlab] Crea richiesta di merge
   *[other] Crea pull request
}

# The open pull request, with the editor's words.
review-checks-update-pr = { $forge ->
    [gitlab] Aggiorna richiesta di merge
   *[other] Aggiorna pull request
}

# Out of draft.
review-checks-mark-ready = Segna come pronta

# The merge dialog.
review-checks-merge = Unisci

# The failing checks, to the agent: the band says they fail beside it.
review-checks-fix = Correggi

# The conflicts, to the agent.
review-checks-resolve = Risolvi conflitti

# Ask GitHub now.
review-checks-refresh = Aggiorna

# When the forge last answered; $ago is a time such as "2 min ago".
review-checks-updated = Aggiornato { $ago }

# The same place while the forge is being asked.
review-checks-updating = Aggiornamento…

# The same place on neither GitHub nor GitLab, or when neither ever answered.
review-checks-nothing = Nessun controllo qui

review-checks-edit-pr = Modifica titolo e descrizione
# The pull request on its forge, as a tooltip and as a menu row. $forge is github, gitlab or other.
review-checks-open-on-forge = Apri su { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la piattaforma
}
# The pull request's tooltip: its state, then the way to its forge. $state is the state in words, $forge is github, gitlab or other.
review-checks-state-open-on-forge = { $state } · Apri su { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] la piattaforma
}

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = Altro

# The band's button and its menu's row for Update pull request.
review-checks-short-update-pr = { $forge ->
    [gitlab] Aggiorna MR
   *[other] Aggiorna PR
}

# The spinner in the action's place while the Workspace's agents work.
review-checks-agents-working = Agenti al lavoro: il merge attende che finiscano

# A merged PR's first action (ADR 0156).
review-checks-continue = Continua

# Continue, in its tooltip.
review-checks-continue-tip = Continua a lavorare qui, su un nuovo branch dalla base aggiornata

# The comments, to the chat.
review-checks-add-all = Aggiungi tutto alla chat

# Push.
# Same as English.
review-checks-push = Push

# Commit and push.
review-checks-commit-push = Commit e push

# The deployment preview.
review-checks-preview = Anteprima

# The preview's link.
review-checks-open-preview = Apri anteprima

# The new todo's field.
review-checks-todo-placeholder = Aggiungi una voce da fare

# A todo's toggle, while it isn't done.
review-checks-todo-done = Segna come completata

# A todo's toggle, once it is done.
review-checks-todo-undone = Segna come da fare

# A todo's remove button.
review-checks-remove-todo = Rimuovi

# An outdated comment's pill.
review-checks-outdated = Obsoleto

# A resolved thread's pill.
review-checks-resolved = Risolto

# A pull request's pill: draft.
review-checks-pill-draft = Bozza

# A pull request's pill: open.
review-checks-pill-open = Aperta

# A pull request's pill: checking.
review-checks-pill-checking = Controlli in corso

# A pull request's pill: failing.
review-checks-pill-failing = Controlli non superati

# A pull request's pill: conflicting.
review-checks-pill-conflicting = Conflitti

# A pull request's pill: ready.
review-checks-pill-ready = Pronta per il merge

# A pull request's pill: merged.
review-checks-pill-merged = Unita

# A pull request's pill: closed.
review-checks-pill-closed = Chiusa

# The band's words over what is left: uncommitted.
review-checks-band-uncommitted = Modifiche senza commit

# The band's words over what is left: unpushed.
review-checks-band-unpushed = Modifiche senza push

# The band's words over what is left: conflicts.
review-checks-band-conflicts = Conflitti

# A Checks section's heading: checks.
review-checks-section-checks = Controlli

# A Checks section's heading: comments.
review-checks-section-comments = Commenti

# A Checks section's heading: todos.
review-checks-section-todos = Le tue voci da fare

# A Checks section's heading: branch.
review-checks-section-branch = Stato di Git

# A Checks section's heading: conflicts.
review-checks-section-conflicts = Conflitti

# What an empty Checks section says: checks.
review-checks-empty-checks = { $forge ->
    [github] GitHub non segnala controlli per questa pull request.
    [gitlab] GitLab non segnala job della pipeline per questa richiesta di merge.
   *[other] La piattaforma non segnala controlli per questa pull request.
}

# What an empty Checks section says: comments.
review-checks-empty-comments = Ancora nessun commento. Clicca sul numero di una riga in un diff per lasciarne uno.

# What an empty Checks section says: todos.
review-checks-empty-todos = Niente da fare.

# What an empty Checks section says: conflicts.
review-checks-empty-conflicts = Nessun conflitto.

# A check's state in words: pass.
review-checks-state-pass = Superato

# A check's state in words: fail.
review-checks-state-fail = Fallito

# A check's state in words: pending.
review-checks-state-pending = In esecuzione

# A check's state in words: skipped.
review-checks-state-skipped = Saltato
# A check's state in words: it failed but is allowed to fail (a GitLab job with allow_failure).
review-checks-state-warning = Non riuscito, errore consentito
# A check's state in words: it waits for someone to start it (a GitLab manual job).
review-checks-state-manual = In attesa di essere avviato

# A check's state in words: cancelled.
review-checks-state-cancelled = Annullato

# The Checks tally, one part: how many checks fail. Parts are joined with ' · '.
review-checks-tally-failing = { $count ->
    [one] { $count } non superato
   *[other] { $count } non superati
}

# The Checks tally, one part: how many checks are running.
review-checks-tally-running = { $count } in corso

# The Checks tally, one part: how many checks passed.
review-checks-tally-passed = { $count ->
    [one] { $count } superato
   *[other] { $count } superati
}

# The Checks tally, one part: how many checks were skipped.
review-checks-tally-skipped = { $count ->
    [one] { $count } saltato
   *[other] { $count } saltati
}
# The Checks tally, one part: how many checks failed but are allowed to (GitLab).
review-checks-tally-warning = { $count } con errore consentito
# The Checks tally, one part: how many checks wait for someone to start them (GitLab manual jobs).
review-checks-tally-manual = { $count } manuali

# A check row's accessible name. $name is the check, $state its state in words.
# Same as English.
review-checks-check-label = { $name }: { $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names.
review-checks-branches = { $forge ->
    [gitlab] !{ $number } · { $head } → { $base }
   *[other] #{ $number } · { $head } → { $base }
}

# The Checks tab when GitHub couldn't be asked: gh isn't installed. $since says since when, such as '4 min ago'.
review-checks-refresh-failed-unavailable = { $forge ->
    [gitlab] Impossibile interrogare GitLab: la sua CLI, glab, non è installata o non si avvia. Primo errore { $since }; i dati mostrati potrebbero non essere aggiornati.
   *[other] Impossibile interrogare GitHub: la sua CLI, gh, non è installata o non si avvia. Primo errore { $since }; i dati mostrati potrebbero non essere aggiornati.
}

# The Checks tab when GitHub couldn't be asked: gh isn't signed in. $since says since when.
review-checks-refresh-failed-not-authenticated = { $forge ->
    [gitlab] Impossibile interrogare GitLab: glab non ha eseguito l’accesso; esegui il comando qui sotto. Primo errore { $since }; i dati mostrati potrebbero non essere aggiornati.
   *[other] Impossibile interrogare GitHub: gh non ha eseguito l’accesso; esegui il comando qui sotto. Primo errore { $since }; i dati mostrati potrebbero non essere aggiornati.
}

# The Checks tab when GitHub couldn't be asked: rate limited. $since says since when.
review-checks-refresh-failed-rate-limited = { $forge ->
    [gitlab] Impossibile interrogare GitLab: GitLab sta limitando le richieste. Primo errore { $since }; i dati mostrati potrebbero non essere aggiornati.
   *[other] Impossibile interrogare GitHub: GitHub sta limitando le richieste. Primo errore { $since }; i dati mostrati potrebbero non essere aggiornati.
}

# The Checks tab when GitHub couldn't be asked: gh failed. $since says since when.
review-checks-refresh-failed-failed = { $forge ->
    [gitlab] Impossibile interrogare GitLab: glab ha restituito un errore; il motivo è nel log di Ensemblr. Primo errore { $since }; i dati mostrati potrebbero non essere aggiornati.
   *[other] Impossibile interrogare GitHub: gh ha restituito un errore; il motivo è nel log di Ensemblr. Primo errore { $since }; i dati mostrati potrebbero non essere aggiornati.
}

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = Apri anteprima Vercel

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = Apri anteprima Netlify

# A row of the band's overflow menu: create a pull request. Keep it short.
review-checks-menu-create-pr = { $forge ->
    [gitlab] Crea MR
   *[other] Crea PR
}

# A row of the band's overflow menu: create a draft pull request. Keep it short.
review-checks-menu-create-draft-pr = { $forge ->
    [gitlab] Crea bozza di MR…
   *[other] Crea bozza di PR…
}
# A row of the band's overflow menu: create the pull request on its forge's site. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-pr-on-forge = { $forge ->
    [github] Crea PR su GitHub
    [gitlab] Crea MR su GitLab
   *[other] Crea PR sulla piattaforma
}

# The branch facts: nothing is uncommitted.
review-checks-uncommitted-none = Nessuna modifica senza commit

# The branch facts: how many files are uncommitted.
review-checks-uncommitted = { $count ->
    [one] { $count } file senza commit
   *[other] { $count } file senza commit
}

# The merge summary when files conflict. $count is how many.
review-checks-merge-blocked-conflicts = Bloccato da { $count ->
    [one] { $count } file in conflitto
   *[other] { $count } file in conflitto
}

# The merge summary when checks fail. $count is how many.
review-checks-merge-blocked-failing = Bloccato da { $count ->
    [one] { $count } controllo non superato
   *[other] { $count } controlli non superati
}

# The merge summary while checks run. $count is how many.
review-checks-merge-waiting = In attesa di { $count ->
    [one] { $count } controllo in corso
   *[other] { $count } controlli in corso
}

# The merge summary when nothing blocks. $count is the commits ahead, $base the base branch.
review-checks-merge-merges = Esegue il merge di { $count ->
    [one] { $count } commit
   *[other] { $count } commit
} in { $base }

# One item of the merge summary's second line: open todos. The items are joined with ' · ' and the first letter of the line is capitalised.
review-checks-merge-open-todos = { $count ->
    [one] { $count } voce da fare aperta
   *[other] { $count } voci da fare aperte
}

# One item of the merge summary's second line: unresolved comments.
review-checks-merge-unresolved-comments = { $count ->
    [one] { $count } commento da risolvere
   *[other] { $count } commenti da risolvere
}

# The branch facts: the branch was never pushed.
review-checks-unpushed-never = Push non ancora eseguito

# The branch facts: nothing to push. $upstream is the upstream branch.
review-checks-unpushed-up-to-date = Allineato a { $upstream }

# The branch facts: commits not pushed. $count is how many, $upstream the upstream branch.
review-checks-unpushed = { $count ->
    [one] { $count } commit senza push su { $upstream }
   *[other] { $count } commit senza push su { $upstream }
}

# The branch against its base. $ahead and $behind are commit counts, $base is the base branch.
review-checks-against = { $ahead } avanti, { $behind } indietro rispetto a { $base }

# A conflict's kind after its file: a merge or rebase is in progress.
review-checks-conflict-unmerged = Non unito

# A conflict's kind after its file: it conflicts with the base branch.
review-checks-conflict-with-base = Conflitti con la base

# Who wrote a comment: the user.
review-checks-author-you = Tu

# Who wrote a comment: an agent whose Session has no name.
review-checks-author-agent = Agente

# The Comments heading's count of unresolved threads.
review-checks-unresolved = { $count } da risolvere

# A fold's count row for checks that passed or were skipped.
review-checks-fold-passed = { $count ->
    [one] { $count } superato o saltato
   *[other] { $count } superati o saltati
}

# A fold's count row for resolved threads.
review-checks-fold-resolved = { $count ->
    [one] { $count } conversazione risolta
   *[other] { $count } conversazioni risolte
}
# A line under the Checks heading: the forge still shows the head from before a push, so these checks are the previous run's.
review-checks-previous-run = Dati dell’esecuzione precedente. La nuova esecuzione non è ancora stata segnalata.
# The merge request's approvals: it has all it needs (GitLab).
review-checks-approvals-approved = Approvata
# The merge request's approvals: how many are missing (GitLab). $count is zero when GitLab says it isn't approved without counting.
review-checks-approvals-missing = { $count ->
    [0] Non ancora approvata
    [one] Manca 1 approvazione
   *[other] Mancano { $count } approvazioni
}
# The merge request's approvals: GitLab didn't say how many are missing, so it is not known.
review-checks-approvals-unknown = Approvazioni: sconosciute
# What GitLab says of a merge request's merge: the source branch has to be rebased.
review-checks-detail-needs-rebase = GitLab: il branch richiede un rebase
# What GitLab says of a merge request's merge: it is a draft.
review-checks-detail-draft = GitLab: è una bozza
# What GitLab says of a merge request's merge: its pipeline runs.
review-checks-detail-checks-running = GitLab: la pipeline è in esecuzione
# What GitLab says of a merge request's merge: the pipeline has to pass first.
review-checks-detail-checks-must-pass = GitLab: prima la pipeline deve essere superata
# What GitLab says of a merge request's merge: it needs approvals.
review-checks-detail-not-approved = GitLab: servono approvazioni
# What GitLab says of a merge request's merge: a reviewer asked for changes.
review-checks-detail-changes-requested = GitLab: un revisore ha chiesto modifiche
# What GitLab says of a merge request's merge: discussions are unresolved.
review-checks-detail-discussions-unresolved = GitLab: ci sono discussioni non risolte
# What GitLab says of a merge request's merge: a merge policy or an external check blocks it.
review-checks-detail-policy = GitLab: una regola di merge o un controllo esterno lo blocca
# What GitLab says of a merge request's merge: it conflicts with its target.
review-checks-detail-conflict = GitLab: è in conflitto con il branch di destinazione
# What GitLab says of a merge request's merge: it is still working it out.
review-checks-detail-checking = GitLab: sta ancora verificando se può essere unita
# What GitLab says of a merge request's merge: it can merge.
review-checks-detail-mergeable = GitLab: può essere unita
# What GitLab says of a merge request's merge, in a status this version doesn't know. $status is GitLab's own spelling.
review-checks-detail-other = GitLab indica: { $status }
