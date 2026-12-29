## Every word of a Project's automations (ADR 0250): the section's rows, their refusals and the lines that name an automation elsewhere.

# The Automations section's title.
automations-title = Automatisierungen

# What the section is for, under its title.

# The Project declares no automation.

# The automations are on their way.
automations-loading = Automatisierungen werden gelesen …

# An automation that has no run to show yet.
automations-never-ran = Noch nicht gelaufen

# An automation's command changed while the section was open. $name is the automation.
automations-notice-changed = { $name } hat sich geändert, während die Seite offen war. Was jetzt ausgeführt wird, steht da; prüfen Sie es, bevor Sie einschalten.

# The Project's automation checkout couldn't be updated. $reason is the daemon's reason.
automations-fetch-error = Die neuesten Einstellungen ließen sich nicht vom Git-Remote abrufen: { $reason }. Bis das gelingt, startet nichts Neues. Die Zeilen zeigen die zuletzt gelesene Fassung.

# How often an automation fires. $every is a span such as 15m.
automations-every = Alle { $every }

# How long a run may take before it is stopped. $timeout is a span such as 1h.
automations-timeout = Bricht nach { $timeout } ab

# State chip: the automation is off.

# State chip: the automation is on.

# State chip: the declared command is not the one that was turned on.

# State chip: the latest run failed.

# Why a changed automation does not run.

# When the next run is due. $span is the time from now, such as 12m.

# A run's outcome: waiting in the Compute queue.
automations-outcome-queued = In der Warteschlange

# A run's outcome: running now.
automations-outcome-running = Läuft

# A run's outcome: it succeeded.
automations-outcome-succeeded = Erfolgreich

# A run's outcome: it failed.
automations-outcome-failed = Fehlgeschlagen

# A run's outcome: it ran out of time.
automations-outcome-timed-out = Zeitlimit erreicht

# A run's outcome: it was cancelled.
automations-outcome-cancelled = Abgebrochen

# A run's outcome: the checkout couldn't be fetched, so nothing ran.
automations-outcome-fetch-failed = Abruf fehlgeschlagen

# The latest run. $outcome is its outcome, $span how long ago, such as 3h.
automations-last-run = { $outcome } vor { $span }

# The latest run, with the code its command exited with. $outcome, $span, $code.
automations-last-run-exit = { $outcome } vor { $span } · Exit { $code }

# The switch's label and tooltip. $name is the automation.
automations-switch = { $name } in seinem Intervall ausführen

# Opens the latest run's log.

# Runs an automation now.
automations-run-now = Jetzt ausführen

# Run now's tooltip while it can run.

# Run now's tooltip while the automation is off.

# Run now's tooltip while the command changed.

# Run now's tooltip while a run holds the Project.
automations-run-now-busy = Ein Lauf blockiert dieses Projekt. Warte, bis er endet.

# The log is on its way.
automations-log-loading = Log wird gelesen …

# The run wrote nothing.
automations-log-empty = Der Lauf hat nichts geschrieben.

# Only the end of the log is shown.
automations-log-truncated = Das Log ist gekürzt: Nur sein Ende wird gezeigt.

# Closes the log panel.
automations-log-close = Schließen

# What a Session an automation's run started says of its start. $name is the automation.
automations-started-by = Gestartet von der Automatisierung { $name }

# What a compute-queue job of an automation is for, in place of a Workspace's name.
automations-job-place = Automatisierung { $project }/{ $automation }

# The title of a compute-queue job of an automation, in place of the label a Workspace job carries.
automations-job-title = Automatisierung { $automation }

# The daemon refused: no such automation. $name.
automations-failure-unknown = Eine Automatisierung { $name } ist nicht deklariert.

# The daemon refused: the automation checkout isn't ready. $reason.
automations-failure-no-checkout = Der Automatisierungs-Checkout des Projekts ist nicht bereit: { $reason }

# The daemon refused: the command changed since it was shown. $name.
automations-failure-command-changed = { $name } hat sich geändert, seit es angezeigt wurde.
automations-failure-repository-unknown = { $name } wurde nicht eingeschaltet, weil nicht feststellbar ist, welches Repository gelesen würde. { $reason }

# The daemon refused: the automation is off. $name.
automations-failure-off = { $name } ist aus. Schalten Sie sie zuerst ein.

# The daemon refused: the command changed since it was turned on. $name.
automations-failure-changed = Was { $name } ausführt, hat sich geändert, seit sie eingeschaltet wurde. Schalten Sie sie erneut ein.

# The daemon refused: a run holds the Project. $running is the automation that runs.
automations-failure-busy = Ein Lauf von { $running } blockiert dieses Projekt. Warte, bis er endet.

# The daemon refused: no such run.
automations-failure-unknown-run = Dieser Lauf existiert nicht mehr.

# The daemon refused: its store of automations failed.
automations-failure-store-failed = Ensemblr konnte den Zustand der Automatisierungen nicht lesen oder schreiben.

# Run now's tooltip and refusal: another Machine runs automations. $machine is it.
automations-held-elsewhere = Läuft nur auf { $machine }.
automations-held-repository-unreadable = { $machine } kann das Git-Remote dieses Repositorys nicht lesen. Prüfen Sie dort den Klon.
automations-held-unknown-work = Auf { $machine } ist noch der Workspace { $workspace } einer Übernahme offen, und welche Issues er hält, lässt sich dort nicht lesen. Archivieren Sie diesen Workspace oder klonen Sie sein Repository neu, falls es fehlt.

# The same, and a switch's tooltip: no Machine is chosen.
automations-held-none = Wählen Sie zuerst den Rechner, der Automatisierungen ausführt.

# Run now's tooltip and refusal: the selected Machine waits. $stopping are the names.
automations-held-waiting = Wartet, bis { $stopping } angehalten ist.

# Run now's tooltip and refusal: the Machine hasn't asked its Fleet yet.
automations-held-asking = Er fragt zuerst die Flotte. Versuchen Sie es gleich noch einmal.

# Run now's tooltip and refusal: the Machine is leaving its Fleet.
automations-held-leaving = Dieser Rechner verlässt gerade seine Flotte.

# Run now's tooltip and refusal, the selected Machine's row and the Fleet's card: members don't admit it. $machine is the selected one, $machines the members.
automations-held-turned-away = { $machine } wird von { $machines } nicht hereingelassen und startet deshalb keine Automatisierung. Prüfen Sie auf { $machines }, ob { $machine } aus der Flotte entfernt wurde. Einen Rechner, der nicht mehr zurückkommt, können Sie aus der Flotte entfernen.

# The daemon refused: the selection changed while the question was open.
automations-failure-selection-changed = Die Wahl hat sich inzwischen geändert, deshalb ist nichts passiert.

# The daemon refused: the key names no member.
automations-failure-not-a-member = Dieser Rechner ist nicht mehr in Ihrer Flotte.

# Why nothing starts: $repository, on $machine, takes the same issues. $source is the kind of what they share and $name its name.
automations-held-shared = { $source ->
        [linear-team] { $repository } auf { $machine } nimmt Issues aus demselben Linear-Team, { $name }. Beide müssen auf demselben Rechner laufen.
        [linear-project] { $repository } auf { $machine } nimmt Issues aus demselben Linear-Projekt, { $name }. Beide müssen auf demselben Rechner laufen.
        [kaneo] { $repository } auf { $machine } nimmt Issues aus demselben Kaneo-Projekt, { $name }. Beide müssen auf demselben Rechner laufen.
       *[forge] { $repository } auf { $machine } nimmt ebenfalls Issues aus { $name }. Beide müssen auf demselben Rechner laufen.
    }
