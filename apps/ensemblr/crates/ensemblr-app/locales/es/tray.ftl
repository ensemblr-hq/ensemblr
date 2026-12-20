## The tray: its tooltip, the close-window and quit notices, the Stop all question and the needs-you notification.

# The tray's tooltip while Workspaces wait for the user. $count is how many.
tray-waiting = { $count ->
    [one] Un espacio de trabajo requiere tu atención
   *[other] { $count } espacios de trabajo requieren tu atención
}

# A notice's summary when the first closed window leaves the app running. $app is the app's name.
tray-still-running = { $app } sigue en ejecución
# That notice's body when no agent runs.
tray-still-running-none = Sigue en la bandeja del sistema. Puedes abrir la aplicación desde allí.
# That notice's body while agents run. $count is how many.
tray-still-running-agents = { $count ->
    [one] 1 agente sigue trabajando. Vuelve a abrir la aplicación desde la bandeja del sistema.
   *[other] { $count } agentes siguen trabajando. Vuelve a abrir la aplicación desde la bandeja del sistema.
}

# A notice's summary after Quit while Sessions run. $app is the app's name.
tray-quit = { $app } se cerró
# That notice's body. $count is how many agents keep working.
tray-quit-agents = { $count ->
    [one] 1 agente sigue trabajando a través del servicio en segundo plano.
   *[other] { $count } agentes siguen trabajando a través del servicio en segundo plano.
}

# What a notification says under a Workspace's name when an agent waits for approval.
tray-needs-you-approval = Un agente necesita tu aprobación
# What a notification says when an agent has a question.
tray-needs-you-question = Un agente tiene una pregunta para ti
# What a notification says when a script waits for a password.
tray-needs-you-password = Un script espera una contraseña
# What a notification says when a plan is ready for review.
tray-needs-you-plan = Un agente tiene un plan para que lo revises

# The question before Stop all agents and quit when only the daemon runs.
tray-stop-all-title-none = ¿Detener el servicio en segundo plano y salir?
# The question before Stop all agents and quit. $count is how many Sessions run.
tray-stop-all-title = { $count ->
    [one] ¿Detener 1 sesión y salir?
   *[other] ¿Detener { $count } sesiones y salir?
}
# What that question says under its title.
tray-stop-all-body = Se detendrán todos los agentes en este equipo, incluso si tienen un turno en curso. También se detendrá su servicio en segundo plano. Los agentes en otros equipos seguirán trabajando.
# The button that stops them; keep it short.
tray-stop-all-ok = Detener y salir

# What a notification on the lock screen says when an agent has an update; it names no Workspace or Session.
tray-agent-update = Un agente tiene novedades.
# A desktop notification's default action, as a server that shows actions labels it.
tray-notification-open = Abrir

# What a notification says when an agent left the user a message no Concierge could take.
tray-needs-you-notification = Un agente te ha dejado un mensaje
