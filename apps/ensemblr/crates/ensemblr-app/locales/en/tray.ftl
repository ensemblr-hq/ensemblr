## The tray: its tooltip, the close-window and quit notices, the Stop all question and the needs-you notification.

# The tray's tooltip while Workspaces wait for the user. $count is how many.
tray-waiting = { $count ->
    [one] A Workspace needs you
   *[other] { $count } Workspaces need you
}

# A notice's summary when the first closed window leaves the app running. $app is the app's name.
tray-still-running = { $app } is still running
# That notice's body when no agent runs.
tray-still-running-none = It stays in the tray; open it from there.
# That notice's body while agents run. $count is how many.
tray-still-running-agents = { $count ->
    [one] 1 agent keeps working. Open it again from the tray.
   *[other] { $count } agents keep working. Open it again from the tray.
}

# A notice's summary after Quit while Sessions run. $app is the app's name.
tray-quit = { $app } quit
# That notice's body. $count is how many agents keep working.
tray-quit-agents = { $count ->
    [one] 1 agent keeps working. The daemon keeps them running.
   *[other] { $count } agents keep working. The daemon keeps them running.
}

# What a notification says under a Workspace's name when an agent waits for approval.
tray-needs-you-approval = An agent needs your approval
# What a notification says when an agent has a question.
tray-needs-you-question = An agent has a question for you
# What a notification says when a script waits for a password.
tray-needs-you-password = A script is waiting for a password
# What a notification says when a plan is ready for review.
tray-needs-you-plan = An agent's plan is ready for your review

# The question before Stop all agents and quit when only the daemon runs.
tray-stop-all-title-none = Stop the daemon and quit?
# The question before Stop all agents and quit. $count is how many Sessions run.
tray-stop-all-title = { $count ->
    [one] Stop 1 Session and quit?
   *[other] Stop { $count } Sessions and quit?
}
# What that question says under its title.
tray-stop-all-body = Every agent on this Machine stops mid-turn, and so does its daemon. Agents on other Machines keep running.
# The button that stops them; keep it short.
tray-stop-all-ok = Stop and quit

# What a notification on the lock screen says when an agent has an update; it names no Workspace or Session.
tray-agent-update = An agent has an update.
# A desktop notification's default action, as a server that shows actions labels it.
tray-notification-open = Open

# What a notification says when an agent left the user a message no Concierge could take.
tray-needs-you-notification = An agent left you a message
