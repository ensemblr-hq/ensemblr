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
cutover-applying = Wird hinzugefügt…
# Headline when the plan is ready.
cutover-ready = Bereit zum Hinzufügen
# Explains the ready plan.
cutover-ready-detail = Prüfen Sie den Plan unten, bevor Sie ihn anwenden. Wenn sich etwas ändert, prüfen Sie zuerst den neuen Plan.
# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 läuft noch
# Explains the blocked state.
cutover-blocked-detail = Beenden Sie Ensemblr 0.2. Prüfen Sie dann erneut.
# Headline when there is nothing to move.
cutover-empty = Nichts hinzuzufügen
# Explains the empty state.
cutover-empty-detail = Sie können diesen Plan anwenden, um die Prüfung für diesen Ordner abzuschließen.
# Headline when the scan failed.
cutover-failed = Ensemblr konnte die Prüfung nicht abschließen
# Headline after the plan ran.
cutover-applied = Prüfung abgeschlossen
# Headline when everything was already moved.
cutover-repeated = Es wurden keine neuen Projekte, Workspaces oder Sitzungen übernommen.
# Button that scans again.
cutover-try-again = Erneut prüfen
# Why a ready plan can't run yet, beside its button.
cutover-only-release = Das geht nur mit einer installierten Version von Ensemblr.
# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Wartet auf den Daemon von Ensemblr.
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
cutover-not-migrated = Nicht übernommen
# A row's verdict before a run: the item will be moved.
cutover-adopt = Wird hinzugefügt
# A row's verdict once cutover ran.
cutover-adopted = Hinzugefügt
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
    } hinzugefügt.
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

# Heading for confirming the suggested root folder.
cutover-root-title = Stammordner bestätigen

# Why the folder needs confirmation.
cutover-root-detail = Bestätigen Sie den Ordner, den Ensemblr 0.2 verwendet. Wenn Sie einen anderen Ordner wählen, verwendet 0.2 weiterhin den bisherigen Speicherort.

# Explains why the folder picker is unavailable.
cutover-environment-root = Eine Umgebungsvariable legt diesen Ordner fest.

# What Apply changes and what to close before continuing.
cutover-before-apply = Erst beim Anwenden ändert sich etwas. Die Datenbank von 0.2 und die Dateien Ihrer Workspaces bleiben unverändert. Beenden Sie Ensemblr 0.2, bevor Sie fortfahren.

# Explains which root Ensemblr uses after Apply.
cutover-root-after-apply = Nach dem Anwenden verwendet Ensemblr diesen Ordner als Stammordner, auch wenn nichts zu importieren ist.
cutover-fixed-root-recovery = Ensemblr kann diesen Stammordner nicht verwenden. Ändere die Umgebungsvariable, die ihn festlegt, und starte Ensemblr und seinen Daemon neu.

# Confirms the proposed folder and checks it.
cutover-confirm-root = Ordner bestätigen

# Opens the folder picker.
cutover-change-root = Anderen Ordner wählen

# Returns to the root selection step.
cutover-review-root = Ordner wechseln

# The proposed folder does not exist.
cutover-root-missing = Ensemblr konnte diesen Ordner nicht finden. Stellen Sie ihn wieder her, bevor Sie ihn bestätigen.

# The confirmed folder was replaced during Apply.
cutover-root-changed = Dieser Ordner wurde beim Anwenden ersetzt.

# Some evidence about the old installation could not be read.
cutover-evidence = Ensemblr konnte einen Teil der 0.2-Installation nicht prüfen. Bestätigen Sie den Ordner, um zu prüfen, was übernommen werden kann.

# Recovery when some of the requested changes may already be in place.
cutover-review-again = Einige Änderungen können bereits wirksam sein. Sie können ohne Risiko erneut prüfen und den neuen Plan ansehen.
cutover-root-interrupted = Einige Änderungen wurden möglicherweise bereits übernommen. Bestätigen Sie den Ordner und prüfen Sie den neuen Plan. Beenden Sie Ensemblr 0.2, bevor Sie fortfahren. Die Datenbank von 0.2 und die Dateien Ihrer Workspaces bleiben unverändert.

# Opens the confirmation for turning off future offers.
cutover-decline = Nicht mehr anbieten

# Heading of the permanent decline confirmation.
cutover-decline-title = Diese Prüfung nicht mehr anbieten?

# Explains how to open the review manually after declining.
cutover-decline-detail = Sie können sie weiterhin im App-Menü oder in der Befehlspalette über „Von Ensemblr 0.2 umziehen…“ öffnen.

# Turns off future offers.
cutover-decline-confirm = Nicht mehr anbieten

# Closes the permanent decline confirmation.
cutover-cancel = Abbrechen

# Heading of the settings section.
cutover-settings = Einstellungen

# The same settings file is already in use.
cutover-settings-shared = Beide Versionen verwenden dieselbe Einstellungsdatei. Deine vorhandenen Einstellungen gelten bereits.
cutover-settings-source = Einstellungsdatei in Ensemblr 0.2
cutover-settings-destination = Einstellungsdatei in dieser Version

# Explains why imported executable settings need review.
cutover-settings-run-later = Importierte Skripte, Befehle und Programmpfade können später ausgeführt werden. Prüfen Sie ihre Werte vor dem Anwenden.

# Heading for settings that will be imported.
cutover-settings-imported = Zu importierende Einstellungen

# Heading for settings already set in the destination.
cutover-settings-kept = Bereits gesetzte Einstellungen

# Heading for settings the plan will skip.
cutover-settings-skipped = Übersprungene Einstellungen

# A managed setting needs separate setup.
cutover-settings-managed = Verwaltete Einstellung. Richten Sie sie in dieser Version separat ein.

# This version cannot use the value.
cutover-settings-invalid = Diese Version unterstützt diesen Wert nicht.

# An existing setting conflicts with the proposed value.
cutover-settings-conflict = Widerspricht einer bereits verwendeten Einstellung.

# Counts of Projects, Workspaces and resumable Sessions found.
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

# Counts by outcome before or after Apply.
cutover-outcome-summary = { $adopt } { $tense ->
        [applied] hinzugefügt
       *[review] { $adopt ->
            [one] wird hinzugefügt
           *[other] werden hinzugefügt
        }
    } · { $present } schon vorhanden · { $skipped } in 0.2 belassen · { $omitted } nicht übernommen{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } weitere Art nicht übernommen, Anzahl unbekannt
       *[other] { " · " }{ $unknown } weitere Arten nicht übernommen, Anzahlen unbekannt
    }

# Heading for settings imported by Apply.
cutover-settings-imported-done = Importierte Einstellungen

# Heading for settings skipped by Apply.
cutover-settings-skipped-done = Übersprungene Einstellungen
