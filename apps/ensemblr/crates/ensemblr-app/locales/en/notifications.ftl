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
