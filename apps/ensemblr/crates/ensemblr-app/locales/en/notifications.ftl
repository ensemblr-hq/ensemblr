## Messages agents left for the user when no Concierge could take them: the sidebar's bell and its list.

# The list's heading, and the bell's name for assistive tools.
notifications-title = Messages from agents

# The bell's tooltip. $count is how many messages are unread.
notifications-unread = { $count ->
    [one] 1 unread message from an agent
   *[other] { $count } unread messages from agents
}

# What a message shows when its Workspace was removed since it arrived.
notifications-workspace-gone = A Workspace that no longer exists

# A row's tooltip: opening it shows the sender's Workspace and clears the message.
notifications-open = Open the Workspace and clear this message

# What the list says when a message was opened but the daemon couldn't clear it; it stays listed.
notifications-offline = The message couldn't be cleared because the daemon isn't reachable. It stays listed.

# Why a message was written: the agent needs the user to decide.
notifications-reason-need-decision = Needs your decision

# Why a message was written: the agent can't go on.
notifications-reason-blocked = Blocked

# Why a message was written: the agent thinks its instructions are wrong.
notifications-reason-brief-wrong = Its brief looks wrong

# Why a message was written: a progress update.
notifications-reason-progress = Progress update

# Why a message was written: the agent finished.
notifications-reason-done = Done

# The title when an automation can't run. $automation is its name, $repository the repository's.
notifications-automation-cant-run = { $automation } can't run in { $repository }

# The title when an automation starts to fail.
notifications-automation-failing = { $automation } is failing in { $repository }

# Under that title.
notifications-automation-failing-body = Its latest run failed.

# The body when git couldn't fetch, so nothing of a repository runs.
notifications-automation-fetch-failed-body = Couldn't get the latest settings from the git remote. Nothing new starts until that works.

# The title when a merged automation can be turned on.
notifications-automation-ready = { $automation } is ready to turn on in { $repository }

# Under that title.
notifications-automation-ready-body = Its branch was merged.

# The title when several automations can't run for one reason.
notifications-automation-cant-run-many = { $count ->
    [one] 1 automation can't run
   *[other] { $count } automations can't run
}

# The title when several automations of one repository start to fail.
notifications-automation-failing-many = { $count ->
    [one] 1 automation is failing in { $repository }
   *[other] { $count } automations are failing in { $repository }
}

# Under that title.
notifications-automation-failing-many-body = Their latest runs failed.

# The title when several automations of one repository can be turned on.
notifications-automation-ready-many = { $count ->
    [one] 1 automation is ready to turn on in { $repository }
   *[other] { $count } automations are ready to turn on in { $repository }
}

# Under that title.
notifications-automation-ready-many-body = Their branch was merged.

# On a lock screen, with no names.
notifications-automation-cant-run-private = An automation can't run

# On a lock screen, with no names.
notifications-automation-failing-private = An automation is failing

# On a lock screen, with no names.
notifications-automation-ready-private = An automation is ready to turn on

# The button on the toast, which opens the repository's automations.
notifications-automation-review = Review
