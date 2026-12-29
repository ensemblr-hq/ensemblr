## Messages agents left for the user when no Concierge could take them: the sidebar's bell and its list.

# The list's heading, and the bell's name for assistive tools.
notifications-title = Nachrichten von Agenten

# The bell's tooltip. $count is how many messages are unread.
notifications-unread = { $count ->
    [one] 1 ungelesene Nachricht von einem Agenten
   *[other] { $count } ungelesene Nachrichten von Agenten
}

# What a message shows when its Workspace was removed since it arrived.
notifications-workspace-gone = Ein Workspace, den es nicht mehr gibt

# A row's tooltip: opening it shows the sender's Workspace and clears the message.
notifications-open = Den Workspace öffnen und diese Nachricht entfernen

# What the list says when a message was opened but the daemon couldn't clear it; it stays listed.
notifications-offline = Die Nachricht konnte nicht entfernt werden, weil der Daemon nicht erreichbar ist. Sie bleibt in der Liste.

# Why a message was written: the agent needs the user to decide.
notifications-reason-need-decision = Braucht Ihre Entscheidung

# Why a message was written: the agent can't go on.
notifications-reason-blocked = Blockiert

# Why a message was written: the agent thinks its instructions are wrong.
notifications-reason-brief-wrong = Der Auftrag scheint falsch zu sein

# Why a message was written: a progress update.
notifications-reason-progress = Fortschrittsmeldung

# Why a message was written: the agent finished.
notifications-reason-done = Erledigt

# The title when an automation can't run. $automation is its name, $repository the repository's.
notifications-automation-cant-run = { $automation } kann in { $repository } nicht laufen

# The title when an automation starts to fail.
notifications-automation-failing = { $automation } schlägt in { $repository } fehl

# Under that title.
notifications-automation-failing-body = Der letzte Lauf ist fehlgeschlagen.

# The body when git couldn't fetch, so nothing of a repository runs.
notifications-automation-fetch-failed-body = Die neuesten Einstellungen ließen sich nicht vom Git-Remote abrufen. Bis das gelingt, startet nichts Neues.

# The title when a merged automation can be turned on.
notifications-automation-ready = { $automation } kann in { $repository } eingeschaltet werden

# Under that title.
notifications-automation-ready-body = Der Branch wurde gemergt.

# The title when several automations can't run for one reason.
notifications-automation-cant-run-many = { $count ->
    [one] 1 Automatisierung kann nicht laufen
   *[other] { $count } Automatisierungen können nicht laufen
}

# The title when several automations of one repository start to fail.
notifications-automation-failing-many = { $count ->
    [one] 1 Automatisierung schlägt in { $repository } fehl
   *[other] { $count } Automatisierungen schlagen in { $repository } fehl
}

# Under that title.
notifications-automation-failing-many-body = Ihre letzten Läufe sind fehlgeschlagen.

# The title when several automations of one repository can be turned on.
notifications-automation-ready-many = { $count ->
    [one] 1 Automatisierung kann in { $repository } eingeschaltet werden
   *[other] { $count } Automatisierungen können in { $repository } eingeschaltet werden
}

# Under that title.
notifications-automation-ready-many-body = Ihr Branch wurde gemergt.

# On a lock screen, with no names.
notifications-automation-cant-run-private = Eine Automatisierung kann nicht laufen

# On a lock screen, with no names.
notifications-automation-failing-private = Eine Automatisierung schlägt fehl

# On a lock screen, with no names.
notifications-automation-ready-private = Eine Automatisierung kann eingeschaltet werden

# The button on the toast, which opens the repository's automations.
notifications-automation-review = Ansehen
