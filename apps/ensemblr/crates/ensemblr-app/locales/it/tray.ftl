## The tray: its tooltip, the close-window and quit notices, the Stop all question and the needs-you notification.

# The tray's tooltip while Workspaces wait for the user. $count is how many.
tray-waiting = { $count ->
        [one] Tocca a te in uno spazio di lavoro
       *[other] Tocca a te in { $count } spazi di lavoro
    }

# A notice's summary when the first closed window leaves the app running. $app is the app's name.
tray-still-running = { $app } è ancora in esecuzione
# That notice's body when no agent runs.
tray-still-running-none = Resta nell’area di notifica: aprilo da lì.
# That notice's body while agents run. $count is how many.
tray-still-running-agents = { $count ->
    [one] 1 agente continua a lavorare. Riapri Ensemblr dall’area di notifica.
   *[other] { $count } agenti continuano a lavorare. Riapri Ensemblr dall’area di notifica.
}

# A notice's summary after Quit while Sessions run. $app is the app's name.
tray-quit = { $app } si è chiuso
# That notice's body. $count is how many agents keep working.
tray-quit-agents = { $count ->
    [one] 1 agente continua a lavorare. Il demone lo mantiene in esecuzione.
   *[other] { $count } agenti continuano a lavorare. Il demone li mantiene in esecuzione.
}

# What a notification says under a Workspace's name when an agent waits for approval.
tray-needs-you-approval = Un agente aspetta la tua approvazione
# What a notification says when an agent has a question.
tray-needs-you-question = Un agente ha una domanda per te
# What a notification says when a script waits for a password.
tray-needs-you-password = Uno script aspetta una password
# What a notification says when a plan is ready for review.
tray-needs-you-plan = Il piano di un agente aspetta la tua revisione

# The question before Stop all agents and quit when only the daemon runs.
tray-stop-all-title-none = Fermare il demone e uscire?
# The question before Stop all agents and quit. $count is how many Sessions run.
tray-stop-all-title = { $count ->
    [one] Fermare 1 sessione e uscire?
   *[other] Fermare { $count } sessioni e uscire?
}
# What that question says under its title.
tray-stop-all-body = Tutti gli agenti su questa macchina si fermano a metà turno, e con loro il demone. Gli agenti su altre macchine continuano a funzionare.
# The button that stops them; keep it short.
tray-stop-all-ok = Ferma ed esci

# What a notification on the lock screen says when an agent has an update; it names no Workspace or Session.
tray-agent-update = Un agente ha un aggiornamento.
# A desktop notification's default action, as a server that shows actions labels it.
tray-notification-open = Apri

# What a notification says when an agent left the user a message no Concierge could take.
tray-needs-you-notification = Un agente ti ha lasciato un messaggio
