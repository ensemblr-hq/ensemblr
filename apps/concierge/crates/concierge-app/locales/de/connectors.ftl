## Connectors: Settings' section, the Task's popover, a Project's and an Automation's list, and the Ensemblr Bridge.

# Settings' Connectors section, the line under its title.
connectors-intro = Connectors geben Aufgaben ihre Werkzeuge. Ein erlaubter Connector funktioniert in jeder Zugriffsstufe.

# Settings, under the defaults' title: what the three settings do.
connectors-defaults-line = Was jede Aufgabe bekommt, sofern ihr Projekt, ihre Automation oder die Aufgabe selbst nichts anderes festlegt.

# Settings, before any Claude Code session has reported its servers.
connectors-empty = Ihre Connectors erscheinen hier, sobald eine Aufgabe gestartet ist und ihr Agent sie aufgelistet hat.

# Settings, on a computer without Claude Code.
connectors-no-claude-code = Die eigenen Connectors von Claude Code und seine claude.ai-Connectors sind hier aus: Claude Code ist auf diesem Computer nicht installiert. Installieren Sie es, um sie zu nutzen.

# Under a Program on this computer that isn't Off.
connectors-program-warning = Läuft auf diesem Computer mit Ihren Berechtigungen. Aufgaben in jeder Zugriffsstufe können darüber auf Ihre Dateien zugreifen.

# Under a Connector that needs signing in. The command stays as it is.
connectors-sign-in = Melden Sie sich mit `/mcp` in Claude Code an.

# Under a Codex app that needs signing in. The command stays as it is.
connectors-codex-sign-in = Melden Sie sich bei Codex mit `codex login` an.

# Shown when Concierge's background service is older than the app.
connectors-unsupported = Der Hintergrunddienst von Concierge ist älter als diese App. Starten Sie ihn neu, um Ihre Connectors hier zu sehen.

# The row for every Connector a scope doesn't name.
connectors-others = Andere Connectors

# The Task's Connectors popover, under the list. $agent is Claude Code or Codex.
connectors-task-note = Werden Connectors nur weiter geöffnet, wartet das, bis der Turn endet; jede andere Änderung stoppt { $agent } in dieser Aufgabe sofort. Ihre nächste Nachricht startet ihn erneut.

# The Automation editor's Connectors section.
connectors-automation-line = Was jeder Lauf bekommt. Schalten Sie „Andere Connectors“ aus, um einen Lauf auf die nötigen zu beschränken.

# A Project's Connectors list, under its title.
connectors-project-line = Was jede Aufgabe dieses Projekts bekommt, sofern die Aufgabe nichts anderes wählt. Jede Aufgabe übernimmt eine Änderung beim nächsten Start ihres Agenten.

# Tooltip on the Allowed choice.
connectors-hint-allowed = Der Agent nutzt ihn, und der Freigabemodus der Aufgabe gilt

# Tooltip on the Ask first choice.
connectors-hint-ask-first = Jeder Aufruf fragt zuerst, auch in Auto

# Tooltip on the Off choice.
connectors-hint-off = Der Agent bekommt ihn nicht

# Where a Connector comes from, quiet text on its row. $plugin is the plugin's name.
connectors-origin-plugin = Plugin { $plugin }

# Under a Connector that didn't start.
connectors-couldnt-connect = Verbindung fehlgeschlagen. Concierge versucht es bei der nächsten Aufgabe erneut.

# A Connector's status, next to a dot.
connectors-status-connected = Verbunden

# A Connector's status, next to a dot.
connectors-status-needs-sign-in = Anmeldung nötig

# A Connector's status, next to a dot.
connectors-status-didnt-start = Nicht gestartet

# A Connector's status, next to a dot.
connectors-status-starting = Startet

# A Connector's status when the Codex app turned it off.
connectors-status-off-in-codex = In Codex ausgeschaltet

# A Connector's status when Claude Code turned it off.
connectors-status-off-in-claude-code = In Claude Code ausgeschaltet

# How many tools a Connector offers, on its row. $count is a number.
connectors-tools = { $count ->
    [0] Keine Werkzeuge
    [one] 1 Werkzeug
   *[other] { $count } Werkzeuge
}

# Where a Program runs, on its row. $location is a command, shown in code.
connectors-location-runs = Führt `{ $location }` aus

# Where an online service or app is, on its row. $location is a URL, shown in code.
connectors-location-at = Unter `{ $location }`

# Tag on a tool that only reads.
connectors-hint-read-only = Nur lesend

# Tag on a tool that can delete things.
connectors-hint-can-delete = Kann löschen

# How many Connectors a Task gets, in the Task's header button. $count is a number.
connectors-count = { $count ->
    [0] Keine Connectors
    [one] 1 Connector
   *[other] { $count } Connectors
}

# The first choice of a Connector's setting picker.
connectors-default = Standard

# A Connector's picker button while it follows the default. $setting is Allowed, Ask first or Off.
connectors-default-shown = Standard · { $setting }

# Under the Default choice. $setting is Allowed, Ask first or Off.
connectors-default-detail = Dem Standard folgen, derzeit { $setting }

# The Other Connectors row, under its title.
connectors-others-line = Jeder Connector, der oben nicht festgelegt ist, auch später hinzugefügte.

# Other Connectors' first choice.
connectors-follow-default = Dem Standard folgen

# Under the first choice of Other Connectors.
connectors-follow-default-detail = Jeder folgt dem Standard, wie ohne diese Liste

# Under the Off choice of Other Connectors.
connectors-off-others-detail = Nur die oben festgelegten Connectors, keine später hinzugefügten

# Title of a Project's Connectors dialog. $name is the Project's name.
connectors-project-title = Connectors für „{ $name }“

# Title of the Task header's Connectors popover.
connectors-task-title = Connectors für diese Aufgabe

# Button in that popover; opens Settings. Keep it short.
connectors-defaults-button = Standards…

# Tooltip on that button.
connectors-defaults-tip = Connectors-Bereich der Einstellungen öffnen

# Button that restarts Concierge's background service.
connectors-restart-service = Dienst neu starten

# Tooltip on that button.
connectors-restart-service-tip = Startet den Hintergrunddienst von Concierge neu, sobald alle laufenden Aufgaben beendet sind

## The Ensemblr Bridge Connector.

# The Bridge row, while it is Off.
connectors-ensemblr-off-unless = Aus, solange Sie ihn nicht einschalten.

# The Bridge row, while it isn't Off.
connectors-ensemblr-warning = Startet und steuert Ensemblr-Agenten auf diesem Computer, die ohne Sandbox laufen. Eine Aufgabe in jeder Zugriffsstufe kann darüber Ihre Repositories ändern.

# Label of the Bridge Task picker.
connectors-ensemblr-bridge-label = Nachrichten von Ensemblr gehen an

# Under the picker while a Task takes the messages.
connectors-ensemblr-bridge-hint = Nachrichten von Ensemblr-Agenten gehen an die Aufgabe, die den Sitzungsbaum des Agenten gestartet oder zuletzt gesteuert hat. Die Bridge-Aufgabe übernimmt nur den Rest, sobald sie frei ist, und startet dann ihren nächsten Turn.

# Under the Bridge Task picker while that Task's Ensemblr Connector is Off.
connectors-ensemblr-bridge-off = Der Ensemblr-Connector ist für diese Aufgabe aus, daher bekommt sie keine Nachrichten. Bis Sie ihn einschalten, werden sie zu Benachrichtigungen in Ensemblr.

# Above the Composer while Ensemblr waits for the user to confirm a write.
connectors-ensemblr-confirming = Ensemblr bittet um Bestätigung. Öffnen Sie Ensemblr, um zu antworten.

# Under the picker while no Task takes the messages.
connectors-ensemblr-no-bridge-hint = Nachrichten von Ensemblr-Agenten gehen an die Aufgabe, die den Sitzungsbaum des Agenten gestartet oder zuletzt gesteuert hat. Ohne Bridge-Aufgabe wird eine Nachricht, die niemand übernimmt, in Ensemblr als Benachrichtigung gespeichert.

# The picker's choice of no Task.
connectors-ensemblr-none = Keine

# Under that choice.
connectors-ensemblr-none-detail = Schaltet nur den Ausweichweg für Nachrichten ab, die keine Aufgabe übernimmt

# The picker's button for a Task this computer doesn't list.
connectors-ensemblr-unknown-task = Eine hier nicht gelistete Aufgabe

# Starts the notice when a pick is refused.
connectors-ensemblr-bridge-refused = Das Ziel der Ensemblr-Nachrichten konnte nicht geändert werden

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-running = Ensemblr läuft

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-running = Ensemblr läuft nicht

# Status of the Ensemblr Bridge in Settings. $ensemblr and $concierge are version numbers.
connectors-ensemblr-version-mismatch = Ensemblr { $ensemblr } und Concierge { $concierge } müssen übereinstimmen. Aktualisieren Sie beide.

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-answering = Ensemblr hat nicht geantwortet

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-untrusted = Ensemblr ist zur Sicherheit blockiert

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-running = Läuft

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-not-running = Läuft nicht

## The composer's Ensemblr Bridge button and its menu.

# The menu's text under its title.
connectors-bridge-about = Claude kann in dieser Aufgabe Ensemblr-Agenten in den hier verknüpften Ensemblr-Projekten starten und steuern, in keinen anderen.

# The menu's setting label.
connectors-bridge-setting-label = Für diese Aufgabe

# The menu, while the Task links Projects and the Bridge is Off.
connectors-bridge-off-with-links = Die Ensemblr Bridge ist für diese Aufgabe aus, daher kann Claude diese noch nicht erreichen.

# The button's text beside the e: the first Project and how many more. $first is a name, $count a number.
# Same as English.
connectors-bridge-label-more = { $first } +{ $count }

# The button's text while the Bridge is Off. $label is a name, or a name and a count.
connectors-bridge-label-off = { $label } · Aus

# Tooltip on the button when the Task links nothing. $no_links is the sentence about linking a Project.
# Same as English.
connectors-bridge-tip-no-links = Ensemblr Bridge. { $no_links }

# Tooltip while the Bridge is Off. $names lists Projects.
connectors-bridge-tip-off = Die Ensemblr Bridge ist für diese Aufgabe aus. Schalten Sie sie ein, um { $names } zu erreichen.

connectors-bridge-tip-pending = Verknüpft mit { $names }.

# Tooltip while Ensemblr isn't running. $word says how Ensemblr is; $names lists Projects.
connectors-bridge-tip-not-running = { $word }. Sobald Ensemblr läuft, kann diese Aufgabe auf { $names } zugreifen.

# Tooltip while every call asks first. $names lists Projects.
connectors-bridge-tip-ask-first = Claude kann in dieser Aufgabe über Ensemblr in { $names } arbeiten und fragt Sie vorher.

# Tooltip while the Bridge is on. $names lists Projects.
connectors-bridge-tip-on = Claude kann in dieser Aufgabe über Ensemblr in { $names } arbeiten.

# Two or three Project names. $first is a comma-separated list, $last the final name.
connectors-bridge-names-few = { $first } und { $last }

# More than three Project names. $shown is a comma-separated list, $count the rest.
connectors-bridge-names-more = { $shown } und { $count } weitere

## Linking Ensemblr Projects to a Concierge Project or Task.

# Title of the Project screen's section.
connectors-links-section-title = Ensemblr-Projekte

# Under that title.
connectors-links-project-line = Jede Aufgabe dieses Projekts kann diese Ensemblr-Projekte über die Ensemblr Bridge erreichen, zusätzlich zu denen, die die Aufgabe selbst verknüpft.

# Tag on a linked Project this computer doesn't have.
connectors-links-not-here = Nicht auf diesem Computer

# Tooltip on a Project linked by the Task's own Project.
connectors-links-from-project = Vom Projekt dieser Aufgabe verknüpft. Ändern Sie es dort.

# Quiet tag on such a row. Keep it short.
connectors-links-from-project-note = Vom Projekt

# What a Task's row both it and its Project link says after its name.
connectors-links-both-note = Aufgabe und Projekt

# Shown when nothing is linked.
connectors-links-no-links = Verknüpfen Sie ein Ensemblr-Projekt, um es zu nutzen.

# Shown when Ensemblr has no Projects.
connectors-links-no-projects = Ensemblr hat noch keine Projekte.

# Shown while the list loads.
connectors-links-loading = Ensemblr-Projekte werden gelesen…

# Starts the notice when reading the list failed.
connectors-links-couldnt-read = Die Ensemblr-Projekte konnten nicht gelesen werden

# Retry button after a failed read. Keep it short.
connectors-links-try-again = Erneut versuchen

# The tip of the button that reads Ensemblr's Projects again, to find one added since.
connectors-links-refresh = Ensemblr-Projekte aktualisieren

# Starts the notice when a change was refused.
connectors-links-refused = Die verknüpften Ensemblr-Projekte konnten nicht geändert werden

# Placeholder of the search field.
connectors-links-search = Ensemblr-Projekt verknüpfen…

# Shown when a search finds nothing.
connectors-links-no-match = Kein weiteres Ensemblr-Projekt passt.

# Tooltip on a linked Project's remove button.
connectors-links-unlink = Verknüpfung lösen

# Screen reader label of that button. $name is the Project's name.
connectors-links-unlink-named = Verknüpfung mit { $name } lösen

# The tip of the remove button on such a row.
connectors-links-unlink-own = Verknüpfung der Aufgabe entfernen. Die Verknüpfung des Projekts bleibt.

# The accessible name of that button.
connectors-links-unlink-own-named = Verknüpfung dieser Aufgabe mit { $name } entfernen

# Under the offered Projects when more match. $count is a number.
connectors-links-more = { $count ->
    [one] 1 weiteres. Tippen Sie, um es zu finden.
   *[other] { $count } weitere. Tippen Sie, um sie zu finden.
}

# Why no new link can be picked while Ensemblr and Concierge versions differ. $word says how Ensemblr is.
connectors-links-unavailable-mismatch = { $word }. Danach können Sie ein weiteres seiner Projekte verknüpfen.

# Why no new link can be picked while Ensemblr is blocked. $word says how Ensemblr is.
connectors-links-unavailable-untrusted = { $word }. Die Einstellungen sagen, warum.

# Why no new link can be picked while Ensemblr is closed or silent. $word says how Ensemblr is.
connectors-links-unavailable-open-it = { $word }. Öffnen Sie es, um ein weiteres seiner Projekte zu verknüpfen.

# A Connector's kind: a service reached over the internet. Keep it short.
connectors-kind-online-service = Onlinedienst

# A Connector's kind: an app installed on this computer. Keep it short.
connectors-kind-app-on-this-computer = App auf diesem Rechner

# A Connector's kind: a program that runs on this computer. Keep it short.
connectors-kind-program-on-this-computer = Programm auf diesem Rechner
