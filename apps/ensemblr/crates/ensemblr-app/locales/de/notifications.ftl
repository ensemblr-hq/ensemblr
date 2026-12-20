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
