## Issue pickup in Repository → Scripts (ADR 0275): its rows, its Add and Edit dialog, the ready marker's menu and a run's record. Tracker names, branches, Workspace names, spans and file names stay as written.

# The section's title.
pickup-title = Issue-Übernahme
# What the section is for.
pickup-intro = Startet Agenten für bereite Issues.
pickup-empty = Dieses Projekt übernimmt keine Issues.
pickup-loading = Übernahmen werden gelesen …
# Button that opens the dialog for a new pickup.
pickup-add = Übernahme hinzufügen
pickup-edit = Bearbeiten
# Menu item of a row.
pickup-remove = Entfernen…
# Menu item on a pickup the Workspace removes: puts the block back.
pickup-keep = Behalten
# Button that opens the menu of statuses and labels.
pickup-choose = Wählen
# Tooltip of a row's ⋯ button.
pickup-more = Mehr
# A refused write: somebody else changed settings.toml meanwhile.
pickup-file-changed = Die Datei hat sich seit dem Lesen geändert, daher wurde nichts gespeichert. Nehmen Sie die Änderung erneut vor.
pickup-file-unwritable = Nichts wurde gespeichert. Dabei ginge etwas in settings.toml verloren, ändern Sie die Datei also selbst.

# The card of teams and projects whose issues are picked up.
pickup-scope-title = Issues aus
pickup-scope-linear-teams = Linear-Teams
pickup-scope-linear-teams-hint = Legt auch fest, welche Linear-Issues der Backlog hier zeigt.
pickup-scope-linear-teams-all = Alle Teams dieser Projekte
pickup-scope-linear-projects = Linear-Projekte
pickup-scope-linear-projects-all = Alle Projekte dieser Teams
pickup-scope-kaneo-projects = Kaneo-Projekte
# A list of teams or projects with nothing in it. $tracker is Linear or Kaneo.
pickup-scope-none = Keine: Issues aus { $tracker } werden nicht übernommen
pickup-scope-add-team = Team hinzufügen
pickup-scope-add-linear-project = Linear-Projekt hinzufügen
pickup-scope-add-kaneo-project = Kaneo-Projekt hinzufügen
# Tooltip of a chip's × button. $name is the team or project.
pickup-scope-remove-tip = { $name } entfernen
# Under a list that the Workspace changes. $entries is the list on the base branch.
pickup-scope-merged = Auf dem Basis-Branch: { $entries }
pickup-scope-merged-none = Auf dem Basis-Branch: keine
# Under a list of the file that isn't used, because the user picked links for the tracker in Repository → Issues. $tracker is Linear or Kaneo.
pickup-scope-picked = Nicht verwendet: Stattdessen gilt die Auswahl für { $tracker } unter { settings-pane-issues }.
pickup-scope-from-app = Ausgewählt unter { settings-pane-issues }.
# Tooltip of a chip no connected account knows.
pickup-scope-unknown = Kein verbundenes Konto kennt diesen Eintrag.
# Same as English.
pickup-scope-repository = Repository

# Before the ready status or label of a row, which follows it.
pickup-row-marked = Issues mit Markierung
# $active is how many picked-up Sessions are at work, $limit how many are allowed.
pickup-row-at-work = { $active } von { $limit } arbeiten
# $limit is the most Sessions at once, 1 to 10.
pickup-row-at-most = Höchstens { $limit } gleichzeitig
pickup-row-batched = Eine Sitzung für alle bereiten Issues
pickup-row-unbatched = Eine Sitzung je Issue
# $ago is a span such as 4m. $started and $left are counts of issues.
pickup-row-latest = Zuletzt vor { $ago }: { $started } gestartet, { $left } ausgelassen
# $ago is a span such as 4m.
pickup-row-latest-none = Zuletzt vor { $ago }: kein Issue war bereit
pickup-row-latest-checked = Zuletzt vor { $ago }: Archivierung geprüft
pickup-row-changed = Status oder Prompt hat sich seit dem Einschalten geändert. Prüfen Sie beides und schalten Sie die Übernahme erneut ein.
# Under a pickup that is off because what is picked under Repository → Issues is no longer what it was when the user turned it on.
pickup-row-links-changed = Die Auswahl unter { settings-pane-issues } hat sich seit dem Einschalten geändert. Prüfen Sie sie und schalten Sie die Übernahme erneut ein.
pickup-repository-changed = Beim Einschalten kamen die Issues aus { $approved }. Jetzt kommen sie aus { $now }. Schalten Sie die Übernahme erneut ein, um das zu übernehmen.
pickup-repository-gone = Beim Einschalten kamen die Issues aus { $approved }. Jetzt wird kein Repository gelesen. Schalten Sie die Übernahme erneut ein.
pickup-repository-new = Beim Einschalten wurde kein Repository gelesen. Jetzt kommen die Issues aus { $now }. Schalten Sie die Übernahme erneut ein, um das zu übernehmen.
pickup-row-not-merged = Nicht gemergt
# Over the keys the Workspace changes. $branch is the Workspace's branch.
pickup-row-after-merge = Nach dem Merge von { $branch }:
# A pickup the Workspace removes. $branch is its branch.
pickup-row-removed = { $branch } entfernt sie. Bis zum Merge läuft sie weiter.
# Tooltip of the switch of a pickup that isn't merged.
pickup-row-switch-not-merged = Zuerst mergen: Nur was auf dem Basis-Branch steht, läuft.

pickup-skip-linear = Linear-Issues werden nicht übernommen: Geben Sie mindestens ein Team oder Projekt an.
pickup-skip-kaneo = Kaneo-Issues werden nicht übernommen: Geben Sie mindestens ein Projekt an.
# $tracker is Linear or Kaneo. The pick made in Repository → Issues is damaged on that Machine.
pickup-skip-links-unreadable = Issues aus { $tracker } werden nicht übernommen: Die Auswahl unter { settings-pane-issues } ist nicht lesbar.
# $key is a Linear team's key.
pickup-skip-team-ambiguous = { $key } bezeichnet ein Team in mehreren Linear-Organisationen und wird übersprungen. Wählen Sie das richtige Team aus der Liste.
# $key is a Kaneo project's key.
pickup-skip-project-ambiguous = { $key } bezeichnet ein Projekt in mehreren Kaneo-Organisationen und wird übersprungen. Wählen Sie das richtige Projekt aus der Liste.
pickup-forge-unknown = Die Forge des Repositorys ließ sich nicht bestimmen. Wenn Sie nur Linear oder Kaneo nutzen, setzen Sie git.forge = "none".
pickup-skip-unknown-link = Kein verbundenes { $tracker }-Konto kennt { $name }, deshalb wird daraus kein Issue übernommen.
pickup-skip-unknown-marker = Es gibt kein Label und keinen offenen Status namens { $marker } ({ $trackers }), deshalb ist kein Issue bereit.

pickup-form-add-title = Issue-Übernahme hinzufügen
# $name is the pickup.
pickup-form-edit-title = { $name } bearbeiten
# Same as English.
pickup-form-name = Name
pickup-form-status = Bereit-Status
pickup-form-label = Bereit-Label
pickup-form-status-or-label = Bereit-Status oder -Label
# Same as English.
pickup-form-prompt = Prompt
pickup-form-prompt-hint = Der Link zum Issue wird danach angefügt.
# Field label: how often it looks for issues.
pickup-form-every = Alle
# Field label: the most Sessions at once.
pickup-form-at-most = Höchstens
# After the At most field.
pickup-form-at-most-unit = Issues gleichzeitig
pickup-form-at-most-unit-batched = Sitzungen gleichzeitig
pickup-form-batch = Bereite Issues zusammen bearbeiten
pickup-form-batch-help = Eine Sitzung übernimmt alle bereiten Issues, höchstens { $count } auf einmal.
# $workspace is the Workspace whose settings.toml is written.
pickup-form-saved-in = In { $workspace } gespeichert. Gilt, sobald dieser Branch gemergt ist.
pickup-form-turns-off = Wird beim Merge ausgeschaltet, bis Sie sie erneut einschalten.
pickup-form-stale = Die Datei hat sich seit dem Öffnen dieses Dialogs geändert. Schließen und neu öffnen.
pickup-form-add = Hinzufügen
pickup-form-save = Speichern
pickup-form-saving = Speichert…

pickup-problem-name = Verwenden Sie höchstens 64 Buchstaben, Ziffern und Bindestriche.
pickup-problem-name-taken = Eine andere Automatisierung hat diesen Namen.
pickup-problem-marker = Geben Sie den Status oder das Label ein.
pickup-problem-prompt = Geben Sie einen Prompt ein.
pickup-problem-goal = Ein Prompt darf kein /goal-Befehl sein. Ein Ziel können nur Sie setzen.
pickup-problem-every = Geben Sie eine ganze Zahl und s, m oder h ein, etwa 15m.
pickup-problem-every-short = Das kürzeste Intervall ist 1m.
pickup-problem-at-most = Geben Sie eine Zahl von 1 bis 10 ein.

# A group of the ready marker's menu. $forge is GitHub or GitLab.
pickup-choices-labels = Labels aus { $forge }
pickup-choices-reading = Status werden gelesen …
pickup-choices-reading-labels = Labels werden gelesen …
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-choices-failed = { $tracker } lässt sich gerade nicht lesen. Sie können den Namen trotzdem eingeben.
pickup-choices-no-team = Geben Sie zuerst ein Team an.
pickup-choices-no-project = Geben Sie zuerst ein Projekt an.
# $tracker is Linear or Kaneo. Every link was removed under Repository → Issues, which counts instead of the file.
pickup-choices-none-picked = Issues aus { $tracker } werden nicht übernommen: Unter { settings-pane-issues } ist nichts ausgewählt.
pickup-choices-no-status = { $tracker } hat keinen offenen Status mit diesem Namen.
pickup-choices-no-label = { $tracker } hat kein Label mit diesem Namen.
# $teams is a list of team or project keys.
pickup-choices-partly = Nicht in jedem Team: fehlt in { $teams }.
pickup-choices-partly-projects = Nicht in jedem Projekt: fehlt in { $projects }.

pickup-remove-title = { $name } entfernen?
# $workspace is the Workspace whose settings.toml is written.
pickup-remove-body = Wird aus der settings.toml von { $workspace } entfernt. Die Übernahme läuft bis zum Merge dieses Branches weiter.
pickup-remove-body-unmerged = Wird aus der settings.toml von { $workspace } entfernt.
pickup-remove-ok = Entfernen

pickup-run-show = Lauf anzeigen
# $name is the pickup.
pickup-run-title = Letzter Lauf von { $name }
pickup-run-started = Gestartet
pickup-run-left-out = Ausgelassen
# A reason issues were left out; their identifiers follow it.
pickup-run-taken = Hat bereits einen Workspace
pickup-run-over-limit = Über dem Limit
# $reason says why.
pickup-run-not-created = Workspace wurde nicht erstellt: { $reason }
pickup-run-interrupted = Vor dem Start gestoppt
# After the first identifiers of a long list.
pickup-run-more = und { $count } weitere
pickup-run-more-left-out = { $count ->
        [one] { $count } weiteres Issue wurde ausgelassen.
       *[other] { $count } weitere Issues wurden ausgelassen.
    }
pickup-run-none-ready = Kein Issue war bereit.
pickup-run-archive-check = Es wurde geprüft, ob fertige Workspaces archiviert werden können. Neue Issues warten auf das Intervall.
pickup-run-looking = Bereite Issues werden gesucht …
# After an issue whose agent never started. $reason says why.
pickup-run-not-started = Agent wurde nicht gestartet: { $reason }
pickup-run-starting = Agent wird gestartet …
# Where an issue's Workspace name would be once it is gone.
pickup-run-gone = Workspace entfernt
pickup-run-archived = { $workspace } (archiviert)
pickup-run-not-connected = Dort nicht bei { $tracker } angemeldet.
pickup-run-truncated = { $tracker } hat mehr Issues, als ein Lauf liest.
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-run-unread = { $tracker } konnte nicht gelesen werden.
# $tool is gh or glab.
pickup-run-unread-missing = { $tracker } konnte nicht gelesen werden: { $tool } ist nicht installiert.
pickup-run-unread-signed-out = { $tracker } konnte nicht gelesen werden: { $tool } ist nicht angemeldet.
pickup-run-unread-limited = { $tracker } konnte nicht gelesen werden: Anfragen werden begrenzt.