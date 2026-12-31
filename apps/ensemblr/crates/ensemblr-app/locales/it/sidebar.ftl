## The sidebar's words: the nav, the rows' accessible names, the footer's health phrases, and the dialogs its rows open (phase 7, Builder B).

# The raised button at the top, and its menu's other two ways to add a Project (Open project… is [`OPEN_PROJECT`]).
sidebar-new-project = Nuovo progetto
# Open repository: clones from GitHub, GitLab or any git address.
sidebar-open-hosted-project = Apri repository…
# Quick start.
sidebar-quick-start = Avvio rapido…
# The search button's tooltip.
sidebar-search = Cerca progetti e spazi di lavoro
# The filter field's placeholder.
sidebar-filter-placeholder = Filtra progetti e spazi di lavoro
# The nav's rows.
sidebar-board = Bacheca
# History.
sidebar-history = Cronologia
# The Issues view, while a tracker account is connected.
# Same as English.
sidebar-issues = Issue
# Needs you.
sidebar-needs-you = Tocca a te
# The pinned group's header.
sidebar-pinned = Fissati
# The Projects' header, below the pinned group.
sidebar-projects = Progetti
# A Project header's + button's tooltip, naming the Project it adds to.
sidebar-new-in = Nuovo spazio di lavoro in { $project }
# A row's menu button.
sidebar-row-menu = Altro
# The empty sidebar.
sidebar-no-projects = Ancora nessun progetto.
# Its action.
sidebar-open-project = Apri progetto
# New project's menu item that opens a folder.
sidebar-open-project-item = Apri progetto…
# The folder picker's button.
sidebar-open-project-prompt = Apri
# A filter that matches nothing.
sidebar-no-matches = Nessun progetto o spazio di lavoro corrispondente.
# The footer's help button.
sidebar-shortcuts = Scorciatoie da tastiera
# The rename dialog.
sidebar-rename-title = Rinomina spazio di lavoro
# Its button.
sidebar-rename = Rinomina
# Its note: what follows the name.
sidebar-rename-note = Anche il branch creato da questo spazio di lavoro prende il nuovo nome.
# The archive dialog's title.
sidebar-archive-title = Archiviare { $name }?
# Its body.
sidebar-archive-body = Il worktree viene rimosso. Puoi recuperare il suo lavoro dalla cronologia. I file ignorati da Git vengono eliminati, tranne .context e quelli coperti da «File da copiare».
# Its button.
sidebar-archive = Archivia
# The delete dialog's title.
sidebar-delete-title = Eliminare { $name }?
# Its body.
sidebar-delete-body = Il lavoro archiviato, il worktree e il branch creato vengono eliminati definitivamente.
# Its button.
sidebar-delete = Elimina
# A Harness's name. Case: claude-code.
# Same as English.
sidebar-harness-claude-code = Claude Code
# A Harness's name. Case: codex.
# Same as English.
sidebar-harness-codex = Codex
# A Harness's name. Case: pi.
# Same as English.
sidebar-harness-pi = Pi
# Muse Code's name.
# Same as English.
sidebar-harness-muse = Muse Code
# A Harness's name. Case: fake.
sidebar-harness-fake = L’agente di test
# What a mark says to a screen reader and in its tooltip. Case: idle.
sidebar-mark-name-idle = Inattivo
# What a mark says to a screen reader and in its tooltip. Case: working.
sidebar-mark-name-working = Al lavoro
# What a mark says to a screen reader and in its tooltip. Case: needs-approval.
sidebar-mark-name-needs-approval = Tocca a te: approvazione
# What a mark says to a screen reader and in its tooltip. Case: needs-answer.
sidebar-mark-name-needs-answer = Tocca a te: una domanda
# What a mark says to a screen reader and in its tooltip. Case: needs-password.
sidebar-mark-name-needs-password = Tocca a te: una password
# What a mark says to a screen reader and in its tooltip. Case: needs-review.
sidebar-mark-name-needs-review = Tocca a te: un piano da rivedere
# What a mark says to a screen reader and in its tooltip. Case: needs-notification.
sidebar-mark-name-needs-notification = Tocca a te: un agente ha lasciato un messaggio
# What a mark says to a screen reader and in its tooltip. Case: finished.
sidebar-mark-name-finished = Terminato, da leggere
# A Workspace mark's tooltip for a failed Session: its `session`'s name ahead of what `said` says.
# Same as English.
sidebar-session-failed = { $session }: { $said }
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-number = { $forge ->
    [gitlab] Richiesta di merge !{ $number }
   *[other] Pull request n. { $number }
}
# What a Workspace's pull request is called before its number is known.
sidebar-git-name-pull-request = { $forge ->
    [gitlab] Richiesta di merge
   *[other] Pull request
}
# Where a Workspace's branch and pull request stand, in words. Case: branch.
sidebar-git-name-branch = { $forge ->
    [gitlab] Ancora nessuna richiesta di merge
   *[other] Ancora nessuna pull request
}
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-draft = { $pr } · bozza
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-open = { $pr } aperta
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-checking = { $pr } aperta · controlli in corso
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-failing = { $pr } aperta · controlli non superati
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-conflicting = { $pr } aperta · conflitti con il branch di base
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-ready = { $pr } aperta · pronta per il merge
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-merged = { $pr } unita
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-closed = { $pr } chiusa
# Where a Workspace's branch and pull request stand, in words. Case: done.
sidebar-git-name-done = Archiviato
# The footer's phrase and each popover line's. Case: ready.
sidebar-health-ready = Pronto
# The footer's phrase and each popover line's. Case: checking.
sidebar-health-checking = Verifica degli agenti
# The footer's phrase and each popover line's. Case: connecting.
sidebar-health-connecting = Connessione in corso
# The footer's phrase and each popover line's. Case: unreachable.
sidebar-health-unreachable = Demone non in esecuzione
# The footer's phrase and each popover line's. Case: incompatible.
sidebar-health-incompatible = Riavvio del demone necessario
# The footer's phrase and each popover line's. Case: no-agent.
sidebar-health-no-agent = Nessun agente installato
# The footer's phrase and each popover line's.
sidebar-health-setup = { $setup } da correggere
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-installed = { $harness } non installato
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-executable = Impossibile avviare { $harness }
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-version-unreadable = Versione di { $harness } sconosciuta
# The footer's phrase: the Harness is older than Ensemblr can run. harness: its name.
sidebar-health-harness-too-old = { $harness } è troppo vecchio
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-signed-in = { $harness }: accesso non effettuato
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-no-models = { $harness } non offre modelli
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-timed-out = { $harness } non ha risposto
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-models-unreadable = Modelli di { $harness } illeggibili
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-installed = Non installato
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-executable = Avvio impossibile
# A popover line's state for a Harness with a problem.
sidebar-line-state-version-unreadable = Versione sconosciuta
# A Harness's state beside its name: older than Ensemblr can run.
sidebar-line-state-too-old = Troppo vecchio
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-signed-in = Accesso non effettuato
# A popover line's state for a Harness with a problem.
sidebar-line-state-no-models = Nessun modello
# A popover line's state for a Harness with a problem.
sidebar-line-state-timed-out = Non ha risposto
# A popover line's state for a Harness with a problem.
sidebar-line-state-models-unreadable = Modelli illeggibili
# What a popover line is about. Case: daemon.
sidebar-line-daemon = Demone
# A popover line's state, after its subject. Case: ready.
sidebar-line-state-ready = Pronto
# A popover line's state, after its subject. Case: checking.
sidebar-line-state-checking = In verifica
# A popover line's state, after its subject. Case: connecting.
sidebar-line-state-connecting = Connessione in corso
# A popover line's state, after its subject. Case: unreachable.
sidebar-line-state-unreachable = Non in esecuzione
# A popover line's state, after its subject. Case: incompatible.
sidebar-line-state-incompatible = Versione diversa
# A popover line's state, after its subject. Case: no-agent.
sidebar-line-state-no-agent = Nessuno installato
# A popover line's state, after its subject. Case: setup.
sidebar-line-state-setup = Da correggere
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script-port = { $script } è in esecuzione su :{ $port }
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script = { $script } è in esecuzione
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-shell = { $command } è in esecuzione in { $shell }
