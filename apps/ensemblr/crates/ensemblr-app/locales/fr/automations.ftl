## Every word of a Project's automations (ADR 0250): the section's rows, their refusals and the lines that name an automation elsewhere.

# The Automations section's title.
automations-title = Automatisations

# What the section is for, under its title.

# The Project declares no automation.

# The automations are on their way.
automations-loading = Lecture des automatisations…

# An automation that has no run to show yet.
automations-never-ran = Pas encore exécutée

# An automation's command changed while the section was open. $name is the automation.
automations-notice-changed = { $name } a changé pendant que vous regardiez. Ce qu'elle exécute maintenant est affiché ; vérifiez avant d'activer.

# The Project's automation checkout couldn't be updated. $reason is the daemon's reason.
automations-fetch-error = Impossible de récupérer les derniers réglages depuis le dépôt git distant : { $reason }. D'ici là, rien de nouveau ne démarre. Les lignes montrent la dernière version lue.

# How often an automation fires. $every is a span such as 15m.
automations-every = Toutes les { $every }

# How long a run may take before it is stopped. $timeout is a span such as 1h.
automations-timeout = S'arrête après { $timeout }

# State chip: the automation is off.

# State chip: the automation is on.

# State chip: the declared command is not the one that was turned on.

# State chip: the latest run failed.

# Why a changed automation does not run.

# When the next run is due. $span is the time from now, such as 12m.

# A run's outcome: waiting in the Compute queue.
automations-outcome-queued = En file d'attente

# A run's outcome: running now.
automations-outcome-running = En cours

# A run's outcome: it succeeded.
automations-outcome-succeeded = Réussie

# A run's outcome: it failed.
automations-outcome-failed = Échouée

# A run's outcome: it ran out of time.
automations-outcome-timed-out = Délai dépassé

# A run's outcome: it was cancelled.
automations-outcome-cancelled = Annulée

# A run's outcome: the checkout couldn't be fetched, so nothing ran.
automations-outcome-fetch-failed = Récupération échouée

# The latest run. $outcome is its outcome, $span how long ago, such as 3h.
automations-last-run = { $outcome } il y a { $span }

# The latest run, with the code its command exited with. $outcome, $span, $code.
automations-last-run-exit = { $outcome } il y a { $span } · code { $code }

# The switch's label and tooltip. $name is the automation.
automations-switch = Exécuter { $name } à son intervalle

# Opens the latest run's log.

# Runs an automation now.
automations-run-now = Exécuter maintenant

# Run now's tooltip while it can run.

# Run now's tooltip while the automation is off.

# Run now's tooltip while the command changed.

# Run now's tooltip while a run holds the Project.
automations-run-now-busy = Une exécution occupe ce projet. Attendez qu'elle se termine.

# The log is on its way.
automations-log-loading = Lecture du journal…

# The run wrote nothing.
automations-log-empty = L'exécution n'a rien écrit.

# Only the end of the log is shown.
automations-log-truncated = Le journal est tronqué : seule sa fin est affichée.

# Closes the log panel.
automations-log-close = Fermer

# What a Session an automation's run started says of its start. $name is the automation.
automations-started-by = Lancée par l'automatisation { $name }

# What a compute-queue job of an automation is for, in place of a Workspace's name.
automations-job-place = automatisation { $project }/{ $automation }

# The title of a compute-queue job of an automation, in place of the label a Workspace job carries.
automations-job-title = automatisation { $automation }

# The daemon refused: no such automation. $name.
automations-failure-unknown = Aucune automatisation { $name } n'est déclarée.

# The daemon refused: the automation checkout isn't ready. $reason.
automations-failure-no-checkout = La copie d'automatisation du projet n'est pas prête : { $reason }

# The daemon refused: the command changed since it was shown. $name.
automations-failure-command-changed = { $name } a changé depuis son affichage.
automations-failure-repository-unknown = { $name } n'a pas été activée, car le dépôt qu'elle lirait ne peut pas être identifié. { $reason }

# The daemon refused: the automation is off. $name.
automations-failure-off = { $name } est désactivée. Activez-la d'abord.

# The daemon refused: the command changed since it was turned on. $name.
automations-failure-changed = Ce qu'exécute { $name } a changé depuis son activation. Activez-la de nouveau.

# The daemon refused: a run holds the Project. $running is the automation that runs.
automations-failure-busy = Une exécution de { $running } occupe ce projet. Attendez qu'elle se termine.

# The daemon refused: no such run.
automations-failure-unknown-run = Cette exécution n'existe plus.

# The daemon refused: its store of automations failed.
automations-failure-store-failed = Ensemblr n'a pas pu lire ni écrire l'état des automatisations.

# Run now's tooltip and refusal: another Machine runs automations. $machine is it.
automations-held-elsewhere = S'exécute uniquement sur { $machine }.
automations-held-repository-unreadable = { $machine } ne peut pas lire le dépôt git distant de ce dépôt. Vérifiez le clone sur cette machine.
automations-held-unknown-work = L'espace de travail { $workspace } d'une prise en charge est encore ouvert sur { $machine }, et les tickets qu'il détient ne peuvent pas y être lus. Archivez cet espace de travail, ou clonez de nouveau son dépôt s'il manque.

# The same, and a switch's tooltip: no Machine is chosen.
automations-held-none = Choisissez d'abord la machine qui exécute les automatisations.

# Run now's tooltip and refusal: the selected Machine waits. $stopping are the names.
automations-held-waiting = En attente de l'arrêt de { $stopping }.

# Run now's tooltip and refusal: the Machine hasn't asked its Fleet yet.
automations-held-asking = Elle interroge d'abord la flotte. Réessayez dans un instant.

# Run now's tooltip and refusal: the Machine is leaving its Fleet.
automations-held-leaving = Cette machine est en train de quitter sa flotte.

# Run now's tooltip and refusal, the selected Machine's row and the Fleet's card: members don't admit it. $machine is the selected one, $machines the members.
automations-held-turned-away = { $machine } n'est pas admise par { $machines } et ne démarre donc aucune automatisation. Vérifiez sur { $machines } si { $machine } a été retirée de la flotte. Une machine qui ne reviendra pas peut être retirée de la flotte.

# The daemon refused: the selection changed while the question was open.
automations-failure-selection-changed = Le choix a changé entre-temps, rien n'a donc été fait.

# The daemon refused: the key names no member.
automations-failure-not-a-member = Cette machine n'est plus dans votre flotte.

# Why nothing starts: $repository, on $machine, takes the same issues. $source is the kind of what they share and $name its name.
automations-held-shared = { $source ->
        [linear-team] { $repository } sur { $machine } prend des tickets de la même équipe Linear, { $name }. Les deux doivent s'exécuter sur une seule machine.
        [linear-project] { $repository } sur { $machine } prend des tickets du même projet Linear, { $name }. Les deux doivent s'exécuter sur une seule machine.
        [kaneo] { $repository } sur { $machine } prend des tickets du même projet Kaneo, { $name }. Les deux doivent s'exécuter sur une seule machine.
       *[forge] { $repository } sur { $machine } prend aussi des tickets de { $name }. Les deux doivent s'exécuter sur une seule machine.
    }
