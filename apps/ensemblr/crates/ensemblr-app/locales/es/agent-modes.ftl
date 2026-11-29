## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = Modo de planificación
# The AFK toggle.
# Same as English.
agent-modes-afk = AFK
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = Lee y planifica. Solo escribe cuando apruebas el plan.
# What AFK does.
agent-modes-afk-does = Trabaja sin consultarte. Abre una pull request, pero nunca la fusiona.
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

# A job that runs, with the time it has run as hours:minutes:seconds or minutes:seconds.
agent-modes-running = En ejecución desde hace { $time }
