## The one-time Release cutover review: moving from Ensemblr 0.2.
# Title of the cutover review.
cutover-title = Von Ensemblr 0.2 umziehen
# Closes the review.
cutover-close = Schließen
# Copies the review as a text report.
cutover-copy-report = Bericht kopieren
# Button that runs the reviewed plan.
cutover-run = Umzug starten
# Leaves a review with nothing left to run.
cutover-done = Fertig
# Shown while the old installation is scanned.
cutover-scanning = Prüft die vorhandene Installation…
# Shown while the plan runs.
cutover-applying = Verschiebt die geprüften Elemente…
# Headline when the plan is ready.
cutover-ready = Bereit zum Umzug
# Explains the ready plan.
cutover-ready-detail = Prüfen Sie jedes Element unten. „Umzug starten“ führt genau diesen Plan aus. Ändert sich die Quelle, stoppt Ensemblr vor dem Schreiben.
# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Beenden Sie Ensemblr 0.2, bevor Sie fortfahren.
# Explains the blocked state.
cutover-blocked-detail = Ensemblr prüft erneut, sobald die ältere App und ihr Daemon gestoppt sind.
# Headline when there is nothing to move.
cutover-empty = Nichts zu verschieben
# Explains the empty state.
cutover-empty-detail = In den Ordnern von Ensemblr 0.2 wurden keine Projekte, Workspaces oder fortsetzbaren Sitzungen gefunden.
# Headline when the scan failed.
cutover-failed = Ensemblr konnte die vorhandene Installation nicht prüfen.
# Headline after the plan ran.
cutover-applied = Umzug abgeschlossen
# Headline when everything was already moved.
cutover-repeated = Alles war schon vorhanden
# Button that scans again.
cutover-try-again = Erneut prüfen
# Why a ready plan can't run yet, beside its button.
cutover-only-release = Nur ein Release-Build kann den Umzug ausführen.
# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Wartet auf den Daemon von Ensemblr.
# How to go back to Ensemblr 0.2 after cutover.
cutover-rollback = Die Dateien von Ensemblr 0.2 liegen noch dort, wo sie waren. Zum Zurückwechseln beenden Sie dieses Ensemblr und öffnen 0.2 erneut.
# The place items move from; a product name.
# Same as English.
cutover-source = Ensemblr 0.2
# The place items move to: this Release build; a channel name.
# Same as English.
cutover-destination = Release
# Summary row label.
cutover-projects = Projekte
# Summary row label.
# Same as English.
cutover-workspaces = Workspaces
# Summary row label.
cutover-sessions = Fortsetzbare Sitzungen
# Summary row label: items left behind.
cutover-skipped = In Ensemblr 0.2 belassen
# Summary row label: kinds of data that are not moved.
cutover-not-migrated = Nicht verschoben
# A row's verdict before a run: the item will be moved.
cutover-adopt = Wird verschoben
# A row's verdict once cutover ran.
cutover-adopted = Verschoben
# A row's verdict: the item is already here.
cutover-already-present = Schon vorhanden
# The summary's labels, read after their number: "3 will move".
cutover-already-present-count = schon vorhanden
cutover-skipped-count = in 0.2 belassen
# The summary's two rows: what the scan found, and what happens to it.
cutover-found = Gefunden
cutover-outcome = Ergebnis
cutover-not-migrated-count = nicht verschoben
# The summary's label for moved items, after a run: "3 moved".
cutover-adopt-count-moved = verschoben
# The summary's label for items that will move, before a run: "3 will move".
cutover-adopt-count-will = werden verschoben
# The noun after a number of Projects in the summary; singular.
cutover-project-one = Projekt
# The noun after a number of Projects in the summary; plural.
cutover-project-other = Projekte
# The noun after a number of Workspaces in the summary; singular.
# Same as English.
cutover-workspace-one = Workspace
# The noun after a number of Workspaces in the summary; plural.
# Same as English.
cutover-workspace-other = Workspaces
# The noun after a number of resumable Sessions in the summary; singular.
cutover-session-one = fortsetzbare Sitzung
# The noun after a number of resumable Sessions in the summary; plural.
cutover-session-other = fortsetzbare Sitzungen
# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = { $projects } { $projects ->
        [one] Projekt
       *[other] Projekte
    }, { $workspaces } { $workspaces ->
        [one] Workspace
       *[other] Workspaces
    } und { $sessions } { $sessions ->
        [one] fortsetzbare Sitzung
       *[other] fortsetzbare Sitzungen
    } verschoben.
# A kind of data cutover doesn't move.
cutover-not-migrated-board = Board-Spalten und -Reihenfolge
cutover-not-migrated-pins = Angeheftete Workspaces
cutover-not-migrated-chat-tabs = Offene Chat-Tabs und ihre Reihenfolge
cutover-not-migrated-ui-preferences = Fenster- und Oberflächeneinstellungen
# One kind of data not moved, whose count Ensemblr 0.2 never kept; singular. Shown after a number of kinds.
cutover-not-counted-one = weitere Art nicht verschoben, Anzahl unbekannt
# The same, plural.
cutover-not-counted-other = weitere Arten nicht verschoben, Anzahlen unbekannt
# A row's count when Ensemblr 0.2 kept none.
cutover-observed-unknown = In Ensemblr 0.2 nicht gezählt
# A row's count in Ensemblr 0.2. { $count } is a number.
cutover-observed-count = { $count } in Ensemblr 0.2 gefunden
# Why an item is left in Ensemblr 0.2.
cutover-skip-unsafe-path = Unsicherer Pfad
cutover-skip-missing = Pfad existiert nicht mehr
cutover-skip-not-directory = Ordner erwartet
cutover-skip-not-repository = Kein unterstütztes Git-Repository
cutover-skip-broken-worktree = Defekter Git-Worktree
cutover-skip-branch-collision = Branch wird schon von einem anderen Workspace genutzt
cutover-skip-session-collision = Sitzung gehört schon zu einem anderen Workspace
cutover-skip-malformed-config = Konfiguration ließ sich nicht sicher lesen
# A Harness's name; product names, keep as is.
# Same as English.
cutover-harness-claude-code = Claude Code
# Same as English.
cutover-harness-codex = Codex
# Same as English.
cutover-harness-pi = Pi
cutover-harness-fake = Test-Agent
# A skipped item 0.2's files don't name.
cutover-unreadable-item = Unlesbares Element
