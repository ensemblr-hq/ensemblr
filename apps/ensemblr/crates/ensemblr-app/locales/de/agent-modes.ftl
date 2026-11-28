## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = Planmodus
# The AFK toggle.
# Same as English.
agent-modes-afk = AFK
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = Liest und plant. Geschrieben wird erst nach Ihrer Genehmigung.
# What AFK does.
agent-modes-afk-does = Arbeitet ohne Rückfragen. Öffnet Pull Requests, führt sie aber nie zusammen.
# The review bar while a plan waits.
agent-modes-plan-ready-titled = Plan bereit zum Review · { $title }
# Why the draft can't be sent while a plan waits, and what happens to it.
agent-modes-locked = Ihre Nachricht wird gesendet, sobald Sie den Plan genehmigen.
# The review bar while the user refines the plan.
agent-modes-refining = Plan wird überarbeitet; senden Sie Ihre Änderungen
# Opens the plan.
agent-modes-open-plan = Plan öffnen
# Open plan's tooltip.
agent-modes-open-plan-does = Ganzen Plan zeigen
# Approves the plan.
agent-modes-approve = Genehmigen
# Approve's tooltip.
agent-modes-approve-does = Der Planmodus endet und der Agent setzt den Plan um
# Asks for changes.
agent-modes-refine = Überarbeiten
# Refine's tooltip.
agent-modes-refine-does = Schreiben Sie, was sich ändern soll; der Agent überarbeitet den ganzen Plan
# Hands the plan to a new chat.
agent-modes-hand-off = Übergeben
# Hand off's tooltip.
agent-modes-hand-off-does = Ein neuer Chat in diesem Workspace setzt den Plan um
# Hand off on this chat's model.
agent-modes-same-model = Gleiches Modell
# The Plan card's revision.
# Same as English.
agent-modes-revision = Revision { $revision }
# Under a cut plan.
agent-modes-show-more = Mehr zeigen
# Under an opened plan.
agent-modes-show-less = Weniger zeigen
# The timeline's line for a decision on the plan. Case: approved.
agent-modes-decided-approved = Sie haben den Plan genehmigt
# The timeline's line for a decision on the plan. Case: refining.
agent-modes-decided-refining = Sie haben Änderungen am Plan verlangt
# The timeline's line for a decision on the plan. Case: handed-off.
agent-modes-decided-handed-off = Sie haben den Plan an einen neuen Chat übergeben
# The timeline's line for a decision on the plan. Case: dismissed.
agent-modes-decided-dismissed = Der Planmodus endete; der Plan wurde beiseitegelegt
# The compute queue's panel.
agent-modes-queue = Rechenwarteschlange
# The panel's count badge, as the screen reader says it.
agent-modes-jobs = { $count ->
        [one] { $count } Job
       *[other] { $count } Jobs
    }
# A job that waits for a slot.
agent-modes-queued = In Warteschlange #{ $position }
# Runs a queued job now, past the slots.
agent-modes-start-now = Jetzt starten
# Cancels a job.
agent-modes-cancel = Abbrechen
# Opens a job's log.
agent-modes-open-log = Protokoll öffnen
# A job's Workspace, `place`, on the Machine `machine` whose queue it is in, while the app has several Environments.
agent-modes-on-machine = { $place } · { $machine }
# Show Compute Queue with nothing in it.
agent-modes-queue-empty = Die Rechenwarteschlange ist leer.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-workspace = Sie liegt als { $path } in ihrem Workspace.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-place = Sie liegt als { $path } in { $place }.

# A mode toggle's tooltip while the mode is on: its name, then what it does.
agent-modes-toggle-tip-on = { $name }: an. { $does }
# A mode toggle's tooltip while the mode is off: its name, then what it does.
agent-modes-toggle-tip-off = { $name }: aus. { $does }

# The review bar while a plan waits and has no title.
agent-modes-plan-ready-untitled = Plan bereit zum Review

# A job that runs, with the time it has run as hours:minutes:seconds or minutes:seconds.
agent-modes-running = Läuft seit { $time }
