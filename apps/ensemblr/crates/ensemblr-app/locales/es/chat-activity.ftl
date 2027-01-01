## The activity strip above the composer: the goal, the background work and the two popovers they open.

# The background trigger when the Harness lost contact and its tasks are unknown.
chat-activity-status-unknown = Estado desconocido

# Why the trigger says [`STATUS_UNKNOWN`].
chat-activity-stale-tip = Ensemblr perdió el contacto con el ejecutor. Se muestra el último estado recibido hasta que llegue el siguiente.

# The lost-contact banner over the popover's list.
chat-activity-stale-banner = Último estado recibido. Ensemblr perdió el contacto con el ejecutor. Las filas se actualizarán cuando llegue el siguiente estado.

# The lost-contact banner at one line; [`STALE_BANNER`] is its tooltip.
chat-activity-stale-banner-short = Último estado recibido. Se perdió el contacto con el ejecutor.

# The goal trigger's tooltip.
chat-activity-goal-tip = Mostrar el objetivo

# The goal trigger's tooltip while the status is the last one reported.
chat-activity-goal-stale-tip = Mostrar el objetivo. El ejecutor no ha confirmado este estado desde que se perdió el contacto.

# The goal popover's title.
chat-activity-goal = Objetivo
# The trigger's line while a goal is set. $objective is the goal, on one line.
chat-activity-goal-line = Objetivo: { $objective }

# The background popover's title.
chat-activity-background = Trabajo en segundo plano
# The trigger's line while background work runs. $count is how many.
chat-activity-background-count = Trabajo en segundo plano · { $count }

# The background trigger's label when nothing runs but its popover is still open for the last output.
chat-activity-none-running = Nada en ejecución

# The goal trigger's label where no goal shows: the Harness may or may not have one, so it names no state.
chat-activity-goal-trigger = Objetivo

# The popover when no task runs and none is on show.
chat-activity-no-tasks = No hay tareas en segundo plano.

# The detail of a sub-agent: where its work is. A Claude Code Subagent has no chat of its own; its messages sit in this conversation under the call that launched it.
chat-activity-subagent-output = Su trabajo aparece en esta conversación, debajo de la llamada que lo inició.

# The detail of a sub-agent beside its Show in conversation button, which already says where.
chat-activity-subagent-output-shown = Su trabajo aparece debajo de la llamada que lo inició.

# Scrolls the conversation to the call that launched a sub-agent.
chat-activity-show-in-conversation = Mostrar en la conversación

# [`SHOW_IN_CONVERSATION`]'s tooltip.
chat-activity-show-in-conversation-tip = Cerrar y saltar a la llamada que inició al subagente

# The expanded output's collapser.
chat-activity-show-fewer-lines = Mostrar menos líneas

# What a goal status means, for its tooltip. Case: GoalStatus::Active
chat-activity-goal-status-tip-the-harness-works-toward = El ejecutor trabaja para alcanzar el objetivo.

# What a goal status means, for its tooltip. Case: GoalStatus::Paused
chat-activity-goal-status-tip-the-goal-is-paused = El objetivo está en pausa. Reanúdalo para continuar.

# What a goal status means, for its tooltip. Case: GoalStatus::Blocked
chat-activity-goal-status-tip-the-harness-can-t = El ejecutor no puede avanzar hacia el objetivo.

# What a goal status means, for its tooltip. Case: GoalStatus::UsageLimited
chat-activity-goal-status-tip-the-goal-stopped-on = El objetivo se detuvo al alcanzar el límite de uso del ejecutor.

# What a goal status means, for its tooltip. Case: GoalStatus::BudgetLimited
chat-activity-goal-status-tip-the-goal-stopped-on-2 = El objetivo se detuvo al alcanzar su límite de tokens.

# What a goal status means, for its tooltip. Case: GoalStatus::Complete
chat-activity-goal-status-tip-the-harness-reports-the = El ejecutor indica que alcanzó el objetivo.

# What a goal status means, for its tooltip. Case: GoalStatus::Other(_)
chat-activity-goal-status-tip-the-status-the-harness = Estado comunicado por el ejecutor.

# The goal's labels in its popover.
chat-activity-objective = Objetivo

# The status row's label.
chat-activity-status = Estado

# The usage row's label.
chat-activity-usage = Uso

# The last reason's label.
chat-activity-last-reason = Último motivo

# The goal's actions.
chat-activity-edit = Editar

# Clear the goal.
chat-activity-clear = Borrar

# Pause the goal.
chat-activity-pause = Pausar

# Resume the goal.
chat-activity-resume = Reanudar

# Open the editor with no goal set.
chat-activity-set-goal = Fijar objetivo

# The Edit button's tooltip.
chat-activity-edit-tip = Cambiar el objetivo

# The Clear button's tooltip.
chat-activity-clear-tip = Borrar el objetivo. El ejecutor dejará de trabajar en él.

# The Pause button's tooltip.
chat-activity-pause-tip = Pausar el objetivo hasta que lo reanudes

# The Resume button's tooltip.
chat-activity-resume-tip = Reanudar el trabajo hacia el objetivo

# Why a goal action is off: the Harness has no goal of its own.
chat-activity-no-goal-support = Este ejecutor no permite cambiar el objetivo desde aquí.

# Why a goal action is off: a change is on its way.
chat-activity-goal-pending = Se está aplicando el cambio de objetivo.

# The goal popover with no goal.
chat-activity-no-goal = Sin objetivo

# The goal popover on a Harness that never reports a goal.
chat-activity-no-goal-unknown = Ensemblr no puede saber si hay un objetivo. «Borrar objetivo» elimina cualquier objetivo de este chat.

# The label of Clear where the goal can't be seen: it names what it clears.
chat-activity-clear-goal = Borrar objetivo

# Clear's tooltip where the goal can't be seen: it still sends the clear.
chat-activity-clear-unknown-tip = Ensemblr no puede saber si hay un objetivo, pero enviará la orden de borrado.

# The Set goal button's tooltip.
chat-activity-set-goal-tip = Fijar un objetivo para el agente

# The editor's title over a goal that exists.
chat-activity-edit-title = Editar objetivo

# The Save button's tooltip.
chat-activity-save-tip = Guardar como objetivo

# The goal editor.
chat-activity-editor-objective-placeholder = ¿Qué objetivo debe alcanzar el agente?

# The budget field's label.
chat-activity-budget = Límite de tokens

# The budget field's placeholder.
chat-activity-budget-placeholder = Sin límite

# The budget field's unit, after its digits.
# Same as English.
chat-activity-tokens-unit = tokens

# Save the goal.
chat-activity-save = Guardar objetivo

# Back out of the editor.
chat-activity-cancel = Cancelar

# The empty-objective message.
chat-activity-objective-required = Escribe un objetivo.

# The not-a-number message.
chat-activity-budget-invalid = Escribe un número entero de tokens o deja el campo vacío.

# A task's state, as a word. Case: BackgroundStatus::Running
chat-activity-state-running = En ejecución

# A task's state, as a word. Case: BackgroundStatus::Paused
chat-activity-state-paused = En pausa

# A task's state, as a word. Case: BackgroundStatus::Stopping
chat-activity-state-stopping = Deteniendo…

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Running
chat-activity-state-stale-last-seen-running = Último estado: en ejecución

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Paused
chat-activity-state-stale-last-seen-paused = Último estado: en pausa

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Stopping
chat-activity-state-stale-last-seen-stopping = Último estado: deteniendo

# No output has arrived.
chat-activity-no-output = Aún no hay salida.

# The task has no output to read.
chat-activity-no-output-kind = Este tipo de tarea no tiene salida que mostrar.

# The tail is loading for the first time.
chat-activity-loading-output = Leyendo la salida…

# The Harness can't read output.
chat-activity-no-read = Este ejecutor no puede mostrar la salida de una tarea.

# Nothing is selected.
chat-activity-select-a-task = Selecciona una tarea para ver su salida.

# Opens a task's output tail.
chat-activity-show-output = Mostrar salida

# The Copy button.
chat-activity-copy = Copiar

# The Copy button's tooltip.
chat-activity-copy-tip = Copiar la salida que se muestra

# The Copy button while earlier output was discarded: it copies the retained tail only.
chat-activity-copy-tail = Copiar el final

# Why Copy is off.
chat-activity-copy-off = Aún no hay salida para copiar.

# Why a stop or a goal change is off: Ensemblr lost contact with the Harness.
chat-activity-stale-off = Se perdió el contacto con el ejecutor. No se puede enviar nada hasta que se restablezca.

# The footer's short reason while contact is lost: Stop is off.
chat-activity-stale-stop-note = Para detener la tarea se necesita conexión con el ejecutor

# Why Stop is off: the task already ended.
chat-activity-task-ended = Esta tarea ya terminó.

# The Stop button.
chat-activity-stop = Detener

# The Stop button, while the stop is on its way.
chat-activity-stopping = Deteniendo…

# Why Stop is off: the Harness stops no single task.
chat-activity-no-stop-support = Este ejecutor no puede detener una sola tarea.

# Why Stop is off: the task has no stop of its own.
chat-activity-no-stop-task = Esta tarea no se puede detener por separado. Termina cuando acaba su trabajo o se cierra la sesión.

# Why Stop is off: a sub-agent ends with its turn.
chat-activity-no-stop-subagent = Un subagente no se puede detener por separado. Termina cuando acaba su turno.

# Why Stop is off: it already runs.
chat-activity-stop-pending = Se está enviando la orden de detener la tarea.

# The Harness declined the stop.
chat-activity-stop-refused = El ejecutor rechazó la orden de detener la tarea.

# The stop's reply never came.
chat-activity-stop-unknown = Se envió la orden de detener la tarea. La próxima actualización confirmará el resultado.

# A running task's name in a counted list; the trigger joins these with a dot. $count is how many.
chat-activity-count-running = { $count } en ejecución
chat-activity-count-stopping = { $count } deteniéndose
chat-activity-count-paused = { $count } en pausa
# The background trigger's label after contact was lost. $what is what the strip last counted.
chat-activity-last-seen = Último estado: { $what }
# The compact goal trigger's tooltip. $status is the goal's status, $objective its objective.
chat-activity-goal-compact-tip = Mostrar el objetivo. { $status }: { $objective }
# The compact background trigger's label. $count is how many tasks.
chat-activity-tasks = { $count ->
    [one] { $count } tarea
   *[other] { $count } tareas
}
# The background trigger's tooltip when nothing runs.
chat-activity-background-tip-none = Mostrar el último trabajo en segundo plano
# The background trigger's tooltip. $count is how many tasks.
chat-activity-background-tip = { $count ->
    [one] Mostrar la tarea en segundo plano ({ $count })
   *[other] Mostrar las { $count } tareas en segundo plano
}
# The accessible name of the Stop button of a task. $name is the task.
chat-activity-stop-name = Detener { $name }
# A long command output's expander. $count is how many lines it adds.
chat-activity-show-more-lines = { $count ->
    [one] Mostrar { $count } línea más
   *[other] Mostrar { $count } líneas más
}
# A goal's status as the Harness reports it.
chat-activity-goal-active = Activo
chat-activity-goal-paused = En pausa
chat-activity-goal-blocked = Bloqueado
chat-activity-goal-usage-limited = Límite de uso alcanzado
chat-activity-goal-budget-limited = Límite de tokens alcanzado
chat-activity-goal-complete = Completado
# Usage of a goal: Claude's iterations.
chat-activity-iterations = { $count ->
    [one] { $count } iteración
   *[other] { $count } iteraciones
}
# Usage of a goal: Codex's tokens. $used is a compact count such as 1.2k.
# Same as English.
chat-activity-tokens = { $used } tokens
# Usage of a goal: tokens against the budget. $used and $budget are compact counts.
chat-activity-tokens-of = { $used } de { $budget } tokens
# A count in thousands. $number is such as 1.2 or 10; keep the suffix short.
# Same as English.
chat-activity-compact-thousands = { $number }k
# A count in millions. $number is such as 3.4; keep the suffix short.
# Same as English.
chat-activity-compact-millions = { $number }M
# A duration of whole seconds; keep it short.
chat-activity-elapsed-seconds = { $seconds } s
# A duration of whole minutes; keep it short.
chat-activity-elapsed-minutes = { $minutes } min
# A duration of whole hours; keep it short.
chat-activity-elapsed-hours = { $hours } h
# A duration of hours and minutes; keep it short.
chat-activity-elapsed-hours-minutes = { $hours } h { $minutes } min
# A kind of background work, as a word.
chat-activity-kind-subagent = Subagente
chat-activity-kind-shell = Terminal
# Same as English.
chat-activity-kind-monitor = Monitor
chat-activity-kind-workflow = Flujo de trabajo
chat-activity-kind-mcp-task = Tarea MCP
# The tool a task ran last. $tool is the tool's name.
chat-activity-last-tool = Última herramienta: { $tool }
# The note that a task's output tail was cut. $shown and $total are sizes such as 8 KB.
chat-activity-cut = Se muestran los últimos { $shown } de { $total }.
# The same note when the harness didn't say how much output there was.
chat-activity-cut-unknown = Solo se muestra el final de la salida.
# A size in bytes.
# Same as English.
chat-activity-bytes = { $count } B
# A size in kilobytes. $number is such as 8 or 2.4.
# Same as English.
chat-activity-kilobytes = { $number } KB
# A size in megabytes. $number is such as 2.4.
# Same as English.
chat-activity-megabytes = { $number } MB
# The Copy button's tooltip while earlier output was discarded. $kept is the note on the cut, such as "Showing the last 8 KB of 3 MB".
chat-activity-copy-tail-tip = Copiar la salida visible. { $kept }. La salida anterior ya no está disponible.
# A stale row's age: how long ago the task started. $elapsed is such as 4m.
chat-activity-started-ago = Se inició hace { $elapsed }
# The Stop button's tooltip for a task. $name is the task.
chat-activity-stop-tip = Detener «{ $name }». El turno y las demás tareas siguen en curso.
# A failure of a request from the strip: the Harness can't do it.
chat-activity-failure-unsupported = Este ejecutor no admite esa acción.
# A failure of a request from the strip: no Session is running.
chat-activity-failure-not-running = La sesión no está en ejecución, así que no hay nada que consultar.
# The popover's key hints, joined with dots; keep each short.
chat-activity-key-select = ↑↓ seleccionar
chat-activity-key-show-output = ↵ mostrar salida
chat-activity-key-stop = ⌫ detener
chat-activity-key-close = Esc cerrar
