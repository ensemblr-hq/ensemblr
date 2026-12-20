## The tray: its tooltip, the close-window and quit notices, the Stop all question and the needs-you notification.

# The tray's tooltip while Workspaces wait for the user. $count is how many.
tray-waiting = { $count ->
    [one] Ein Workspace braucht Sie
   *[other] { $count } Workspaces brauchen Sie
}

# A notice's summary when the first closed window leaves the app running. $app is the app's name.
tray-still-running = { $app } läuft weiter
# That notice's body when no agent runs.
tray-still-running-none = Die App bleibt im Tray; öffnen Sie sie von dort.
# That notice's body while agents run. $count is how many.
tray-still-running-agents = { $count ->
    [one] 1 Agent arbeitet weiter. Öffnen Sie die App wieder über den Tray.
   *[other] { $count } Agenten arbeiten weiter. Öffnen Sie die App wieder über den Tray.
}

# A notice's summary after Quit while Sessions run. $app is the app's name.
tray-quit = { $app } beendet
# That notice's body. $count is how many agents keep working.
tray-quit-agents = { $count ->
    [one] 1 Agent arbeitet weiter. Der Daemon hält ihn am Laufen.
   *[other] { $count } Agenten arbeiten weiter. Der Daemon hält sie am Laufen.
}

# What a notification says under a Workspace's name when an agent waits for approval.
tray-needs-you-approval = Ein Agent braucht Ihre Freigabe
# What a notification says when an agent has a question.
tray-needs-you-question = Ein Agent hat eine Frage an Sie
# What a notification says when a script waits for a password.
tray-needs-you-password = Ein Skript wartet auf ein Passwort
# What a notification says when a plan is ready for review.
tray-needs-you-plan = Der Plan eines Agenten wartet auf Ihr Review

# The question before Stop all agents and quit when only the daemon runs.
tray-stop-all-title-none = Daemon stoppen und beenden?
# The question before Stop all agents and quit. $count is how many Sessions run.
tray-stop-all-title = { $count ->
    [one] 1 Sitzung stoppen und beenden?
   *[other] { $count } Sitzungen stoppen und beenden?
}
# What that question says under its title.
tray-stop-all-body = Der Daemon dieses Rechners und alle seine Agenten werden auch während eines Turns gestoppt. Agenten auf anderen Rechnern laufen weiter.
# The button that stops them; keep it short.
tray-stop-all-ok = Stoppen und beenden

# What a notification on the lock screen says when an agent has an update; it names no Workspace or Session.
tray-agent-update = Ein Agent hat ein Update.
# A desktop notification's default action, as a server that shows actions labels it.
tray-notification-open = Öffnen

# What a notification says when an agent left the user a message no Concierge could take.
tray-needs-you-notification = Ein Agent hat Ihnen eine Nachricht hinterlassen
