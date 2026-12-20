## Messages agents left for the user when no Concierge could take them: the sidebar's bell and its list.

# The list's heading, and the bell's name for assistive tools.
notifications-title = Messaggi degli agenti

# The bell's tooltip. $count is how many messages are unread.
notifications-unread = { $count ->
    [one] 1 messaggio non letto da un agente
   *[other] { $count } messaggi non letti dagli agenti
}

# What a message shows when its Workspace was removed since it arrived.
notifications-workspace-gone = Uno spazio di lavoro che non esiste più

# A row's tooltip: opening it shows the sender's Workspace and clears the message.
notifications-open = Apri lo spazio di lavoro e cancella questo messaggio

# What the list says when a message was opened but the daemon couldn't clear it; it stays listed.
notifications-offline = Non è stato possibile cancellare il messaggio perché il daemon non è raggiungibile. Resta nell’elenco.

# Why a message was written: the agent needs the user to decide.
notifications-reason-need-decision = Serve una tua decisione

# Why a message was written: the agent can't go on.
notifications-reason-blocked = Bloccato

# Why a message was written: the agent thinks its instructions are wrong.
notifications-reason-brief-wrong = L’incarico sembra sbagliato

# Why a message was written: a progress update.
notifications-reason-progress = Aggiornamento sullo stato

# Why a message was written: the agent finished.
notifications-reason-done = Completato
