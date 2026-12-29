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

# The title when an automation can't run. $automation is its name, $repository the repository's.
notifications-automation-cant-run = { $automation } ne peut pas s’exécuter dans { $repository }

# The title when an automation starts to fail.
notifications-automation-failing = { $automation } échoue dans { $repository }

# Under that title.
notifications-automation-failing-body = Sa dernière exécution a échoué.

# The body when git couldn't fetch, so nothing of a repository runs.
notifications-automation-fetch-failed-body = Impossible de récupérer les derniers réglages depuis le dépôt git distant. D’ici là, rien de nouveau ne démarre.

# The title when a merged automation can be turned on.
notifications-automation-ready = { $automation } est prête à être activée dans { $repository }

# Under that title.
notifications-automation-ready-body = Sa branche a été fusionnée.

# The title when several automations can't run for one reason.
notifications-automation-cant-run-many = { $count ->
    [one] 1 automatisation ne peut pas s’exécuter
   *[other] { $count } automatisations ne peuvent pas s’exécuter
}

# The title when several automations of one repository start to fail.
notifications-automation-failing-many = { $count ->
    [one] 1 automatisation échoue dans { $repository }
   *[other] { $count } automatisations échouent dans { $repository }
}

# Under that title.
notifications-automation-failing-many-body = Leurs dernières exécutions ont échoué.

# The title when several automations of one repository can be turned on.
notifications-automation-ready-many = { $count ->
    [one] 1 automatisation est prête à être activée dans { $repository }
   *[other] { $count } automatisations sont prêtes à être activées dans { $repository }
}

# Under that title.
notifications-automation-ready-many-body = Leur branche a été fusionnée.

# On a lock screen, with no names.
notifications-automation-cant-run-private = Une automatisation ne peut pas s’exécuter

# On a lock screen, with no names.
notifications-automation-failing-private = Une automatisation échoue

# On a lock screen, with no names.
notifications-automation-ready-private = Une automatisation est prête à être activée

# The button on the toast, which opens the repository's automations.
notifications-automation-review = Examiner
