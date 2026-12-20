## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = Modalità piano
# The AFK toggle.
# Same as English.
agent-modes-afk = AFK
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = Legge e prepara un piano. Per scrivere attende la tua approvazione.
# What AFK does.
agent-modes-afk-does = Lavora senza chiederti nulla. Apre una pull request o una richiesta di merge, ma non esegue mai il merge.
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

# The job card the compute queue's rows open on hover.
# The job card's label for who queued the job.
agent-modes-card-queued-by = Messo in coda da
# Who queued a job the user put in the queue themselves.
agent-modes-card-you = Tu
# The job card's label for when the job was queued.
agent-modes-card-queued = In coda dalle
# The job card's label for the job's Workspace.
agent-modes-card-workspace = Spazio di lavoro
# Who queued a job an automation started, in the job card's Queued by row.
agent-modes-card-automation = Automazione
# The job card's label for what an automation's job belongs to, which is no Workspace.
agent-modes-card-belongs-to = Appartiene a
# The job card's label for where the job runs: a Child worktree and a folder in it.
agent-modes-card-runs-in = Eseguito in
# The job card's label for the job's log file.
# Same as English.
agent-modes-card-log = Log
# The job card's label for the latest earlier run of the command.
agent-modes-card-last-run = Ultima esecuzione
# The job card's label for what the job's processes use.
agent-modes-card-usage = Utilizzo
# When a job that runs was queued, `time`, and how long it waited for a slot, `waited`.
agent-modes-card-queued-waited = { $time } · attesa di { $waited }
# The folder `folder` a job runs in, inside the Child worktree `worktree`.
# Same as English.
agent-modes-card-runs-in-both = { $worktree } › { $folder }
# The latest earlier run exited with 0 after `duration`, `ago` ago.
agent-modes-card-last-passed = Riuscita in { $duration } · { $ago }
# The latest earlier run exited with the code `code` after `duration`, `ago` ago.
agent-modes-card-last-failed = Fallita dopo { $duration } (codice { $code }) · { $ago }
# The latest earlier run was ended by a signal after `duration`, `ago` ago.
agent-modes-card-last-signal = Interrotta da un segnale dopo { $duration } · { $ago }
# The latest earlier run was cancelled after `duration`, `ago` ago.
agent-modes-card-last-cancelled = Annullata dopo { $duration } · { $ago }
# What a job's processes use: CPU, `cpu`, resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-cpu = { $cpu } di CPU · { $memory } · { $processes ->
        [one] 1 processo
       *[other] { $processes } processi
    }
# What a job's processes use before a CPU reading exists: resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-idle = { $memory } · { $processes ->
        [one] 1 processo
       *[other] { $processes } processi
    }
# A CPU share in whole percent of one core.
agent-modes-card-percent = { $percent }%
# The job card's status line for a running job: how long it has run, `elapsed`, of the typical duration, `typical`.
agent-modes-card-status-progress = { $elapsed } di { $typical }
# The job card's status line for a running job past the typical duration: how long it has run, `elapsed`, and by how much it is over, `over`.
agent-modes-card-status-over = { $elapsed } di { $typical } · { $over } oltre
# The job card's status line for a queued job: its place in line, `position`, from 1, and how long it has waited, `waited`.
agent-modes-card-status-queued = n. { $position } in coda · in attesa da { $waited }
# The job card's status line for a running job with no earlier run to measure against: how long it has run, `elapsed`.
agent-modes-card-status-running = In esecuzione da { $elapsed }
# The job card's status line for a queued job whose command ran before: place in line `position`, wait `waited`, and the typical duration `typical`.
agent-modes-card-status-queued-usually = n. { $position } in coda · in attesa da { $waited } · di solito { $typical }
# The job card's history line when the command never ran before.
agent-modes-card-no-history = Nessuna esecuzione precedente
