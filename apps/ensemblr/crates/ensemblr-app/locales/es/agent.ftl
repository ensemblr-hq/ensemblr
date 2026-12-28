## Phase 11's words (ADR 0115): the commands' labels and what each `agent` failure code says, the lead's; Builder A's words for the toggles, the review bar, the Plan card and the queue's panel are in `modes`, Builder C's for chips, the linked row, the checkpoint picker and the restore dialog in `files`.

# What a phase 11 command is called in every menu. Case: toggle-plan-mode.
agent-label-toggle-plan-mode = Modo de planificación
# What a phase 11 command is called in every menu. Case: toggle-afk-mode.
# Same as English.
agent-label-toggle-afk-mode = AFK
# What a phase 11 command is called in every menu. Case: approve-plan.
agent-label-approve-plan = Aprobar plan
# What a phase 11 command is called in every menu. Case: refine-plan.
agent-label-refine-plan = Ajustar plan
# What a phase 11 command is called in every menu. Case: hand-off-plan.
agent-label-hand-off-plan = Delegar plan…
# What a phase 11 command is called in every menu. Case: open-plan.
agent-label-open-plan = Abrir plan
# What a phase 11 command is called in every menu. Case: restore-checkpoint.
agent-label-restore-checkpoint = Restaurar punto de control…
# What a phase 11 command is called in every menu. Case: attach-folder.
agent-label-attach-folder = Adjuntar carpeta…
# What a phase 11 command is called in every menu. Case: link-directory.
agent-label-link-directory = Vincular directorio…
# What a phase 11 command is called in every menu. Case: show-compute-queue.
agent-label-show-compute-queue = Mostrar cola de ejecución
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-review-pending.
agent-failure-plan-tool-disconnected = El modo de planificación no está disponible porque el ejecutor no está conectado a la herramienta de planes de Ensemblr. Vuelve a conectarlo e inténtalo de nuevo.
agent-failure-plan-review-pending = Hay un plan pendiente de revisión. Apruébalo, ajústalo o delégalo primero.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: not-planning.
agent-failure-not-planning = Este chat no está en modo de planificación.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: no-pending-plan.
agent-failure-no-pending-plan = No hay planes pendientes de revisión.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-plan-too-long = El plan supera el límite de { $limit } caracteres.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-write-failed.
agent-failure-plan-write-failed = No se pudo guardar el plan. Se conserva la última versión.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-not-found.
agent-failure-checkpoint-not-found = El punto de control ya no está disponible. Se eliminó o nunca se creó.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-turns-running = { $running ->
        [one] Hay { $running } agente trabajando en este espacio de trabajo. Espera a que termine o detenlo.
       *[other] Hay { $running } agentes trabajando en este espacio de trabajo. Espera a que terminen o detenlos.
    }
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-failed.
agent-failure-checkpoint-failed = No se pudo leer o restaurar el punto de control.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-linked-directory-not-absolute = No se puede vincular { $path } porque la ruta no es absoluta.
# A directory the user tried to link: nothing exists at the path.
agent-failure-linked-directory-missing = No se puede vincular { $path } porque la ruta no existe.
# A directory the user tried to link: the path is a file.
agent-failure-linked-directory-not-directory = No se puede vincular { $path } porque no es una carpeta.
# A directory the user tried to link: the path is the filesystem root.
agent-failure-linked-directory-root = No se puede vincular { $path } porque abarca todo el disco.
# A directory the user tried to link: it is inside the Workspace the agent already reads.
agent-failure-linked-directory-inside-workspace = No hace falta vincular { $path }. Está en el espacio de trabajo y el agente ya puede leerlo.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-too-many-linked-directories = Un chat admite hasta { $limit } directorios vinculados.
# What a phase 11 request's failure says, in a toast: one arm per code. Case: unknown-job.
agent-failure-unknown-job = Ese trabajo ya salió de la cola.
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-connector-locked = No se puede configurar { $server } en esta sesión.
