## Builder C's words (ADR 0115): the Backlog's and the Workspaces from issues' codes, the Board's issue cards and toolbar, and the new Workspace dialog's Issues tab.

# What `failure` says. Case: no-linked-issue.
integrations-trackers-failure-no-linked-issue = Questo spazio di lavoro non è stato creato da una issue.
# What `failure` says. Case: issue-not-taken.
integrations-trackers-failure-issue-not-taken = Questa issue non appartiene a quel repository. Scegli un altro repository o aggiungi il team o il progetto della issue in Impostazioni › { settings-rows-repository } › { settings-pane-issues }.
integrations-trackers-failure-issue-links-unreadable = Non è possibile leggere la scelta fatta per questo repository in Impostazioni › { settings-rows-repository } › { settings-pane-issues }. Non accetta issue e non si può modificare su questa macchina.
# A change under Repository → Issues was refused, because it would have copied a list the settings file has a mistake in. $key is where, such as linear.projects.
integrations-trackers-failure-issue-links-file-unread = Non è stato modificato nulla: non è possibile leggere { $key } in .ensemblr/settings.toml. Correggilo nel file e riprova.
# The same for a settings file that doesn't parse at all.
integrations-trackers-failure-issue-links-file-unparseable = Non è stato modificato nulla: non è possibile leggere .ensemblr/settings.toml. Correggi il file e riprova.
# What `notice` says.
integrations-trackers-notice-team-key-ambiguous = La chiave del team { $key } è usata in { $organizations }. Scegli il team giusto in Impostazioni › { settings-rows-repository } › { settings-pane-issues }.
# The toast after a dismissal.
integrations-trackers-dismissed = Issue nascosta dal backlog su questo computer.
# The source facet's choices. Case: all.
integrations-trackers-source-all = Tutte le issue
# The source facet's choices. Case: linear.
# Same as English.
integrations-trackers-source-linear = Linear
# The source facet's choices. Case: github.
# Same as English.
integrations-trackers-source-github = GitHub
# The source facet's choices. Case: gitlab.
# Same as English.
integrations-trackers-source-gitlab = GitLab
# The sort's choices. Case: priority.
integrations-trackers-sort-priority = Priorità
# The sort's choices. Case: updated.
integrations-trackers-sort-updated = Ultimo aggiornamento
# The Assignee filter with nobody chosen.
integrations-trackers-anyone = Chiunque
# The Assignee filter's signed-in user.
integrations-trackers-me = A me
# The Assignee filter's nobody.
integrations-trackers-unassigned = Non assegnate
# The Assignee menu's heading over the people.
integrations-trackers-assignee = Assegnatario
# The issue view menu's heading over its sources.
integrations-trackers-source = Fonte
# The issue view menu's heading over its sorts.
integrations-trackers-sort-by = Ordina per
# Refresh, the toolbar's.
integrations-trackers-refresh = Aggiorna issue
# The toolbar's Refresh tooltip with when the issues were last refreshed. $stamp says it.
integrations-trackers-refresh-stamped = Aggiorna issue · { $stamp }
# The stamp before the sources answered once.
integrations-trackers-never-updated = Non ancora aggiornato
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-stale = Ultimo recupero { $ago }
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-fresh = Aggiornato { $ago }
# One banner: the sources folded, and why they couldn't be read.
integrations-trackers-banner-sources = { $count } fonti
# One banner: the sources folded, and why they couldn't be read. Case: forge-missing. $forge is github or gitlab; gh and glab are the forges' command-line tools and stay as written.
integrations-trackers-banner-forge-missing = { $forge ->
    [gitlab] Impossibile leggere { $what }. glab non è installato. Vengono mostrate le ultime issue recuperate.
   *[other] Impossibile leggere { $what }. gh non è installato. Vengono mostrate le ultime issue recuperate.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-not-authenticated. $forge is github or gitlab.
integrations-trackers-banner-forge-not-authenticated = { $forge ->
    [gitlab] Impossibile leggere { $what }. glab non ha eseguito l’accesso. Vengono mostrate le ultime issue recuperate.
   *[other] Impossibile leggere { $what }. gh non ha eseguito l’accesso. Vengono mostrate le ultime issue recuperate.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-rate-limited. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-banner-forge-rate-limited = { $forge ->
    [gitlab] Impossibile leggere { $what }. GitLab limita le richieste. Riprova più tardi. Vengono mostrate le ultime issue recuperate.
   *[other] Impossibile leggere { $what }. GitHub limita le richieste. Riprova più tardi. Vengono mostrate le ultime issue recuperate.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-failed. $forge is github or gitlab.
integrations-trackers-banner-forge-failed = { $forge ->
    [gitlab] Impossibile leggere { $what }. glab ha restituito un errore, consulta il suo log. Vengono mostrate le ultime issue recuperate.
   *[other] Impossibile leggere { $what }. gh ha restituito un errore, consulta il suo log. Vengono mostrate le ultime issue recuperate.
}
# One banner: the sources folded, and why they couldn't be read. Case: linear.
integrations-trackers-banner-linear = Impossibile leggere { $what }. Linear non ha risposto. Vengono mostrate le ultime issue recuperate.
# A priority's name, Linear's scale.
integrations-trackers-priority-urgent = Urgente
# A priority's name, Linear's scale.
integrations-trackers-priority-high = Alta
# A priority's name, Linear's scale.
integrations-trackers-priority-medium = Media
# A priority's name, Linear's scale.
integrations-trackers-priority-low = Bassa
# A priority's name, Linear's scale.
integrations-trackers-priority-no-priority = Nessuna priorità
# The empty Backlog when no tracker is connected.
integrations-trackers-no-trackers = Ancora nessuna issue. Collega un account Linear o Kaneo nelle Impostazioni oppure aggiungi un repository GitHub o GitLab.
# Where a card's issue comes from: its tracker, then its Linear project, else its team's key, or its GitHub repository's name, short enough to stay whole on a narrow card.
# Same as English.
integrations-trackers-origin = { $tracker } · { $place }
# The card menu's.
integrations-trackers-open-in-linear = Apri in Linear
# The card menu's. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-open-in-forge = { $forge ->
    [gitlab] Apri su GitLab
   *[other] Apri su GitHub
}
# The card menu's.
integrations-trackers-create-workspace = Crea spazio di lavoro da issue…
# The card menu's.
integrations-trackers-dismiss = Rimuovi dal backlog
# How to start work on a Board issue.
integrations-trackers-issue-card-tip = Fai doppio clic o trascina la scheda su «{ board-column-in-progress }» per creare uno spazio di lavoro.
# A card waiting for its Workspace.
integrations-trackers-creating = Creazione dello spazio di lavoro…
# The repository choice's title.
integrations-trackers-choose-repository = A quale repository è destinata?
# The Issues dialog's title.
integrations-trackers-picker-title = Nuovo spazio di lavoro da issue
# Its repository picker's label.
# Same as English.
# Its button.
integrations-trackers-picker-create = Crea spazio di lavoro
# Its cancel button.
integrations-trackers-picker-cancel = Annulla
# Its list with nothing in it.
integrations-trackers-picker-empty = Nessun ticket di questo repository è in attesa di essere avviato.
# Its list when the search matches nothing.
integrations-trackers-picker-no-match = Nessun ticket corrispondente di questo repository è in attesa di essere avviato.
# Its list with no Project yet.
integrations-trackers-picker-no-project = Apri prima un progetto.
# Why no Workspace was made on another Machine. $machine is its name.
integrations-trackers-issue-not-signed-in = { $machine } non ha eseguito l’accesso all’account di questo ticket, quindi lì non è stato creato alcun Workspace. Accedi da lì e riprova.
# How many issues the picker lists.
integrations-trackers-picker-count = { $count ->
        [one] { $count } issue
       *[other] { $count } issue
    }

# The chip of a linked issue from a tracker the app has no name for; keep it short.
# Same as English.
integrations-trackers-linked-issue-label = Issue
# Same as English.
integrations-trackers-source-kaneo = Kaneo
integrations-trackers-open-in-kaneo = Apri in Kaneo
integrations-trackers-kaneo-column = Colonna
integrations-trackers-kaneo-labels = Etichette

integrations-trackers-kaneo-due = Scadenza
integrations-trackers-kaneo-no-due = Nessuna scadenza
