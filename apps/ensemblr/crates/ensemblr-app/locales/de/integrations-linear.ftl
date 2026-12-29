## Linear's view, account and failure words.
# What `failure` says. Case: linear-client-id-missing.
integrations-linear-failure-linear-client-id-missing = Für diesen Build ist keine Linear-App konfiguriert.
# What `failure` says. Case: linear-not-connected.
integrations-linear-failure-linear-not-connected = Verbinden Sie Linear, um seine Issues zu sehen.
# What `failure` says. Case: linear-reconnect-required.
integrations-linear-failure-linear-reconnect-required = Melden Sie sich bei diesem Linear-Konto erneut an.
# What `failure` says. Case: linear-ambiguous-account.
integrations-linear-failure-linear-ambiguous-account = Dieses Issue gibt es in mehr als einer Organisation. Wählen Sie eine Organisation.
# What `failure` says.
integrations-linear-failure-linear-not-found = Linear hat kein Issue { $issue }.
# What `failure` says. Case: linear-rate-limited.
integrations-linear-failure-linear-rate-limited = Linear begrenzt Anfragen. Versuchen Sie es gleich noch einmal.
# What `failure` says. Case: linear-permission-denied.
integrations-linear-failure-linear-permission-denied = Linear hat diese Änderung nicht erlaubt.
# What `failure` says. Case: linear-unreachable.
integrations-linear-failure-linear-unreachable = Linear war nicht erreichbar.
# What `failure` says. Case: linear-sign-in-timed-out.
integrations-linear-failure-linear-sign-in-timed-out = Die Linear-Anmeldung ist abgelaufen.
# What `failure` says. Case: linear-sign-in-denied.
integrations-linear-failure-linear-sign-in-denied = Die Linear-Anmeldung wurde abgelehnt.
# What `failure` says. Case: linear-sign-in-canceled.
integrations-linear-failure-linear-sign-in-canceled = Die Linear-Anmeldung wurde abgebrochen.
# What `failure` says. Case: linear-sign-in-ports-busy.
integrations-linear-failure-linear-sign-in-ports-busy = Für die Linear-Anmeldung ist kein lokaler Callback-Port frei.
# What `failure` says. Case: linear-asset-host-refused.
integrations-linear-failure-linear-asset-host-refused = Dieses Bild stammt nicht vom Upload-Host von Linear.
# Why an organization's issues didn't load, as the clause after its name. Case: reconnect-required.
integrations-linear-why-reconnect-required = in den Einstellungen erneut anmelden
# Why an organization's issues didn't load, as the clause after its name. Case: rate-limited.
integrations-linear-why-rate-limited = Linear begrenzt Anfragen
# Why an organization's issues didn't load, as the clause after its name. Case: permission-denied.
integrations-linear-why-permission-denied = Linear hat den Zugriff verweigert
# Why an organization's issues didn't load, as the clause after its name. Case: unreachable.
integrations-linear-why-unreachable = Linear war nicht erreichbar
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed-account = { $organization } ({ $why })
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed = Neue Issues von { $who } konnten nicht geladen werden. Es erscheinen die zuvor geladenen Issues.
# Loads the list again after some organizations failed.
integrations-linear-retry = Erneut versuchen
# What `notice` says. Case: linear-narrowed.
integrations-linear-notice-linear-narrowed = Neue Issues konnten nicht von jeder Organisation geladen werden. Es erscheinen die zuvor geladenen Issues.
# What `notice` says. Case: linear-revoke-failed.
integrations-linear-notice-linear-revoke-failed = Das Konto wurde hier entfernt, aber Linear hat den Widerruf nicht bestätigt.
# What `notice` says. Case: linear-close-out-skipped.
integrations-linear-notice-linear-close-out-skipped = Das verknüpfte Issue wurde nicht verschoben, weil seine Organisation hier nicht verbunden ist.
# Issues.
# Same as English.
integrations-linear-issues = Issues
# Reset filters.
integrations-linear-reset-filters = Filter zurücksetzen
# Refresh's tooltip: what it reloads.
integrations-linear-refresh = Issues neu laden
# The search box's placeholder: what it searches.
integrations-linear-search = Titel oder Nummer suchen
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = Durchsucht Issues…
# The empty search's way out.
integrations-linear-clear-search = Suche löschen
# The list's words when `query` matches no issue.
integrations-linear-no-match = Keine Issues zu „{ $query }“ gefunden.
# Connect.
integrations-linear-connect = Linear verbinden
# Disconnect.
integrations-linear-disconnect = Trennen
# The question before a Linear organization is disconnected.
integrations-linear-disconnect-title = Diese Linear-Organisation trennen?
# What disconnecting removes.
integrations-linear-disconnect-body = Ihr Token und die zwischengespeicherten Issues werden von diesem Computer entfernt.
# Reconnect.
integrations-linear-reconnect = Neu verbinden
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = Issue bearbeiten
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = In Linear öffnen
# Loading.
integrations-linear-loading = Lädt Issues…
# Empty.
integrations-linear-empty = Keine Issues passen zu diesen Filtern.
# Above the open issue when it replaces the list in a narrow window.
integrations-linear-back = Zur Issue-Liste
# Pick.
integrations-linear-pick = Wählen Sie ein Issue, um seine Details zu lesen.
# Comments.
integrations-linear-comments = Kommentare
# Description.
integrations-linear-description = Beschreibung
# Priority.
integrations-linear-priority = Priorität
# Accounts.
# Same as English.
integrations-linear-accounts = Linear
# Accounts line.
integrations-linear-accounts-line = Verbundene Organisationen. Welche ihrer Issues zu einem Repository gehören, wählen Sie unter { settings-rows-repository } › { settings-pane-issues }.
# The connect row's name while no account is listed.
integrations-linear-not-connected = Kein Linear-Konto verbunden
# All organizations.
integrations-linear-all-organizations = Alle Organisationen
# Organization.
# All teams.
integrations-linear-all-teams = Alle Teams
# Team.
# Same as English.
integrations-linear-team = Team
# Any assignee.
integrations-linear-any-assignee = Beliebiger Bearbeiter
# Assigned to me.
integrations-linear-assigned-to-me = Mir zugewiesen
# Unassigned.
integrations-linear-unassigned = Nicht zugewiesen
# State.
integrations-linear-state = Status
# The state filter with none chosen.
integrations-linear-all-states = Alle Status
# A workflow type's name, where Linear's own state name isn't known. Case: triage.
# Same as English.
integrations-linear-state-triage = Triage
# A workflow type's name, where Linear's own state name isn't known. Case: backlog.
# Same as English.
integrations-linear-state-backlog = Backlog
# A workflow type's name, where Linear's own state name isn't known. Case: unstarted.
integrations-linear-state-unstarted = Nicht gestartet
# A workflow type's name, where Linear's own state name isn't known. Case: started.
integrations-linear-state-started = Gestartet
# A workflow type's name, where Linear's own state name isn't known. Case: completed.
integrations-linear-state-completed = Abgeschlossen
# A workflow type's name, where Linear's own state name isn't known. Case: canceled.
integrations-linear-state-canceled = Abgebrochen
# A workflow type's name, where Linear's own state name isn't known. Case: open.
integrations-linear-state-open = Offen
# Assignee.
integrations-linear-assignee = Bearbeiter
# No states.
integrations-linear-no-states = Keine Status bekannt
# Title.
integrations-linear-title = Titel
# Writes the title and the description, then leaves editing.
integrations-linear-save = Speichern
# Leaves editing, dropping what wasn't saved.
integrations-linear-cancel = Abbrechen
# The issue window's label. Case: window.
integrations-linear-scope-window = Neueste
# The issue window's label. Case: started.
integrations-linear-scope-started = Gestartet
# The issue window's label. Case: unstarted.
integrations-linear-scope-unstarted = Nicht gestartet
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-urgent = Dringend
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-high = Hoch
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-medium = Mittel
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-low = Niedrig
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-no-priority = Keine Priorität
# An issue with no description.
integrations-linear-no-description = Keine Beschreibung.
# No comments.
integrations-linear-no-comments = Noch keine Kommentare.
# An issue in no Linear project.
integrations-linear-no-project = Kein Linear-Projekt
# Why Connect Linear is off with no OAuth app.
integrations-linear-no-client-id = Dieser Build hat keine Linear-App für die Anmeldung. Tragen Sie die Client-ID Ihrer Linear-OAuth-App als app.linear.clientId in config.json ein.
# The Connect button while the sign-in starts.
integrations-linear-starting = Startet…
# Why Connect Linear is off with no secret store.
integrations-linear-store-first = Wählen Sie oben zuerst einen Secret-Speicher.
# An organization whose token lapsed.
integrations-linear-reconnect-required = Neue Verbindung nötig
# An account that signs in fine.
integrations-linear-connected = Verbunden
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = Anmeldung abbrechen
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = Angemeldet als { $viewer } · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = Angemeldet als { $viewer } · { $state }. { $why }
# The Settings row's title: Linear's Work on issue → Custom script opening an issue here.
integrations-linear-script-title = Issue aus Linear bearbeiten
# The row's words while Linear's coding tools file is read.
integrations-linear-script-checking = Linears Coding-Tools-Datei wird gelesen…
# The row's words when Linear's file has no Work on issue command.
integrations-linear-script-missing = Richten Sie Linears Work on issue → Custom script ein, damit ein Issue hier in einem neuen Workspace mit dem Issue als Entwurf geöffnet wird.
# The row's words when Linear's file runs this install.
integrations-linear-script-ensemblr = Skript installiert.
# The row's words when Linear's file runs an Ensemblr at another path.
integrations-linear-script-other-ensemblr = Linears Custom script startet ein Ensemblr unter { $path }. Aktualisieren Sie es, damit es dieses startet.
# The row's words when Linear's file runs another program's command.
integrations-linear-script-other = Linears Custom script startet { $path }. Ersetzen Sie es, damit Issues hier geöffnet werden.
# The row's words when Linear's file can't be read as JSON.
integrations-linear-script-unreadable = Linears Coding-Tools-Datei unter { $path } lässt sich nicht als JSON lesen, daher lässt Ensemblr sie unverändert. Korrigieren oder entfernen Sie sie und öffnen Sie dann die Einstellungen erneut.
# The note that Custom script is also a switch in Linear's settings.
integrations-linear-script-turn-on = Aktiviere „Custom script“ in den Linear-Einstellungen.
# The link to Linear's coding tools settings.
integrations-linear-script-open-linear = Linears Einstellungen öffnen
# The row's button when Linear's file has no entry.
integrations-linear-script-set-up = Einrichten
# The row's button when the entry runs an Ensemblr at another path.
integrations-linear-script-update = Aktualisieren
# The row's button when the entry runs another command, and the confirmation's button.
integrations-linear-script-replace = Ersetzen
# The row's button while the file is written.
integrations-linear-script-working = Wird geschrieben…
# The question before another command is replaced.
integrations-linear-script-replace-title = Linears Custom script ersetzen?
# What replacing copies first and what it keeps.
integrations-linear-script-replace-body = Linears Custom script startet { $path }. Ensemblr kopiert Linears Datei zuerst nach coding-tools.json.bak und ersetzt dann nur den Work-on-issue-Befehl; alles andere in der Datei bleibt.
# A toast: no connected organization has the issue Linear passed.
integrations-linear-script-refused-not-found = Keine verbundene Linear-Organisation hat { $identifier }.
# A toast: the issue is in more than one connected organization.
integrations-linear-script-refused-ambiguous = Mehr als eine verbundene Linear-Organisation hat { $identifier }. Wählen Sie in der Issues-Ansicht die Organisation des Issues und danach „{ integrations-linear-new-workspace }“.
# A toast: no Project fits the issue.
integrations-linear-script-refused-no-project = Zu { $identifier } passt kein Projekt. Wählen Sie in Linear einen Ordner in einem passenden Projekt oder fügen Sie das Team oder Projekt des Issues unter Einstellungen › { settings-rows-repository } › { settings-pane-issues } hinzu.
# A toast: several Projects fit the issue, named.
integrations-linear-script-refused-several-projects = { $identifier } passt zu mehreren Projekten: { $projects }. Wählen Sie in Linear einen Ordner in einem davon.
# A toast: several Projects fit the issue.
integrations-linear-script-refused-several-projects-unnamed = { $identifier } passt zu mehreren Projekten. Wählen Sie in Linear einen Ordner in einem davon.
# A toast: Linear's coding tools file can't be read and was left alone.
integrations-linear-script-refused-unreadable = Ensemblr kann Linears Coding-Tools-Datei unter { $path } nicht lesen und hat sie unverändert gelassen.
# A toast: another program's command is in Linear's file and was left alone.
integrations-linear-script-refused-other-command = Linears Custom script startet { $path }, daher hat Ensemblr es unverändert gelassen. Ersetzen Sie es unter Einstellungen › Integrationen › Linear.

integrations-linear-open-integrations = Integrationen öffnen
integrations-linear-new-workspace = Neuer Workspace
# The Issues view's button when a live Workspace already holds the issue.
integrations-linear-open-workspace = Workspace öffnen
integrations-linear-apply-immediately = Änderungen werden sofort übernommen
integrations-linear-open-in-view = In der Issues-Ansicht öffnen
integrations-linear-open-in-browser = Im Browser öffnen
integrations-linear-another-organization = Weitere Organisation
integrations-linear-waiting-for-organization = Wähle { $organization } im Browser aus, um die Verbindung wiederherzustellen.
integrations-issues-view-refused-project = Wählen Sie einen Workspace in einem Projekt, das { $identifier } annimmt, und versuchen Sie es hier erneut. Welche Issues ein Projekt annimmt, wählen Sie unter Einstellungen › { settings-rows-repository } › { settings-pane-issues }.
integrations-issues-view-refused-several-projects = { $identifier } passt zu mehreren Projekten: { $projects }. Wählen Sie einen Workspace in einem davon und versuchen Sie es hier erneut.

integrations-linear-waiting = Wartet auf die Flotte

integrations-linear-waiting-line = Linear hat diese Anmeldung abgelehnt, und ein Rechner Ihrer Flotte, der vielleicht eine neuere hat, hat nicht geantwortet.

integrations-linear-connect-again = Erneut verbinden

integrations-linear-why-waiting = sie wartet auf die Flotte

integrations-linear-disconnect-body-fleet = Ihr Token und die zwischengespeicherten Issues werden von jedem Rechner Ihrer Flotte entfernt.
integrations-linear-state-closed = Geschlossen
integrations-issues-all-repositories = Alle Repositorys
integrations-issues-all-containers = Alle Teams und Repositorys
integrations-issues-capped-one = { $repository } zeigt nur die 100 zuletzt aktualisierten offenen Issues. Die übrigen findet die Suche.
integrations-issues-capped-many = { $count ->
    [one] { $count } Repository zeigt nur die 100 zuletzt aktualisierten offenen Issues. Die übrigen findet die Suche.
   *[other] { $count } Repositorys zeigen nur die 100 zuletzt aktualisierten offenen Issues. Die übrigen findet die Suche.
}
integrations-issues-read-only = Sie können dieses Issue nicht ändern.
integrations-issues-picture = Bild
integrations-issues-repositories = { $count ->
    [one] { $count } Repository
   *[other] { $count } Repositorys
}
integrations-issues-saving = Wird gespeichert…
integrations-issues-stale = Die Verbindung ist abgebrochen. Dieses Issue lässt sich erst ändern, wenn es neu gelesen wurde. Ihre Eingaben bleiben erhalten.
integrations-issues-replaced = Unter dieser Adresse liegt jetzt ein anderes Issue. Dieses lässt sich hier weder öffnen noch ändern.
integrations-issues-switched = Seit Sie das Issue geöffnet haben, wurde das Konto gewechselt. Wechseln Sie zurück, um es zu ändern, oder öffnen Sie es erneut.
integrations-issues-switched-editing = Seit Sie das Issue geöffnet haben, wurde das Konto gewechselt. Wechseln Sie zurück, um Ihren Entwurf zu sichern, oder beginnen Sie mit „Abbrechen“ neu.
integrations-issues-search-capped-one = In { $repository } gibt es mehr Treffer als angezeigt. Weitere Wörter grenzen die Suche ein.
integrations-issues-search-capped-many = { $count ->
    [one] In { $count } Repository gibt es mehr Treffer als angezeigt. Weitere Wörter grenzen die Suche ein.
   *[other] In { $count } Repositorys gibt es mehr Treffer als angezeigt. Weitere Wörter grenzen die Suche ein.
}
integrations-issues-conflict-title = Jemand anderes hat den Titel geändert. Ihr Entwurf bleibt erhalten; erneutes Speichern ersetzt die fremde Fassung.
integrations-issues-conflict-description = Jemand anderes hat die Beschreibung geändert. Ihr Entwurf bleibt erhalten; erneutes Speichern ersetzt die fremde Fassung.
integrations-issues-conflict-both = Jemand anderes hat Titel und Beschreibung geändert. Ihr Entwurf bleibt erhalten; erneutes Speichern ersetzt die fremde Fassung.
integrations-issues-current-title = { $forge ->
    [gitlab] Aktueller Titel auf GitLab
   *[other] Aktueller Titel auf GitHub
}
integrations-issues-current-description = { $forge ->
    [gitlab] Aktuelle Beschreibung auf GitLab
   *[other] Aktuelle Beschreibung auf GitHub
}
integrations-issues-dropped = { $field ->
    [title] Der neue Titel wurde nicht übernommen.
    [description] Die neue Beschreibung wurde nicht übernommen.
    [state] Die Statusänderung wurde nicht übernommen.
   *[assignee] Die Änderung der Zuständigen wurde nicht übernommen.
}
integrations-issues-failure-unknown-repository = Dieses Issue gehört zu keinem Repository eines Projekts auf diesem Rechner.
integrations-issues-failure-not-found = Das Issue ist nicht mehr vorhanden.
integrations-issues-failure-not-an-issue = Das ist kein Issue.
integrations-issues-failure-denied = Sie dürfen dieses Issue nicht ändern.
integrations-issues-failure-sign-in-changed = Seit Sie das Issue geöffnet haben, wurde das Konto gewechselt.
integrations-issues-failure-unread-missing = { $forge ->
    [gitlab] glab ist nicht installiert.
   *[other] gh ist nicht installiert.
}
integrations-issues-failure-unread-signed-out = { $forge ->
    [gitlab] glab ist nicht angemeldet.
   *[other] gh ist nicht angemeldet.
}
integrations-issues-failure-unread-limited = { $forge ->
    [gitlab] GitLab begrenzt die Anfragen. Versuchen Sie es später erneut.
   *[other] GitHub begrenzt die Anfragen. Versuchen Sie es später erneut.
}
integrations-issues-failure-unread-failed = { $forge ->
    [gitlab] glab ist fehlgeschlagen. Das Protokoll nennt den Grund.
   *[other] gh ist fehlgeschlagen. Das Protokoll nennt den Grund.
}
