## The one-time Release cutover review: moving from Ensemblr 0.2.
# Title of the cutover review.
cutover-title = Von Ensemblr 0.2 umziehen
# Closes the review.
cutover-close = Jetzt nicht
# Copies the review as a text report.
cutover-copy-report = Bericht kopieren
# Button that runs the reviewed plan.
cutover-run = Anwenden
# Leaves a review with nothing left to run.
cutover-done = Fertig
# Shown while the old installation is scanned.
cutover-scanning = Prüft die vorhandene Installation…
# Shown while the plan runs.
cutover-applying = Verschiebt die geprüften Elemente…
# Headline when the plan is ready.
cutover-ready = Bereit zum Umzug
# Explains the ready plan.
cutover-ready-detail = Prüfen Sie den Plan unten, bevor Sie ihn anwenden. Wenn sich etwas ändert, prüfen Sie zuerst den neuen Plan.
# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 läuft noch
# Explains the blocked state.
cutover-blocked-detail = Beenden Sie Ensemblr 0.2 und stoppen Sie seinen Daemon. Prüfen Sie dann erneut.
# Headline when there is nothing to move.
cutover-empty = Nichts zu verschieben
# Explains the empty state.
cutover-empty-detail = Sie können diesen Plan anwenden, um die Prüfung für diesen Ordner abzuschließen.
# Headline when the scan failed.
cutover-failed = Ensemblr konnte die Prüfung nicht abschließen
# Headline after the plan ran.
cutover-applied = Umzug abgeschlossen
# Headline when everything was already moved.
cutover-repeated = Es wurden keine neuen Projekte, Workspaces oder Sitzungen übernommen.
# Button that scans again.
cutover-try-again = Erneut prüfen
# Why a ready plan can't run yet, beside its button.
cutover-only-release = Nur ein Release-Build kann den Umzug ausführen.
# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Wartet auf den Daemon von Ensemblr.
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

cutover-root-title = Ordner für Workspaces bestätigen

cutover-root-detail = Bestätigen Sie den Ordner, den Ensemblr 0.2 verwendet. Wenn Sie einen anderen Ordner wählen, verwendet 0.2 weiterhin den bisherigen Speicherort.

cutover-environment-root = Eine Umgebungsvariable legt diesen Ordner fest.

cutover-before-apply = Erst beim Anwenden ändert sich etwas. Die Datenbank von 0.2 und die Dateien Ihrer Workspaces bleiben unverändert. Beenden Sie 0.2 und stoppen Sie seinen Daemon, bevor Sie fortfahren.

cutover-linux-settings = Unter Linux verwenden beide Versionen von Ensemblr dieselbe Einstellungsdatei.

cutover-confirm-root = Ordner bestätigen

cutover-change-root = Anderen Ordner wählen

cutover-review-root = Ordner wechseln

cutover-root-missing = Ensemblr konnte diesen Ordner nicht finden. Stellen Sie ihn wieder her, bevor Sie ihn bestätigen.

cutover-root-changed = Dieser Ordner wurde beim Anwenden ersetzt. Bestätigen Sie ihn erneut und prüfen Sie den neuen Plan.

cutover-evidence = Ensemblr konnte einen Teil der 0.2-Installation nicht prüfen. Bestätigen Sie den Ordner, um zu prüfen, was übernommen werden kann.

cutover-review-again = Einige Änderungen können bereits wirksam sein. Sie können ohne Risiko erneut prüfen und den neuen Plan ansehen.

cutover-decline = Nicht mehr anbieten

cutover-decline-title = Diese Prüfung nicht mehr anbieten?

cutover-decline-detail = Sie können sie weiterhin im App-Menü oder in der Befehlspalette über „Von Ensemblr 0.2 umziehen…“ öffnen.

cutover-decline-confirm = Nicht mehr anbieten

cutover-cancel = Abbrechen

cutover-settings = Einstellungen

cutover-settings-shared = Ihre vorhandenen Einstellungen gelten bereits.

cutover-settings-run-later = Importierte Skripte, Befehle und Programmpfade können später ausgeführt werden. Prüfen Sie ihre Werte vor dem Anwenden.

cutover-settings-imported = Zu importierende Einstellungen

cutover-settings-kept = Bereits gesetzte Einstellungen

cutover-settings-skipped = Übersprungene Einstellungen

cutover-settings-managed = Verwaltete Einstellung. Richten Sie sie in dieser Version separat ein.

cutover-settings-invalid = Diese Version unterstützt diesen Wert nicht.

cutover-settings-conflict = Widerspricht einer bereits verwendeten Einstellung.

cutover-found-summary = { $projects } { $projects ->
        [one] Projekt
       *[other] Projekte
    } · { $workspaces } { $workspaces ->
        [one] Workspace
       *[other] Workspaces
    } · { $sessions } { $sessions ->
        [one] fortsetzbare Sitzung
       *[other] fortsetzbare Sitzungen
    }

cutover-outcome-summary = { $adopt } { $tense ->
        [applied] verschoben
       *[review] { $adopt ->
            [one] wird verschoben
           *[other] werden verschoben
        }
    } · { $present } schon vorhanden · { $skipped } in 0.2 belassen · { $omitted } nicht verschoben{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } weitere Art nicht verschoben, Anzahl unbekannt
       *[other] { " · " }{ $unknown } weitere Arten nicht verschoben, Anzahlen unbekannt
    }

cutover-settings-imported-done = Importierte Einstellungen

cutover-settings-skipped-done = Übersprungene Einstellungen
