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

# The title when an automation can't run. $automation is its name, $repository the repository's.
notifications-automation-cant-run = { $automation } no puede ejecutarse en { $repository }

# The title when an automation starts to fail.
notifications-automation-failing = { $automation } está fallando en { $repository }

# Under that title.
notifications-automation-failing-body = Su última ejecución falló.

# The body when git couldn't fetch, so nothing of a repository runs.
notifications-automation-fetch-failed-body = No se pudo obtener la configuración más reciente del remoto de git. Hasta que funcione, no empieza nada nuevo.

# The title when a merged automation can be turned on.
notifications-automation-ready = { $automation } está lista para activarse en { $repository }

# Under that title.
notifications-automation-ready-body = Su rama se ha fusionado.

# The title when several automations can't run for one reason.
notifications-automation-cant-run-many = { $count ->
    [one] 1 automatización no puede ejecutarse
   *[other] { $count } automatizaciones no pueden ejecutarse
}

# The title when several automations of one repository start to fail.
notifications-automation-failing-many = { $count ->
    [one] 1 automatización está fallando en { $repository }
   *[other] { $count } automatizaciones están fallando en { $repository }
}

# Under that title.
notifications-automation-failing-many-body = Sus últimas ejecuciones fallaron.

# The title when several automations of one repository can be turned on.
notifications-automation-ready-many = { $count ->
    [one] 1 automatización está lista para activarse en { $repository }
   *[other] { $count } automatizaciones están listas para activarse en { $repository }
}

# Under that title.
notifications-automation-ready-many-body = Su rama se ha fusionado.

# On a lock screen, with no names.
notifications-automation-cant-run-private = Una automatización no puede ejecutarse

# On a lock screen, with no names.
notifications-automation-failing-private = Una automatización está fallando

# On a lock screen, with no names.
notifications-automation-ready-private = Una automatización está lista para activarse

# The button on the toast, which opens the repository's automations.
notifications-automation-review = Revisar
