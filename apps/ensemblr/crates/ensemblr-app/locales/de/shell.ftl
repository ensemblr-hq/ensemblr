## The shell's words: the title band, History, the empty and error states (phase 7, Builder A).

# The product's name, beside its mark when nothing else is named.
# Same as English.
shell-product = Ensemblr
# What the breadcrumb calls a view that isn't one Workspace. Case: workspace.
# Same as English.
shell-view-workspace = Workspace
# What the breadcrumb calls a view that isn't one Workspace. Case: board.
# Same as English.
shell-view-board = Board
# What the breadcrumb calls a view that isn't one Workspace. Case: history.
shell-view-history = Verlauf
# What the breadcrumb calls a view that isn't one Workspace. Case: linear.
# Same as English.
shell-view-linear = Linear
# What the breadcrumb calls a view that isn't one Workspace. Case: cutover.
shell-view-cutover = Prüfung
# What the breadcrumb calls a view that isn't one Workspace. Case: settings.
shell-view-settings = Einstellungen
# What the breadcrumb calls a view that isn't one Workspace. Case: onboarding.
shell-view-onboarding = Einrichtung
# A disabled command's tooltip: what it is, and why it can't run now.
# Same as English.
shell-disabled = { $label }: { $reason }
# The Linux title band's menu button.
shell-main-menu = Menü
# The welcome screen's line under the wordmark, with no Project yet.
shell-welcome-first = Coding-Agenten nebeneinander laufen lassen, jeder in seinem eigenen Worktree.
# The line with Projects but no Workspace shown.
shell-welcome-again = Wählen Sie in der Seitenleiste einen Workspace oder fügen Sie ein weiteres Projekt hinzu.
# The failure's action: connect again now.
shell-retry = Erneut versuchen
# The centre when the daemon can't be reached; the app keeps trying.
shell-unreachable = Der Ensemblr-Daemon ist nicht erreichbar.
# Unreachable next.
shell-unreachable-next = Ensemblr versucht es weiter und wartet länger zwischen den Versuchen, solange sich nichts ändert.
# The button that copies the path a refusal shows, and what it says once it has.
shell-copy-path = Pfad kopieren
# Path copied.
shell-path-copied = Kopiert.
# Said once a command is copied.
shell-copied = Kopiert
# The local history couldn't be opened: what the screen says.
shell-history-unreadable = Ensemblr kann seinen lokalen Verlauf nicht öffnen.
# History unreadable next.
shell-history-unreadable-next = Seine Datenbankdatei ist beschädigt oder nicht lesbar. „Wiederherstellungshilfe“ zeigt die Datei: Verschieben Sie sie beiseite und versuchen Sie es erneut, dann legt Ensemblr einen neuen, leeren Verlauf an. Ihre Repositories und deren Worktrees bleiben unverändert.
# Shows the database file in the file manager.
shell-recovery-help = Wiederherstellungshilfe
# The disclosure over the log's last lines.
# Same as English.
shell-details = Details
# Hide details.
shell-hide-details = Details ausblenden
# The buttons beside Retry when the daemon left a log: open it, and copy what the screen says with the log's end, to paste in a report.
shell-open-log = Log öffnen
# Copy diagnostics.
shell-copy-diagnostics = Diagnose kopieren
# Diagnostics copied.
shell-diagnostics-copied = Kopiert.
# The no-daemon screen as text: what it says, the log's path and end.
# Same as English.
shell-diagnostics = Log: { $display }
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-reason = Er meldete: { $why }. Beheben Sie das und versuchen Sie es erneut.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-forbidden-place-next = Beenden Sie Ensemblr, setzen Sie { $dirs } auf einen eigenen Ordner oder heben Sie die Einstellung auf, und öffnen Sie Ensemblr erneut.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-places-next = Prüfen Sie, ob HOME gesetzt ist und { $dirs } einen absoluten Pfad enthält, beenden Sie Ensemblr und öffnen Sie es erneut.
# The centre when the daemon speaks another protocol version.
shell-incompatible = Der laufende Daemon stammt aus einer anderen Ensemblr-Version.
# Incompatible next.
shell-incompatible-next = Stoppen Sie ihn mit diesem Befehl in einem Terminal und versuchen Sie es erneut. Ensemblr startet dann den passenden Daemon.
# The command that stops it. The app can't ask it to stop: it refuses this version's handshake.
# Same as English.
shell-stop-old-daemon = pkill -x ensemblr-daemon
# An archived Workspace's changes when it changed nothing.
shell-no-changes = Keine Änderungen
# The button that widens History back to every Project.
shell-every-project = Alle Projekte zeigen
# History with nothing archived.
shell-nothing-archived = Noch nichts archiviert
# Nothing archived line.
shell-nothing-archived-line = Archivierte Workspaces behalten Branch und Arbeit. Hier können Sie sie wiederherstellen.
shell-lock = Vor Sammellöschung sperren
shell-unlock = Entsperren
shell-locked-no-tick = Vor Sammellöschung gesperrt. Zum Auswählen entsperren.
# The box over History's rows, with none ticked.
shell-select-all = Alle auswählen
# The same box once some are ticked.
shell-selected = { $count } ausgewählt
# The button that deletes the ticked Workspaces, after asking.
shell-delete-selected = { $count } löschen
# Its dialog's title, for more than one; one alone asks as its row's Delete does.
shell-delete-many-title = { $count } Workspaces löschen?
# Its body.
shell-delete-many-body = Ihre archivierte Arbeit, Worktrees und angelegten Branches werden endgültig entfernt.

# The right panel's tab for the agents; keep it short.
shell-right-panel-tab-agents = Agenten
# The right panel's tab for every file in the Workspace; keep it short.
shell-right-panel-tab-all-files = Alle Dateien
# The right panel's tab for the changes; keep it short.
shell-right-panel-tab-changes = Änderungen
# The right panel's tab for the pull request's checks; keep it short.
# Same as English.
shell-right-panel-tab-checks = Checks
# The dock's tab that runs the setup script; keep it short.
# Same as English.
shell-dock-tab-setup = Setup
# The dock's tab that runs the run script; keep it short.
shell-dock-tab-run = Ausführen
# The dock's tab for a terminal; keep it short.
# Same as English.
shell-dock-tab-terminal = Terminal

# Why the daemon is down, in the no-daemon screen: it is the generic next step.
shell-down-log-says = Das Log nennt den Grund. Beheben Sie ihn und versuchen Sie es erneut.
# The no-daemon screen's headline when the daemon stopped as it started.
shell-down-stopped = Der Ensemblr-Daemon stoppte beim Start.
# What to do when Ensemblr couldn't run the daemon at all.
shell-down-not-run = Ensemblr konnte ihn nicht ausführen. Prüfen Sie, ob er installiert ist, und versuchen Sie es erneut.
# The no-daemon screen's headline when the daemon refused the folder it was given.
shell-down-forbidden-place = Der Daemon nutzt diesen Ordner nicht. Er gehört zu einem anderen Ensemblr-Kanal, zu Ensemblr 0.2 oder zu Concierge.
# The no-daemon screen's headline when something else sits where the daemon's socket goes.
shell-down-socket-occupied = Dort, wo der Socket des Daemons liegen soll, liegt etwas anderes.
# What to do when something else sits where the daemon's socket goes.
shell-down-socket-occupied-next = Verschieben oder löschen Sie es und versuchen Sie es erneut.
# The no-daemon screen's headline when the daemon couldn't listen on its socket.
shell-down-listen = Der Daemon konnte nicht auf seinem Socket lauschen.
# The no-daemon screen's headline when the daemon couldn't prepare one of its folders.
shell-down-directory = Der Daemon konnte einen seiner Ordner nicht vorbereiten.
# What to do when the daemon couldn't prepare one of its folders.
shell-down-directory-next = Das Log nennt Ordner und Fehler. Beheben Sie ihn und versuchen Sie es erneut.
# The no-daemon screen's headline when the daemon couldn't start watching files.
shell-down-watch = Der Daemon konnte die Dateiüberwachung nicht starten.
# The no-daemon screen's headline when the daemon couldn't read an environment variable.
shell-down-environment = Der Daemon konnte eine seiner Umgebungsvariablen nicht lesen.
# What to do when the daemon couldn't read an environment variable.
shell-down-environment-next = Das Log nennt die Variable. Korrigieren oder entfernen Sie sie, beenden Sie Ensemblr und öffnen Sie es erneut.
# The no-daemon screen's headline when the daemon couldn't work out where to keep its files.
shell-down-places = Der Daemon konnte nicht ermitteln, wo er seine Dateien ablegen soll.

# A Workspace with no changes against its Base branch, in the title band.
shell-changes-none = Noch keine Änderungen
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-files = { $files ->
        [one] { $files } Datei
       *[other] { $files } Dateien
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added = +{ $added } · { $files ->
        [one] { $files } Datei
       *[other] { $files } Dateien
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-removed = −{ $removed } · { $files ->
        [one] { $files } Datei
       *[other] { $files } Dateien
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added-removed = +{ $added } −{ $removed } · { $files ->
        [one] { $files } Datei
       *[other] { $files } Dateien
    }
# History's title line: how many Workspaces are archived.
shell-archived = { $count ->
        [one] { $count } archivierter Workspace
       *[other] { $count } archivierte Workspaces
    }
# History's title line narrowed to one Project.
shell-archived-in = { $count ->
        [one] { $count } archivierter Workspace in { $project }
       *[other] { $count } archivierte Workspaces in { $project }
    }
