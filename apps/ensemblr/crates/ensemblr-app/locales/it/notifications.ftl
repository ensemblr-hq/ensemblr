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

# The title when an automation can't run. $automation is its name, $repository the repository's.
notifications-automation-cant-run = { $automation } non può essere eseguita in { $repository }

# The title when an automation starts to fail.
notifications-automation-failing = { $automation } sta fallendo in { $repository }

# Under that title.
notifications-automation-failing-body = L’ultima esecuzione non è riuscita.

# The body when git couldn't fetch, so nothing of a repository runs.
notifications-automation-fetch-failed-body = Non è stato possibile recuperare le impostazioni più recenti dal remoto git. Finché non riesce, non parte niente di nuovo.

# The title when a merged automation can be turned on.
notifications-automation-ready = { $automation } è pronta da attivare in { $repository }

# Under that title.
notifications-automation-ready-body = Il suo branch è stato unito.

# The title when several automations can't run for one reason.
notifications-automation-cant-run-many = { $count ->
    [one] 1 automazione non può essere eseguita
   *[other] { $count } automazioni non possono essere eseguite
}

# The title when several automations of one repository start to fail.
notifications-automation-failing-many = { $count ->
    [one] 1 automazione sta fallendo in { $repository }
   *[other] { $count } automazioni stanno fallendo in { $repository }
}

# Under that title.
notifications-automation-failing-many-body = Le loro ultime esecuzioni non sono riuscite.

# The title when several automations of one repository can be turned on.
notifications-automation-ready-many = { $count ->
    [one] 1 automazione è pronta da attivare in { $repository }
   *[other] { $count } automazioni sono pronte da attivare in { $repository }
}

# Under that title.
notifications-automation-ready-many-body = Il loro branch è stato unito.

# On a lock screen, with no names.
notifications-automation-cant-run-private = Un’automazione non può essere eseguita

# On a lock screen, with no names.
notifications-automation-failing-private = Un’automazione sta fallendo

# On a lock screen, with no names.
notifications-automation-ready-private = Un’automazione è pronta da attivare

# The button on the toast, which opens the repository's automations.
notifications-automation-review = Controlla
