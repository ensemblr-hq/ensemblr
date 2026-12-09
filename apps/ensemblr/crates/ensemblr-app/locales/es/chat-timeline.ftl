## The timeline's rows, cards, notices and every failure's sentence and next step.

# A thinking block still being written.
chat-timeline-thinking = Razonando

# The working row, while the turn writes its answer.
chat-timeline-writing = Escribiendo

# The working row, while a call's input is being written.
chat-timeline-preparing = Preparando una llamada a una herramienta

# The working row, while a call of its kind runs.
chat-timeline-running-command = Ejecutando un comando

# See [`RUNNING_COMMAND`].
chat-timeline-reading = Leyendo

# See [`RUNNING_COMMAND`].
chat-timeline-editing = Editando

# See [`RUNNING_COMMAND`].
chat-timeline-searching = Buscando

# See [`RUNNING_COMMAND`].
chat-timeline-on-the-web = Buscando en la web

# See [`RUNNING_COMMAND`].
chat-timeline-subagent-at-work = Hay un subagente trabajando

# The working row, when nothing says more.
chat-timeline-working = Trabajando

# A prompt's menu item and button.
chat-timeline-branch = Crear rama de sesión aquí

# The right click menu's items.
chat-timeline-copy = Copiar

chat-timeline-select-all = Seleccionar todo

# Under a prompt sent into a running turn.
chat-timeline-steered = Enviado mientras el agente trabajaba

# An open Subagent card with nothing to show yet.
chat-timeline-nothing-yet = Aún no hay resultados.

# An open Subagent card that was stopped before it reported.
chat-timeline-stopped-early = Se detuvo antes de informar de avances.

# Questions that wait.
chat-timeline-waiting-answer = Esperando tu respuesta

# A permission request the Harness withdrew.
chat-timeline-withdrawn = Retirada

# A Question left unanswered.
chat-timeline-no-answer = Sin respuesta

# An interrupted turn, as a notice.
chat-timeline-you-stopped = Detuviste el turno

# The timeline, to a screen reader.
chat-timeline-timeline = Cronología

# How the user answered a permission request. Case: ApprovalAnswer::Allow
chat-timeline-answered-allowed = Permitido

# How the user answered a permission request. Case: ApprovalAnswer::AllowForSession
chat-timeline-answered-allowed-for-this-session = Permitido para esta sesión

# How the user answered a permission request. Case: ApprovalAnswer::Deny
chat-timeline-answered-denied = Denegado

# What a notice says. Case: SessionNotice::Compacted
chat-timeline-notice-context-compacted = Se compactó el contexto

# What a notice says. Case: SessionNotice::SteerQueued
chat-timeline-notice-your-message-waits-in = Tu mensaje sigue en cola porque el turno no pudo recibirlo

# What a notice says. Case: SessionNotice::PlanSubmitted
chat-timeline-notice-plan-submitted-for-your = Plan enviado para tu revisión

# What a notice says. Case: SessionNotice::CheckpointFailed
chat-timeline-notice-this-turn-has-no = Este turno no tiene punto de control porque no se pudo guardar

# What a notice says. Case: SessionNotice::CheckpointRestored
chat-timeline-notice-files-restored-to-an = Archivos restaurados a un punto de control anterior

# What a notice says. Case: SessionNotice::LinkedDirectoriesApplied
chat-timeline-notice-linked-directories-updated = Directorios vinculados actualizados

# What a command's output is headed when the Harness names no command.
chat-timeline-command-output = Salida del comando

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, _, _, true)
chat-timeline-mode-change-switched-to-plan-mode = Modo de planificación activado · AFK desactivado

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: true, ..)
chat-timeline-mode-change-switched-to-plan-mode-2 = Modo de planificación activado

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, true, _)
chat-timeline-mode-change-switched-to-afk-plan = AFK activado · Modo de planificación desactivado

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, true, ..)
chat-timeline-mode-change-switched-to-afk = AFK activado

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, true, _)
chat-timeline-mode-change-plan-mode-off = Modo de planificación desactivado

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, true)
chat-timeline-mode-change-afk-off = AFK desactivado

# A mode divider: what the change turned on, and the other mode only when this change turned it off (they exclude each other). Case: false, false, false, false)
chat-timeline-mode-change-plan-mode-and-afk = Modo de planificación y AFK desactivados

# The Session's Harness by name, once its summary came. Case: agent.map_or
chat-timeline-agent-name-the-agent = El agente

# The Continue at reset switch's tooltip.
chat-timeline-continue-at-reset-tip = Envía «Continuar» automáticamente medio minuto después de que se renueve el límite. Si envías algo antes, se desactiva.

# A recovery's button. Case: Recovery::Retry
chat-timeline-recovery-retry = Reintentar

# A recovery's button. Case: Recovery::EditPrompt
chat-timeline-recovery-edit-prompt = Editar instrucción

# A recovery's button. Case: Recovery::ChangePermissionMode
chat-timeline-recovery-change-permission-mode = Cambiar modo de permisos

# A recovery's button. Case: Recovery::SignIn
chat-timeline-recovery-sign-in = Iniciar sesión

# A recovery's button. Case: Recovery::SwitchModel
chat-timeline-recovery-switch-model = Cambiar modelo

# A recovery's button. Case: Recovery::NewSession
chat-timeline-recovery-new-session = Nueva sesión

# A recovery's button. Case: Recovery::StatusPage
chat-timeline-recovery-open-status-page = Abrir página de estado

# A recovery's button. Case: Recovery::OpenDiagnostics
chat-timeline-recovery-open-diagnostics = Abrir diagnóstico

# A recovery's button. Case: Recovery::OpenSetup
chat-timeline-recovery-open-setup = Abrir configuración inicial

# A recovery's button. Case: Recovery::OpenConnectors
chat-timeline-recovery-open-connectors = Abrir conectores

# A recovery's button. Case: Recovery::Restart
chat-timeline-recovery-restart = Reiniciar

# A recovery's button. Case: Recovery::TurnOffPlanMode
chat-timeline-recovery-turn-plan-mode-off = Desactivar modo de planificación

# A recovery's button. Case: Recovery::TurnOffAfk
chat-timeline-recovery-turn-afk-off = Desactivar AFK

# The Continue button's label while a Continue at reset is armed.
chat-timeline-continue-now = Continuar ahora

# The empty tab's second line, before the branch it works on.
chat-timeline-works-on = Trabaja en la rama

# The empty tab when no Harness can take a message.
chat-timeline-no-agent = No hay agentes listos. Instala uno e inicia sesión.

# Why the user is asked. Case: AskReason::ApprovalRequired
chat-timeline-why-this-workspace-asks-before = Este espacio de trabajo solicita aprobación antes de que una herramienta escriba.

# Why the user is asked. Case: AskReason::OutsideWorkspace
chat-timeline-why-it-would-write-outside = La herramienta escribiría fuera del espacio de trabajo.

# Why the user is asked. Case: AskReason::ConnectorAskFirst
chat-timeline-why-you-set-this-connector = Configuraste este conector en «Preguntar primero».

# The approval card's buttons.
chat-timeline-allow = Permitir

chat-timeline-allow-for-session = Permitir en esta sesión

chat-timeline-deny = Denegar

# Under a Question that takes several options.
chat-timeline-pick-several = Elige todas las opciones que quieras

# The field under the options.
chat-timeline-something-else = Otra opción…

# Opens the note.
chat-timeline-add-note = Agregar una nota

# The question card's buttons.
chat-timeline-decline = Rechazar

chat-timeline-back = Atrás

# The last step's tab.
chat-timeline-review = Revisar

# After a first Esc.
chat-timeline-esc-again = Pulsa Esc otra vez para rechazar

# The answers didn't reach the agent.
chat-timeline-not-sent = No se pudieron enviar tus respuestas. Vuelve a intentarlo.

# An approval's answer didn't reach the agent.
chat-timeline-approval-not-sent = No se pudo enviar tu respuesta. Vuelve a elegir.

# What the button that goes on says. Case: Next::Question
chat-timeline-next-next = Siguiente

# What the button that goes on says. Case: Next::Review
chat-timeline-next-review = Revisar

# What the button that goes on says. Case: Next::SendOne
chat-timeline-next-send-answer = Enviar respuesta

# What the button that goes on says. Case: Next::SendAll
chat-timeline-next-send-answers = Enviar respuestas

# What Enter does, in a key hint. Case: Next::Question
chat-timeline-enter-hint-next = siguiente

# What Enter does, in a key hint. Case: Next::Review
chat-timeline-enter-hint-review = revisar

# What Enter does, in a key hint. Case: Next::SendOne | Next::SendAll
chat-timeline-enter-hint-send = enviar

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-it-didn-t-say = No se indicó cuándo se renueva el límite. Consulta el plan y la facturación.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-check-the-plan-and = Consulta el plan y la facturación antes de continuar.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-change-the-prompt-and = Cambia la instrucción y vuelve a enviarla.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-sends-the-prompt = «Reintentar» vuelve a enviar la instrucción.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-the-provider-says-why = El proveedor indica el motivo en «Detalles». Vuelve a intentarlo cuando se resuelva.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-retry-in-a-moment = Vuelve a intentarlo en unos instantes.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-switch-to-another-model = Cambia de modelo y vuelve a intentarlo.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-shorten-the-prompt-or = Acorta la instrucción o inicia una sesión nueva.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-picks-up-where = Elige «Continuar» para retomar donde se detuvo o edita la instrucción.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-continue-carries-on-or = Elige «Continuar» para seguir o «Reintentar» para reenviar la instrucción.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-run-pi-in-a = Ejecuta pi en una terminal, escribe /login y vuelve a intentarlo.

# The line under a failed turn's sentence: what to do next.
chat-timeline-next-line-sign-in-then-retry = Inicia sesión y vuelve a intentarlo.

# The working row, while an MCP server's tool runs. $server is the server's name.
chat-timeline-using = Usando { $server }
# Why a test run failed. $count is how many tests.
chat-timeline-tests-failed = { $count ->
    [one] Falló { $count } prueba
   *[other] Fallaron { $count } pruebas
}

# The head of a panel of Questions the user left unanswered. $total is how many.
chat-timeline-questions-left = { $total ->
    [one] Dejaste { $total } pregunta sin responder
   *[other] Dejaste { $total } preguntas sin responder
}
# The head of a panel of Questions the user answered.
chat-timeline-questions-answered = { $total ->
    [one] Respondiste { $total } pregunta
   *[other] Respondiste { $total } preguntas
}
# The head of a panel of Questions with some answered. $answered of $total.
chat-timeline-questions-answered-of = { $total ->
    [one] Respondiste { $answered } de { $total } pregunta
   *[other] Respondiste { $answered } de { $total } preguntas
}
# The head of a panel of Questions the user dismissed.
chat-timeline-questions-dismissed = { $total ->
    [one] Descartaste { $total } pregunta
   *[other] Descartaste { $total } preguntas
}
# The head of a panel of Questions the agent withdrew.
chat-timeline-questions-withdrawn = { $total ->
    [one] Se retiró { $total } pregunta
   *[other] Se retiraron { $total } preguntas
}

# A notice: compacting the conversation failed.
chat-timeline-compaction-failed = No se pudo compactar la conversación
# A notice: a Connector failed to start. $name is the Connector.
chat-timeline-connector-failed = El conector { $name } no se pudo iniciar
# A notice: a Connector needs a sign-in. $name is the Connector.
chat-timeline-connector-needs-sign-in = El conector { $name } requiere que inicies sesión
# A Harness warning's headline by where it came from.
chat-timeline-warning-hook = Un hook informó de un problema
chat-timeline-warning-extension = Una extensión informó de un problema
chat-timeline-warning-config = Aviso de configuración
chat-timeline-warning-harness = Aviso del agente
# A Harness warning with a name. $what is the headline, $name what it names.
# Same as English.
chat-timeline-warning-named = { $what }: { $name }

# The one notice for two or more Connectors that failed to start. $count is how many.
chat-timeline-connectors-failed = No se iniciaron { $count } conectores
# The one notice for two or more Connectors that need a sign-in. $count is how many.
chat-timeline-connectors-sign-in = { $count } conectores requieren que inicies sesión
# The one notice for Connectors down for both reasons. $total are down, $sign_in need a sign-in, $failed failed to start.
chat-timeline-connectors-both = { $total } conectores no están disponibles: { $sign_in } { $sign_in ->
    [one] requiere que inicies sesión
   *[other] requieren que inicies sesión
}, { $failed } { $failed ->
    [one] no se inició
   *[other] no se iniciaron
}
# One Connector's line in the notice's Details. $name is the Connector.
chat-timeline-connector-line-sign-in = { $name } (requiere que inicies sesión)
chat-timeline-connector-line-failed = { $name } (no se pudo iniciar)

# A goal notice. $objective is the goal.
chat-timeline-goal-set = Objetivo fijado: { $objective }
chat-timeline-goal-cleared = Objetivo borrado
chat-timeline-goal-reached = Objetivo alcanzado
chat-timeline-goal-paused = Objetivo en pausa
chat-timeline-goal-resumed = Objetivo reanudado

# What a kind of background work is called, lowercase, inside a sentence.
chat-timeline-kind-subagent = subagente
chat-timeline-kind-shell = comando de terminal
# Same as English.
chat-timeline-kind-monitor = monitor
chat-timeline-kind-workflow = flujo de trabajo
chat-timeline-kind-mcp-task = tarea MCP
# A kind of background work the app doesn't know. $name is what the Harness called it.
chat-timeline-kind-other = tarea ({ $name })
# The line of background work that started, by kind.
chat-timeline-started-subagent = Se inició un subagente
chat-timeline-started-shell = Se inició un comando de terminal
chat-timeline-started-monitor = Se inició un monitor
chat-timeline-started-workflow = Se inició un flujo de trabajo
chat-timeline-started-mcp-task = Se inició una tarea MCP
# The line of background work of an unknown kind that started. $name is what the Harness called it.
chat-timeline-started-other = Se inició una tarea ({ $name })
# How a background task ended, lowercase, after its kind.
chat-timeline-outcome-completed = terminó
chat-timeline-outcome-stopped = se detuvo
chat-timeline-outcome-failed = falló
chat-timeline-outcome-replaced = se reemplazó
# The line of background work that ended. $kind is its kind and $outcome how it ended, as words.
chat-timeline-background-ended = { $kind }: { $outcome }

# A failed turn's sentence. $agent is the Session's Harness, or "The agent" when unknown.
chat-timeline-failure-rate-limit = { $agent } alcanzó el límite de solicitudes de su plan.
chat-timeline-failure-billing = La cuenta del proveedor no puede pagar este turno.
chat-timeline-failure-refusal = El modelo se negó a responder.
# $status is the exit status of its process.
chat-timeline-failure-crash-status = { $agent } se detuvo. Su proceso terminó con el estado { $status }.
chat-timeline-failure-crash-killed = { $agent } se detuvo porque se forzó el cierre de su proceso.
chat-timeline-failure-disconnected = { $agent } perdió la conexión con el proveedor.
chat-timeline-failure-not-signed-in = { $agent } no ha iniciado sesión.
chat-timeline-failure-other = El turno falló.
chat-timeline-failure-account-blocked = El proveedor de { $agent } bloqueó esta cuenta.
chat-timeline-failure-provider-unavailable = El proveedor de { $agent } no está disponible.
chat-timeline-failure-invalid-request = El proveedor rechazó la solicitud.
chat-timeline-failure-model-unavailable = El modelo no está disponible para esta cuenta.
chat-timeline-failure-context-full = La conversación ya no cabe en la ventana de contexto del modelo.
# The sentence for a turn that hit a limit.
chat-timeline-limit-output = El modelo alcanzó su límite de salida para este turno.
chat-timeline-limit-turns = { $agent } alcanzó su límite de turnos.
chat-timeline-limit-spend = { $agent } alcanzó su límite de gasto para este turno.
chat-timeline-limit-attempts = { $agent } agotó sus intentos.
# The sentence for a turn that was cancelled.
chat-timeline-cancelled-harness = { $agent } canceló el turno.
chat-timeline-cancelled-hook = Un hook detuvo el turno.
# The second line of a rate-limit row whose reset has passed. $time is a clock time.
chat-timeline-reset-passed = El límite se renovó a las { $time }.

# A tool call the daemon refused without asking, and why. $tool is the tool.
chat-timeline-refused-read-only = Se bloqueó { $tool } porque este espacio de trabajo es de solo lectura.
chat-timeline-refused-plan-mode = Se bloqueó { $tool } porque el modo de planificación solo permite leer.
chat-timeline-refused-unvouched = Se bloqueó { $tool } porque Ensemblr no pudo verificar la herramienta.
chat-timeline-refused-afk = Se bloqueó { $tool } porque AFK estaba activado y no se podía esperar tu respuesta.
chat-timeline-refused-afk-history = Se bloqueó { $tool } porque AFK estaba activado y la acción fusiona cambios o reescribe el historial.
chat-timeline-refused-compute-queue = Se bloqueó { $tool } porque los comandos pesados pasan por la cola de ejecución.
chat-timeline-refused-harness-launch = Se bloqueó { $tool } porque los agentes inician a otros agentes como sesiones de Ensemblr.
chat-timeline-refused-linked-directory = Se bloqueó { $tool } porque los directorios vinculados son de solo lectura.
chat-timeline-refused-other-worktree = Se bloqueó { $tool } porque el agente de un árbol de trabajo secundario solo puede escribir en su propio árbol.
chat-timeline-refused-not-planning = Se bloqueó { $tool } porque el modo de planificación está desactivado.
chat-timeline-refused-plan-enter = Se bloqueó { $tool } porque solo tú puedes activar el modo de planificación.
chat-timeline-refused-descendant = Se bloqueó { $tool } porque solo el agente principal puede enviar planes o hacerte preguntas.
chat-timeline-refused-unreachable = Se bloqueó { $tool } porque Ensemblr no pudo comprobar la llamada.
chat-timeline-refused-connector-off = Se bloqueó { $tool } porque desactivaste su conector en esta sesión.
chat-timeline-refused-unanswered = Se bloqueó { $tool } porque nadie respondió a tiempo.

# The rule that refused a tool, as the Details of its row name it.
chat-timeline-rule-read-only = Modo de permisos: solo lectura
chat-timeline-rule-plan-mode = El modo de planificación estaba activado en esta sesión
chat-timeline-rule-unvouched = Ensemblr no pudo verificar la herramienta
chat-timeline-rule-afk = AFK estaba activado en esta sesión
chat-timeline-rule-afk-history = AFK bloquea las fusiones y las reescrituras del historial
chat-timeline-rule-compute-queue = Los comandos pesados pasan por la cola de ejecución
chat-timeline-rule-harness-launch = Los agentes inician a otros agentes como sesiones de Ensemblr
chat-timeline-rule-linked-directory = Los directorios vinculados son de solo lectura
chat-timeline-rule-other-worktree = El agente de un árbol de trabajo secundario solo puede escribir en su propio árbol
chat-timeline-rule-not-planning = El modo de planificación está desactivado y no se pueden enviar planes
chat-timeline-rule-plan-enter = Solo el usuario puede activar el modo de planificación
chat-timeline-rule-descendant = Solo el agente principal puede enviar planes o hacer preguntas al usuario
chat-timeline-rule-unreachable = El servicio en segundo plano no pudo comprobar la llamada
chat-timeline-rule-connector-off = El conector de la herramienta está desactivado en esta sesión
chat-timeline-rule-unanswered = Se agotó el tiempo para aprobar
# The Details line naming that rule. $rule is one of the lines above.
chat-timeline-rule = Regla: { $rule }

# The empty tab's first line. $agent is the Harness.
chat-timeline-new-chat = Nuevo chat con { $agent }
# The approval card's title. $agent is the Harness, or "The agent". $tool is the tool.
chat-timeline-wants-to-use = { $agent } quiere usar { $tool }
# Which of the waiting requests or Questions shows, such as "1 of 3"; keep it short.
chat-timeline-position = { $index } de { $of }
# The question card's title with one Question. $agent is the Harness, or "The agent".
chat-timeline-has-a-question = { $agent } tiene una pregunta
# The note field's placeholder. $agent is the Harness.
chat-timeline-note-for = Nota para { $agent }…
# The note field's placeholder when no Harness is known.
chat-timeline-note-for-agent = Nota para el agente…
# A Question's step whose header is too long for a tab; keep it short. $number counts from 1.
chat-timeline-step-title = Pregunta { $number }
# The review's progress when every question is answered.
chat-timeline-all-answered = Respondiste a todo
# The review's progress, such as "2 of 3 answered".
chat-timeline-answered-count = { $answered } de { $of } con respuesta
# The key hint under a Question: the keys that choose, such as "↑↓ 1-4". $max is the highest number key.
# Same as English.
chat-timeline-choose-keys = ↑↓ 1-{ $max }
# The key hint under a Question that takes several options: what the keys do.
chat-timeline-choose-toggle = alternar
# The key hint under a Question that takes one option: what the keys do.
chat-timeline-choose-choose = elegir

# A search call's target. $pattern is what it searched for, $path where.
chat-timeline-grep-in = { $pattern } en { $path }
# The last line of a long tool input cut short. $count is how many lines are left out.
chat-timeline-input-more-lines = { $count ->
    [one] … { $count } línea más
   *[other] … { $count } líneas más
}
# A call row's sentence when it failed without saying why. $verb is the call's verb, such as Read.
chat-timeline-verb-failed = { $verb }: ocurrió un error
# A background task row's tooltip. $id is the task's id.
chat-timeline-task-tip = Tarea { $id }
# Why a worktree merge was refused, as a clause inside the sentence about the merge.
chat-timeline-worktree-why-conflicts = tiene conflictos con la raíz
chat-timeline-worktree-why-child-dirty = tiene cambios sin commit
chat-timeline-worktree-why-root-dirty = la raíz tiene cambios sin commit
chat-timeline-worktree-why-child-busy = una de sus sesiones sigue en curso
chat-timeline-worktree-why-nothing-to-merge = no hay nada que fusionar
chat-timeline-worktree-why-git-too-old = la versión de Git es demasiado antigua
chat-timeline-worktree-why-not-live = ya no está activo
chat-timeline-worktree-why-failed = ocurrió un error
chat-timeline-tool-read = Lectura de { $target }
chat-timeline-tool-write = Escritura en { $target }
chat-timeline-tool-edit = Edición de { $target }
chat-timeline-tool-patch = Parche en { $target }
chat-timeline-tool-bash = Bash: { $target }
chat-timeline-tool-grep = Búsqueda de { $target }
chat-timeline-tool-glob = Búsqueda de archivos: { $target }
chat-timeline-tool-list = Listado de { $target }
chat-timeline-tool-fetch = Descarga de { $target }
chat-timeline-tool-search = Búsqueda web: { $target }
chat-timeline-tool-subagent = Subagente: { $target }
chat-timeline-tool-tasks = Lista de tareas

# A file's right click menu: a tool line's, or an opened picture's.
chat-timeline-open-in-tab = Abrir en pestaña
chat-timeline-open-diff-in-tab = Abrir diferencias en pestaña
chat-timeline-open-in-image-viewer = Abrir en el visor de imágenes
chat-timeline-show-in-folder = Mostrar en la carpeta
