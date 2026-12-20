## Messages agents left for the user when no Concierge could take them: the sidebar's bell and its list.

# The list's heading, and the bell's name for assistive tools.
notifications-title = Mensajes de agentes

# The bell's tooltip. $count is how many messages are unread.
notifications-unread = { $count ->
    [one] 1 mensaje sin leer de un agente
   *[other] { $count } mensajes sin leer de agentes
}

# What a message shows when its Workspace was removed since it arrived.
notifications-workspace-gone = Un espacio de trabajo que ya no existe

# A row's tooltip: opening it shows the sender's Workspace and clears the message.
notifications-open = Abrir el espacio de trabajo y quitar este mensaje

# What the list says when a message was opened but the daemon couldn't clear it; it stays listed.
notifications-offline = No se pudo quitar el mensaje porque el daemon no responde. Sigue en la lista.

# Why a message was written: the agent needs the user to decide.
notifications-reason-need-decision = Necesita tu decisión

# Why a message was written: the agent can't go on.
notifications-reason-blocked = Bloqueado

# Why a message was written: the agent thinks its instructions are wrong.
notifications-reason-brief-wrong = El encargo parece incorrecto

# Why a message was written: a progress update.
notifications-reason-progress = Actualización de progreso

# Why a message was written: the agent finished.
notifications-reason-done = Terminado
