## The Checks tab's words: the pull request and its pill, the sections.

# The repository isn't on GitHub: the Checks tab's first line.
review-checks-not-github = Non su GitHub: nessuna PR da seguire

# The tab is on its way.
review-checks-loading = Richiesta a GitHub…

# The title field.
review-checks-title-placeholder = Titolo

# The description field.
review-checks-body-placeholder = Descrizione

# The buttons.
review-checks-create-pr = Crea PR

# The open pull request, with the editor's words.
review-checks-update-pr = Aggiorna pull request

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

review-checks-edit-pr = Modifica titolo e descrizione

# The pull request on GitHub, as a tooltip and as a menu row.
review-checks-open-on-github = Apri su GitHub
# The pull request's tooltip: its state, then the way to GitHub. $state is the state in words.
review-checks-state-open-on-github = { $state } · Apri su GitHub

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = Altro

# The band's button and its menu's row for Update pull request.
review-checks-short-update-pr = Aggiorna PR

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
review-checks-empty-checks = GitHub non segnala controlli per questa pull request.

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

# A check row's accessible name. $name is the check, $state its state in words.
# Same as English.
review-checks-check-label = { $name }: { $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names.
# Same as English.
review-checks-branches = #{ $number } · { $head } → { $base }

# The Checks tab when GitHub couldn't be asked: gh isn't installed. $since says since when, such as '4 min ago'.
review-checks-refresh-failed-unavailable = Impossibile interrogare GitHub. La CLI gh non è installata o non si avvia. Primo errore { $since }. I dati potrebbero essere obsoleti.

# The Checks tab when GitHub couldn't be asked: gh isn't signed in. $since says since when.
review-checks-refresh-failed-not-authenticated = Impossibile interrogare GitHub. gh non ha eseguito l’accesso: esegui il comando qui sotto. Primo errore { $since }. I dati potrebbero essere obsoleti.

# The Checks tab when GitHub couldn't be asked: rate limited. $since says since when.
review-checks-refresh-failed-rate-limited = Impossibile interrogare GitHub. GitHub sta limitando le richieste. Primo errore { $since }. I dati potrebbero essere obsoleti.

# The Checks tab when GitHub couldn't be asked: gh failed. $since says since when.
review-checks-refresh-failed-failed = Impossibile interrogare GitHub. gh ha restituito un errore. Il log di Ensemblr riporta il motivo. Primo errore { $since }. I dati potrebbero essere obsoleti.

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = Apri anteprima Vercel

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = Apri anteprima Netlify

# A row of the band's overflow menu: create a pull request. Keep it short.
review-checks-menu-create-pr = Crea PR

# A row of the band's overflow menu: create a draft pull request. Keep it short.
review-checks-menu-create-draft-pr = Crea bozza di PR…

# A row of the band's overflow menu: create the pull request on GitHub's site. Keep it short.
review-checks-menu-create-pr-on-github = Crea PR su GitHub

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
