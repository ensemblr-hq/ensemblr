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
integrations-linear-refresh = Issues neu von Linear laden
# The search box's placeholder: what it searches.
integrations-linear-search = Titel oder Nummer suchen
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = Durchsucht Linear…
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
integrations-linear-disconnect-body = Ihr Token und die zwischengespeicherten Issues werden von diesem Rechner entfernt.
# Confirm disconnect.
integrations-linear-confirm-disconnect = Trennen
# Reconnect.
integrations-linear-reconnect = Neu verbinden
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = Issue bearbeiten
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = In Linear öffnen
# Loading.
integrations-linear-loading = Lädt Linear-Issues…
# Empty.
integrations-linear-empty = Keine Linear-Issues passen zu diesen Filtern.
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
integrations-linear-accounts-line = Auf diesem Rechner verbundene Organisationen.
# Not connected.
integrations-linear-not-connected = Kein Linear-Konto verbunden.
# All organizations.
integrations-linear-all-organizations = Alle Organisationen
# Organization.
integrations-linear-organization = Organisation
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
# The sign-in row's name.
integrations-linear-sign-in = Linear-Anmeldung
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = Anmeldung abbrechen
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = Angemeldet als { $viewer } · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = Angemeldet als { $viewer } · { $state }. { $why }
