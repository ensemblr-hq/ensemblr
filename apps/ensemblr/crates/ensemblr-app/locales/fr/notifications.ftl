## Messages agents left for the user when no Concierge could take them: the sidebar's bell and its list.

# The list's heading, and the bell's name for assistive tools.
notifications-title = Messages des agents

# The bell's tooltip. $count is how many messages are unread.
notifications-unread = { $count ->
    [one] 1 message non lu d’un agent
   *[other] { $count } messages non lus d’agents
}

# What a message shows when its Workspace was removed since it arrived.
notifications-workspace-gone = Un espace de travail qui n’existe plus

# A row's tooltip: opening it shows the sender's Workspace and clears the message.
notifications-open = Ouvrir l’espace de travail et effacer ce message

# What the list says when a message was opened but the daemon couldn't clear it; it stays listed.
notifications-offline = Le message n’a pas pu être effacé, car le démon est injoignable. Il reste dans la liste.

# Why a message was written: the agent needs the user to decide.
notifications-reason-need-decision = Attend votre décision

# Why a message was written: the agent can't go on.
notifications-reason-blocked = Bloqué

# Why a message was written: the agent thinks its instructions are wrong.
notifications-reason-brief-wrong = Sa consigne semble erronée

# Why a message was written: a progress update.
notifications-reason-progress = Point d’avancement

# Why a message was written: the agent finished.
notifications-reason-done = Terminé
