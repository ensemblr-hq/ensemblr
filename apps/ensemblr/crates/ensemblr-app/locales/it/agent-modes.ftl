## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = Modalità piano
# The AFK toggle.
# Same as English.
agent-modes-afk = AFK
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = Legge e prepara un piano. Per scrivere attende la tua approvazione.
# What AFK does.
agent-modes-afk-does = Lavora senza chiederti nulla. Apre una pull request, ma non fa mai il merge.
# The review bar while a plan waits.
agent-modes-plan-ready-titled = Piano da rivedere · { $title }
# Why the draft can't be sent while a plan waits, and what happens to it.
agent-modes-locked = L’invio attende la tua decisione. Il testo che scrivi parte quando selezioni «Approva».
# The review bar while the user refines the plan.
agent-modes-refining = Stai perfezionando il piano: invia le modifiche
# Opens the plan.
agent-modes-open-plan = Apri il piano
# Open plan's tooltip.
agent-modes-open-plan-does = Mostra il piano completo
# Approves the plan.
agent-modes-approve = Approva
# Approve's tooltip.
agent-modes-approve-does = La modalità piano si disattiva e l’agente attua il piano
# Asks for changes.
agent-modes-refine = Perfeziona
# Refine's tooltip.
agent-modes-refine-does = Indica cosa cambiare. L’agente rivede l’intero piano
# Hands the plan to a new chat.
agent-modes-hand-off = Passa il piano
# Hand off's tooltip.
agent-modes-hand-off-does = Una nuova chat in questo spazio di lavoro attua il piano
# Hand off on this chat's model.
agent-modes-same-model = Stesso modello
# The Plan card's revision.
agent-modes-revision = Revisione { $revision }
# Under a cut plan.
agent-modes-show-more = Mostra altro
# Under an opened plan.
agent-modes-show-less = Mostra meno
# The timeline's line for a decision on the plan. Case: approved.
agent-modes-decided-approved = Hai approvato il piano
# The timeline's line for a decision on the plan. Case: refining.
agent-modes-decided-refining = Hai chiesto di modificare il piano
# The timeline's line for a decision on the plan. Case: handed-off.
agent-modes-decided-handed-off = Hai passato il piano a una nuova chat
# The timeline's line for a decision on the plan. Case: dismissed.
agent-modes-decided-dismissed = La modalità piano si è disattivata e il piano è stato accantonato
# The compute queue's panel.
agent-modes-queue = Coda di calcolo
# The panel's count badge, as the screen reader says it.
agent-modes-jobs = { $count ->
        [one] { $count } processo
       *[other] { $count } processi
    }
# A job that waits for a slot.
agent-modes-queued = In coda, posizione { $position }
# Runs a queued job now, past the slots.
agent-modes-start-now = Avvia ora
# Cancels a job.
agent-modes-cancel = Annulla
# Opens a job's log.
agent-modes-open-log = Apri il log
# A job's Workspace, `place`, on the Machine `machine` whose queue it is in, while the app has several Environments.
# Same as English.
agent-modes-on-machine = { $place } · { $machine }
# Show Compute Queue with nothing in it.
agent-modes-queue-empty = La coda di calcolo è vuota.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-workspace = Si trova in { $path }, nel suo spazio di lavoro.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-place = Si trova in { $path }, in { $place }.

# A mode toggle's tooltip while the mode is on: its name, then what it does.
agent-modes-toggle-tip-on = { $name }: attiva. { $does }
# A mode toggle's tooltip while the mode is off: its name, then what it does.
agent-modes-toggle-tip-off = { $name }: disattivata. { $does }

# The review bar while a plan waits and has no title.
agent-modes-plan-ready-untitled = Piano da rivedere

# A job that runs, with the time it has run as hours:minutes:seconds or minutes:seconds.
agent-modes-running = In esecuzione da { $time }
