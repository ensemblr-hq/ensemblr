## The Checks tab's words: the pull request and its pill, the sections.

# The Project's remote is on neither GitHub nor GitLab: the Checks tab's first line.
review-checks-no-forge = Kein GitHub- oder GitLab-Remote: nichts zu verfolgen
# The tab is on its way.
review-checks-loading = { $forge ->
    [github] GitHub wird abgefragt…
    [gitlab] GitLab wird abgefragt…
   *[other] Die Forge wird abgefragt…
}

# The title field.
review-checks-title-placeholder = Titel

# The description field.
review-checks-body-placeholder = Beschreibung

# The buttons.
review-checks-create-pr = { $forge ->
    [gitlab] MR erstellen
   *[other] PR erstellen
}

# The open pull request, with the editor's words.
review-checks-update-pr = { $forge ->
    [gitlab] Merge-Request aktualisieren
   *[other] Pull Request aktualisieren
}

# Out of draft.
review-checks-mark-ready = Als bereit markieren

# The merge dialog.
review-checks-merge = Mergen

# The failing checks, to the agent: the band says they fail beside it.
review-checks-fix = Beheben

# The conflicts, to the agent.
review-checks-resolve = Konflikte lösen

# Ask GitHub now.
review-checks-refresh = Aktualisieren

# When the forge last answered; $ago is a time such as "2 min ago".
review-checks-updated = Aktualisiert { $ago }

# The same place while the forge is being asked.
review-checks-updating = Wird aktualisiert…

# The same place on neither GitHub nor GitLab, or when neither ever answered.
review-checks-nothing = Keine Checks hier

review-checks-edit-pr = Titel und Beschreibung bearbeiten
# The pull request on its forge, as a tooltip and as a menu row. $forge is github, gitlab or other.
review-checks-open-on-forge = Auf { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] der Forge
} öffnen
# The pull request's tooltip: its state, then the way to its forge. $state is the state in words, $forge is github, gitlab or other.
review-checks-state-open-on-forge = { $state } · Auf { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] der Forge
} öffnen

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = Mehr

# The band's button and its menu's row for Update pull request.
review-checks-short-update-pr = { $forge ->
    [gitlab] MR aktualisieren
   *[other] PR aktualisieren
}

# The spinner in the action's place while the Workspace's agents work.
review-checks-agents-working = Agenten arbeiten: Das Mergen wartet auf sie

# A merged PR's first action (ADR 0156).
review-checks-continue = Fortsetzen

# Continue, in its tooltip.
review-checks-continue-tip = Hier weiterarbeiten, auf einem neuen Branch von der aktualisierten Basis

# The comments, to the chat.
review-checks-add-all = Alle zum Chat hinzufügen

# Push.
review-checks-push = Pushen

# Commit and push.
review-checks-commit-push = Committen und pushen

# The deployment preview.
review-checks-preview = Vorschau

# The preview's link.
review-checks-open-preview = Vorschau öffnen

# The new todo's field.
review-checks-todo-placeholder = Aufgabe hinzufügen

# A todo's toggle, while it isn't done.
review-checks-todo-done = Als erledigt abhaken

# A todo's toggle, once it is done.
review-checks-todo-undone = Als offen markieren

# A todo's remove button.
review-checks-remove-todo = Entfernen

# An outdated comment's pill.
review-checks-outdated = Veraltet

# A resolved thread's pill.
review-checks-resolved = Gelöst

# A pull request's pill: draft.
review-checks-pill-draft = Entwurf

# A pull request's pill: open.
review-checks-pill-open = Offen

# A pull request's pill: checking.
review-checks-pill-checking = Checks laufen

# A pull request's pill: failing.
review-checks-pill-failing = Checks fehlgeschlagen

# A pull request's pill: conflicting.
review-checks-pill-conflicting = Konflikte

# A pull request's pill: ready.
review-checks-pill-ready = Bereit zum Mergen

# A pull request's pill: merged.
review-checks-pill-merged = Gemergt

# A pull request's pill: closed.
review-checks-pill-closed = Geschlossen

# The band's words over what is left: uncommitted.
review-checks-band-uncommitted = Nicht committete Änderungen

# The band's words over what is left: unpushed.
review-checks-band-unpushed = Nicht gepushte Änderungen

# The band's words over what is left: conflicts.
review-checks-band-conflicts = Konflikte

# A Checks section's heading: checks.
# Same as English.
review-checks-section-checks = Checks

# A Checks section's heading: comments.
review-checks-section-comments = Kommentare

# A Checks section's heading: todos.
review-checks-section-todos = Ihre Aufgaben

# A Checks section's heading: branch.
review-checks-section-branch = Git-Status

# A Checks section's heading: conflicts.
review-checks-section-conflicts = Konflikte

# What an empty Checks section says: checks.
review-checks-empty-checks = { $forge ->
    [github] GitHub meldet keine Checks für diesen Pull Request.
    [gitlab] GitLab meldet keine Pipeline-Jobs für diesen Merge-Request.
   *[other] Die Forge meldet keine Checks für diesen Pull Request.
}

# What an empty Checks section says: comments.
review-checks-empty-comments = Noch keine Kommentare. Klicken Sie in einem Diff auf eine Zeilennummer, um einen zu hinterlassen.

# What an empty Checks section says: todos.
review-checks-empty-todos = Nichts zu tun.

# What an empty Checks section says: conflicts.
review-checks-empty-conflicts = Keine Konflikte.

# A check's state in words: pass.
review-checks-state-pass = Bestanden

# A check's state in words: fail.
review-checks-state-fail = Fehlgeschlagen

# A check's state in words: pending.
review-checks-state-pending = Läuft

# A check's state in words: skipped.
review-checks-state-skipped = Übersprungen
# A check's state in words: it failed but is allowed to fail (a GitLab job with allow_failure).
review-checks-state-warning = Fehlgeschlagen, Fehler erlaubt
# A check's state in words: it waits for someone to start it (a GitLab manual job).
review-checks-state-manual = Wartet auf manuellen Start

# A check's state in words: cancelled.
review-checks-state-cancelled = Abgebrochen

# The Checks tally, one part: how many checks fail. Parts are joined with ' · '.
review-checks-tally-failing = { $count } fehlgeschlagen

# The Checks tally, one part: how many checks are running.
review-checks-tally-running = { $count } laufen

# The Checks tally, one part: how many checks passed.
review-checks-tally-passed = { $count } bestanden

# The Checks tally, one part: how many checks were skipped.
review-checks-tally-skipped = { $count } übersprungen
# The Checks tally, one part: how many checks failed but are allowed to (GitLab).
review-checks-tally-warning = { $count } mit erlaubtem Fehler
# The Checks tally, one part: how many checks wait for someone to start them (GitLab manual jobs).
review-checks-tally-manual = { $count } manuell

# A check row's accessible name. $name is the check, $state its state in words.
# Same as English.
review-checks-check-label = { $name }: { $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names.
# Same as English.
review-checks-branches = { $forge ->
    [gitlab] !{ $number } · { $head } → { $base }
   *[other] #{ $number } · { $head } → { $base }
}

# The Checks tab when GitHub couldn't be asked: gh isn't installed. $since says since when, such as '4 min ago'.
review-checks-refresh-failed-unavailable = { $forge ->
    [gitlab] GitLab-Abfrage fehlgeschlagen: Die GitLab-CLI glab ist nicht installiert oder startet nicht. Erster Fehler { $since }; die Anzeige ist womöglich veraltet.
   *[other] GitHub-Abfrage fehlgeschlagen: Die GitHub CLI gh ist nicht installiert oder startet nicht. Erster Fehler { $since }; die Anzeige ist womöglich veraltet.
}

# The Checks tab when GitHub couldn't be asked: gh isn't signed in. $since says since when.
review-checks-refresh-failed-not-authenticated = { $forge ->
    [gitlab] GitLab-Abfrage fehlgeschlagen: glab ist nicht angemeldet; führen Sie den Befehl unten aus. Erster Fehler { $since }; die Anzeige ist womöglich veraltet.
   *[other] GitHub-Abfrage fehlgeschlagen: gh ist nicht angemeldet; führen Sie den Befehl unten aus. Erster Fehler { $since }; die Anzeige ist womöglich veraltet.
}

# The Checks tab when GitHub couldn't be asked: rate limited. $since says since when.
review-checks-refresh-failed-rate-limited = { $forge ->
    [gitlab] GitLab-Abfrage fehlgeschlagen: GitLab begrenzt die Anfragen. Erster Fehler { $since }; die Anzeige ist womöglich veraltet.
   *[other] GitHub-Abfrage fehlgeschlagen: GitHub begrenzt die Anfragen. Erster Fehler { $since }; die Anzeige ist womöglich veraltet.
}

# The Checks tab when GitHub couldn't be asked: gh failed. $since says since when.
review-checks-refresh-failed-failed = { $forge ->
    [gitlab] GitLab-Abfrage fehlgeschlagen: glab ist fehlgeschlagen, das Log von Ensemblr nennt den Grund. Erster Fehler { $since }; die Anzeige ist womöglich veraltet.
   *[other] GitHub-Abfrage fehlgeschlagen: gh ist fehlgeschlagen, das Log von Ensemblr nennt den Grund. Erster Fehler { $since }; die Anzeige ist womöglich veraltet.
}

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = Vercel-Vorschau öffnen

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = Netlify-Vorschau öffnen

# A row of the band's overflow menu: create a pull request. Keep it short.
review-checks-menu-create-pr = { $forge ->
    [gitlab] MR erstellen
   *[other] PR erstellen
}

# A row of the band's overflow menu: create a draft pull request. Keep it short.
review-checks-menu-create-draft-pr = { $forge ->
    [gitlab] MR-Entwurf erstellen…
   *[other] PR-Entwurf erstellen…
}
# A row of the band's overflow menu: create the pull request on its forge's site. Keep it short. $forge is github, gitlab or other.
review-checks-menu-create-pr-on-forge = { $forge ->
    [github] PR auf GitHub erstellen
    [gitlab] MR auf GitLab erstellen
   *[other] PR auf der Forge erstellen
}

# The branch facts: nothing is uncommitted.
review-checks-uncommitted-none = Alles committet

# The branch facts: how many files are uncommitted.
review-checks-uncommitted = { $count ->
    [one] { $count } Datei nicht committet
   *[other] { $count } Dateien nicht committet
}

# The merge summary when files conflict. $count is how many.
review-checks-merge-blocked-conflicts = { $count ->
    [one] Blockiert durch { $count } Datei mit Konflikt
   *[other] Blockiert durch { $count } Dateien mit Konflikt
}

# The merge summary when checks fail. $count is how many.
review-checks-merge-blocked-failing = { $count ->
    [one] Blockiert durch { $count } fehlgeschlagenen Check
   *[other] Blockiert durch { $count } fehlgeschlagene Checks
}

# The merge summary while checks run. $count is how many.
review-checks-merge-waiting = { $count ->
    [one] Wartet auf { $count } laufenden Check
   *[other] Wartet auf { $count } laufende Checks
}

# The merge summary when nothing blocks. $count is the commits ahead, $base the base branch.
review-checks-merge-merges = Mergt { $count ->
    [one] { $count } Commit
   *[other] { $count } Commits
} nach { $base }

# One item of the merge summary's second line: open todos. The items are joined with ' · ' and the first letter of the line is capitalised.
review-checks-merge-open-todos = { $count ->
    [one] { $count } offene Aufgabe
   *[other] { $count } offene Aufgaben
}

# One item of the merge summary's second line: unresolved comments.
review-checks-merge-unresolved-comments = { $count ->
    [one] { $count } ungelöster Kommentar
   *[other] { $count } ungelöste Kommentare
}

# The branch facts: the branch was never pushed.
review-checks-unpushed-never = Noch nicht gepusht

# The branch facts: nothing to push. $upstream is the upstream branch.
review-checks-unpushed-up-to-date = Auf dem Stand von { $upstream }

# The branch facts: commits not pushed. $count is how many, $upstream the upstream branch.
review-checks-unpushed = { $count ->
    [one] { $count } Commit nicht nach { $upstream } gepusht
   *[other] { $count } Commits nicht nach { $upstream } gepusht
}

# The branch against its base. $ahead and $behind are commit counts, $base is the base branch.
review-checks-against = { $ahead } voraus, { $behind } hinter { $base }

# A conflict's kind after its file: a merge or rebase is in progress.
review-checks-conflict-unmerged = Nicht gemergt

# A conflict's kind after its file: it conflicts with the base branch.
review-checks-conflict-with-base = Konflikt mit der Basis

# Who wrote a comment: the user.
review-checks-author-you = Sie

# Who wrote a comment: an agent whose Session has no name.
# Same as English.
review-checks-author-agent = Agent

# The Comments heading's count of unresolved threads.
review-checks-unresolved = { $count } ungelöst

# A fold's count row for checks that passed or were skipped.
review-checks-fold-passed = { $count } bestanden oder übersprungen

# A fold's count row for resolved threads.
review-checks-fold-resolved = { $count ->
    [one] { $count } gelöster Thread
   *[other] { $count } gelöste Threads
}
# A line under the Checks heading: the forge still shows the head from before a push, so these checks are the previous run's.
review-checks-previous-run = Vom vorherigen Lauf. Der neue Lauf ist noch nicht gemeldet.
# The merge request's approvals: it has all it needs (GitLab).
review-checks-approvals-approved = Genehmigt
# The merge request's approvals: how many are missing (GitLab). $count is zero when GitLab says it isn't approved without counting.
review-checks-approvals-missing = { $count ->
    [0] Noch nicht genehmigt
    [one] 1 Genehmigung fehlt
   *[other] { $count } Genehmigungen fehlen
}
# The merge request's approvals: GitLab didn't say how many are missing, so it is not known.
review-checks-approvals-unknown = Genehmigungen: unbekannt
# What GitLab says of a merge request's merge: the source branch has to be rebased.
review-checks-detail-needs-rebase = GitLab: Der Branch braucht einen Rebase
# What GitLab says of a merge request's merge: it is a draft.
review-checks-detail-draft = GitLab: Er ist ein Entwurf
# What GitLab says of a merge request's merge: its pipeline runs.
review-checks-detail-checks-running = GitLab: Die Pipeline läuft
# What GitLab says of a merge request's merge: the pipeline has to pass first.
review-checks-detail-checks-must-pass = GitLab: Die Pipeline muss zuerst erfolgreich sein
# What GitLab says of a merge request's merge: it needs approvals.
review-checks-detail-not-approved = GitLab: Er braucht Genehmigungen
# What GitLab says of a merge request's merge: a reviewer asked for changes.
review-checks-detail-changes-requested = GitLab: Ein Reviewer hat Änderungen angefordert
# What GitLab says of a merge request's merge: discussions are unresolved.
review-checks-detail-discussions-unresolved = GitLab: Diskussionen sind noch offen
# What GitLab says of a merge request's merge: a merge policy or an external check blocks it.
review-checks-detail-policy = GitLab: Eine Merge-Richtlinie oder ein externer Check blockiert ihn
# What GitLab says of a merge request's merge: it conflicts with its target.
review-checks-detail-conflict = GitLab: Er hat Konflikte mit seinem Ziel-Branch
# What GitLab says of a merge request's merge: it is still working it out.
review-checks-detail-checking = GitLab: Prüft noch, ob er gemergt werden kann
# What GitLab says of a merge request's merge: it can merge.
review-checks-detail-mergeable = GitLab: Er kann gemergt werden
# What GitLab says of a merge request's merge, in a status this version doesn't know. $status is GitLab's own spelling.
review-checks-detail-other = GitLab meldet: { $status }
