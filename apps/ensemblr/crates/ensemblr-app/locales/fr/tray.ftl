## The tray: its tooltip, the close-window and quit notices, the Stop all question and the needs-you notification.

# The tray's tooltip while Workspaces wait for the user. $count is how many.
tray-waiting = { $count ->
    [one] Un espace de travail a besoin de vous
   *[other] { $count } espaces de travail ont besoin de vous
}

# A notice's summary when the first closed window leaves the app running. $app is the app's name.
tray-still-running = { $app } est toujours en cours d'exécution
# That notice's body when no agent runs.
tray-still-running-none = Il reste dans la barre d'état ; rouvrez-le à partir de là.
# That notice's body while agents run. $count is how many.
tray-still-running-agents = { $count ->
    [one] 1 agent continue de travailler. Rouvrez l'application depuis la barre d'état.
   *[other] { $count } agents continuent de travailler. Rouvrez l'application depuis la barre d'état.
}

# A notice's summary after Quit while Sessions run. $app is the app's name.
tray-quit = { $app } a quitté
# That notice's body. $count is how many agents keep working.
tray-quit-agents = { $count ->
    [one] 1 agent continue de travailler. Le daemon le garde en marche.
   *[other] { $count } agents continuent de travailler. Le daemon les garde en marche.
}

# What a notification says under a Workspace's name when an agent waits for approval.
tray-needs-you-approval = Un agent a besoin de votre approbation
# What a notification says when an agent has a question.
tray-needs-you-question = Un agent a une question pour vous
# What a notification says when a script waits for a password.
tray-needs-you-password = Un script attend un mot de passe
# What a notification says when a plan is ready for review.
tray-needs-you-plan = Le plan d'un agent est prêt à être relu

# The question before Stop all agents and quit when only the daemon runs.
tray-stop-all-title-none = Arrêter le daemon et quitter ?
# The question before Stop all agents and quit. $count is how many Sessions run.
tray-stop-all-title = { $count ->
    [one] Arrêter 1 session et quitter ?
   *[other] Arrêter { $count } sessions et quitter ?
}
# What that question says under its title.
tray-stop-all-body = Tous les agents de cette machine s'arrêtent en plein tour, ainsi que son daemon. Les agents des autres machines continuent de tourner.
# The button that stops them; keep it short.
tray-stop-all-ok = Arrêter et quitter

# What a notification on the lock screen says when an agent has an update; it names no Workspace or Session.
tray-agent-update = Un agent a du nouveau.
# A desktop notification's default action, as a server that shows actions labels it.
tray-notification-open = Ouvrir

# What a notification says when an agent left the user a message no Concierge could take.
tray-needs-you-notification = Un agent vous a laissé un message
