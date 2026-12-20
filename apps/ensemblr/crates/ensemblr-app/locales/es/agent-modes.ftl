## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = Modo de planificación
# The AFK toggle.
# Same as English.
agent-modes-afk = AFK
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = Lee y planifica. Solo escribe cuando apruebas el plan.
# What AFK does.
agent-modes-afk-does = Trabaja sin consultarte. Abre una pull request o una solicitud de fusión, pero nunca la fusiona.
# The review bar while a plan waits.
agent-modes-plan-ready-titled = Plan listo para revisión · { $title }
# Why the draft can't be sent while a plan waits, and what happens to it.
agent-modes-locked = El envío queda pendiente de tu decisión. Lo que escribas se envía al aprobar.
# The review bar while the user refines the plan.
agent-modes-refining = Ajustando el plan. Envía los cambios que quieras hacer.
# Opens the plan.
agent-modes-open-plan = Abrir plan
# Open plan's tooltip.
agent-modes-open-plan-does = Mostrar el plan completo
# Approves the plan.
agent-modes-approve = Aprobar
# Approve's tooltip.
agent-modes-approve-does = Se desactiva el modo de planificación y el agente implementa el plan
# Asks for changes.
agent-modes-refine = Ajustar
# Refine's tooltip.
agent-modes-refine-does = Escribe qué quieres cambiar. El agente revisará todo el plan.
# Hands the plan to a new chat.
agent-modes-hand-off = Delegar
# Hand off's tooltip.
agent-modes-hand-off-does = Un chat nuevo en este espacio de trabajo implementa el plan
# Hand off on this chat's model.
agent-modes-same-model = Mismo modelo
# The Plan card's revision.
agent-modes-revision = Revisión { $revision }
# Under a cut plan.
agent-modes-show-more = Mostrar más
# Under an opened plan.
agent-modes-show-less = Mostrar menos
# The timeline's line for a decision on the plan. Case: approved.
agent-modes-decided-approved = Aprobaste el plan
# The timeline's line for a decision on the plan. Case: refining.
agent-modes-decided-refining = Pediste cambios en el plan
# The timeline's line for a decision on the plan. Case: handed-off.
agent-modes-decided-handed-off = Delegaste el plan a un chat nuevo
# The timeline's line for a decision on the plan. Case: dismissed.
agent-modes-decided-dismissed = Se desactivó el modo de planificación y se descartó el plan
# The compute queue's panel.
agent-modes-queue = Cola de ejecución
# The panel's count badge, as the screen reader says it.
agent-modes-jobs = { $count ->
        [one] { $count } trabajo
       *[other] { $count } trabajos
    }
# A job that waits for a slot.
agent-modes-queued = En cola (n.º { $position })
# Runs a queued job now, past the slots.
agent-modes-start-now = Iniciar ahora
# Cancels a job.
agent-modes-cancel = Cancelar
# Opens a job's log.
agent-modes-open-log = Abrir registro
# A job's Workspace, `place`, on the Machine `machine` whose queue it is in, while the app has several Environments.
# Same as English.
agent-modes-on-machine = { $place } · { $machine }
# Show Compute Queue with nothing in it.
agent-modes-queue-empty = La cola de ejecución está vacía.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-workspace = Está en { $path }, dentro de su espacio de trabajo.
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-place = Está en { $path }, en { $place }.

# A mode toggle's tooltip while the mode is on: its name, then what it does.
agent-modes-toggle-tip-on = { $name } (activado). { $does }
# A mode toggle's tooltip while the mode is off: its name, then what it does.
agent-modes-toggle-tip-off = { $name } (desactivado). { $does }

# The review bar while a plan waits and has no title.
agent-modes-plan-ready-untitled = Plan listo para revisión

# The job card the compute queue's rows open on hover.
# The job card's label for who queued the job.
agent-modes-card-queued-by = Puesto en cola por
# Who queued a job the user put in the queue themselves.
agent-modes-card-you = Tú
# The job card's label for when the job was queued.
agent-modes-card-queued = En cola desde
# The job card's label for the job's Workspace.
agent-modes-card-workspace = Espacio de trabajo
# Who queued a job an automation started, in the job card's Queued by row.
agent-modes-card-automation = Automatización
# The job card's label for what an automation's job belongs to, which is no Workspace.
agent-modes-card-belongs-to = Pertenece a
# The job card's label for where the job runs: a Child worktree and a folder in it.
agent-modes-card-runs-in = Se ejecuta en
# The job card's label for the job's log file.
agent-modes-card-log = Registro
# The job card's label for the latest earlier run of the command.
agent-modes-card-last-run = Última ejecución
# The job card's label for what the job's processes use.
agent-modes-card-usage = Uso
# When a job that runs was queued, `time`, and how long it waited for a slot, `waited`.
agent-modes-card-queued-waited = { $time } · esperó { $waited }
# The folder `folder` a job runs in, inside the Child worktree `worktree`.
agent-modes-card-runs-in-both = { $worktree } › { $folder }
# The latest earlier run exited with 0 after `duration`, `ago` ago.
agent-modes-card-last-passed = Correcta en { $duration } · { $ago }
# The latest earlier run exited with the code `code` after `duration`, `ago` ago.
agent-modes-card-last-failed = Falló tras { $duration } (código { $code }) · { $ago }
# The latest earlier run was ended by a signal after `duration`, `ago` ago.
agent-modes-card-last-signal = Detenida por una señal tras { $duration } · { $ago }
# The latest earlier run was cancelled after `duration`, `ago` ago.
agent-modes-card-last-cancelled = Cancelada tras { $duration } · { $ago }
# What a job's processes use: CPU, `cpu`, resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-cpu = { $cpu } de CPU · { $memory } · { $processes ->
        [one] 1 proceso
       *[other] { $processes } procesos
    }
# What a job's processes use before a CPU reading exists: resident memory, `memory`, and how many processes there are.
agent-modes-card-usage-idle = { $memory } · { $processes ->
        [one] 1 proceso
       *[other] { $processes } procesos
    }
# A CPU share in whole percent of one core.
agent-modes-card-percent = { $percent } %
# The job card's status line for a running job: how long it has run, `elapsed`, of the typical duration, `typical`.
agent-modes-card-status-progress = { $elapsed } de { $typical }
# The job card's status line for a running job past the typical duration: how long it has run, `elapsed`, and by how much it is over, `over`.
agent-modes-card-status-over = { $elapsed } de { $typical } · { $over } de más
# The job card's status line for a queued job: its place in line, `position`, from 1, and how long it has waited, `waited`.
agent-modes-card-status-queued = n.º { $position } en la cola · esperando { $waited }
# The job card's status line for a running job with no earlier run to measure against: how long it has run, `elapsed`.
agent-modes-card-status-running = En ejecución desde hace { $elapsed }
# The job card's status line for a queued job whose command ran before: place in line `position`, wait `waited`, and the typical duration `typical`.
agent-modes-card-status-queued-usually = n.º { $position } en la cola · esperando { $waited } · normalmente { $typical }
# The job card's history line when the command never ran before.
agent-modes-card-no-history = Sin ejecuciones anteriores
