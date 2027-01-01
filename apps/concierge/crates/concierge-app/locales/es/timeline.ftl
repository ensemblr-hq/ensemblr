## A Task's timeline: its status words, tool lines, Subagents, outputs and the Task view's header and controls.

# What a Subagent's card says when Claude gave it no description.
timeline-subagent-undescribed = Subagente
# How many Subagents are running, in words.
timeline-subagents-running = { $count ->
    [one] { $count } subagente en ejecución
   *[other] { $count } subagentes en ejecución
}

# The line under a file's name: what the Task did to it.
timeline-file-created = Creado
# The line under a file's name: what the Task did to it.
timeline-file-changed = Modificado
# The line under a file's name when the file isn't there any more.
timeline-file-missing = No encontrado

# The heading of the Work files section. $count is how many files there are.
timeline-work-files-heading = Archivos de trabajo ({ $count })

## The screen of a deleted Task.

# What the screen of a deleted Task says.
timeline-task-deleted = Se eliminó esta tarea
# The button on that screen, which closes the Task; keep it short.
timeline-deleted-back = Volver

## The Outputs panel and its toggle.

# The tooltip of the header icon that shows the Outputs panel.
timeline-outputs-show = Mostrar archivos generados
# The tooltip of the header icon that hides the Outputs panel.
timeline-outputs-hide = Ocultar archivos generados
# The header icon's label while the panel is hidden. $count is how many Outputs there are.
timeline-outputs-toggle-count = Archivos generados: { $count }
# The tooltip of an Output that lives on another Machine. $machine is its name, $path the file's path there.
timeline-output-on-machine-path = En { $machine }: { $path }
# The line under the name of an Output that lives on another Machine. $machine is its name.
timeline-output-on-machine = En { $machine }

## The Task view's timeline lines.

# The label of a printed command's output when the command has no name.
timeline-command-output = Salida del comando
# A notice's link; keep it short.
timeline-open-network-settings = Abrir la configuración de red
# A notice's link; keep it short.
timeline-open-connectors = Abrir conectores
# A notice's link that picks a stopped turn up again; keep it short.
timeline-continue = Continuar
# The heading when the user declined to answer questions. $agent is the agent's name, $count how many questions it asked.
timeline-declined-questions = { $count ->
    [one] Rechazaste la pregunta de { $agent }
   *[other] Rechazaste las preguntas de { $agent }
}
# The word on an approval line the user allowed.
timeline-approval-allowed = Permitido
# The word on an approval line the user denied.
timeline-approval-denied = Denegado
# The word on an approval line that was withdrawn before the user answered.
timeline-approval-withdrawn = Retirado

## A Subagent's card, and a message that waits or was refused.

# What a Subagent's card says when it was stopped before it reported.
timeline-subagent-stopped = Se detuvo antes de informar de algún resultado.
# What a Subagent's card says while it has no result.
timeline-subagent-no-result = Aún no hay resultados.
# What the card of a Subagent that Concierge started says until it writes or does anything.
timeline-subagent-starting = Iniciando…
# What a held message says it waits for. $machine is the Machine's name.
timeline-held-for-machine = En espera de que termine { $machine }
# What a held message says when it waits for a Machine the Task didn't name.
timeline-held-other-machine = En espera de que termine el otro equipo
# What a message held for this Task's own turn says.
timeline-held-here = En espera de que se libere esta tarea
# What a refused message says. $reason is why the daemon refused it.
timeline-not-sent = Sin enviar: { $reason }
# A refused message's button; keep it short.
timeline-retry = Reintentar
# A refused message's button that sends it without the Folders this Machine hasn't mapped; keep it short.
timeline-send-without-it = Enviar sin las carpetas
# A refused message's button that puts it back in the message box; keep it short.
timeline-edit = Editar
# The tooltip of that button.
timeline-edit-tip = Devolver al editor de mensajes

## A failed turn.

# Under a failed turn: what to do next. Case: signing in helps.
timeline-failure-next-sign-in = Inicia sesión y vuelve a enviar tu mensaje.
# Case: Pi, which is signed in from its own program. Keep pi and /login as they are.
timeline-failure-next-pi = Ejecuta pi en una terminal, escribe /login y vuelve a enviar tu mensaje.
# Case: it failed on another Machine, where signing in has to happen. $agent is the agent's name.
timeline-failure-next-elsewhere = Inicia sesión en { $agent } en el equipo donde se ejecutó esto.
# Case: a rate limit or billing.
timeline-failure-next-plan = Consulta el plan y la facturación antes de continuar.
# Case: the message itself was declined.
timeline-failure-next-change = Cambia tu mensaje y vuelve a enviarlo.
# Case: sending the message again may work.
timeline-failure-next-again = Vuelve a enviar tu mensaje.
# Case: the provider blocked the account. Details is the toggle under this line.
timeline-failure-next-blocked = El proveedor indica el motivo en «Detalles». Vuelve a enviar tu mensaje cuando se resuelva.
# Case: the provider is down.
timeline-failure-next-wait = Vuelve a enviar tu mensaje en unos instantes.
# Case: the account may not use the model.
timeline-failure-next-model = Elige otro modelo y vuelve a enviar tu mensaje.
# Case: the conversation is too long.
timeline-failure-next-context = Acorta tu mensaje o empieza un chat nuevo.
# Case: a limit, or the agent cancelled. Continue is the button under this line.
timeline-failure-next-continue = «Continuar» retoma el trabajo donde se detuvo.

## The permission card's buttons.

# The permission card's note while the Task is held back. $held is the reason without its final full stop.
timeline-permission-held = { $held }. Responde cuando termine la sesión.
# The permission card's button that denies the call; keep it short.
timeline-permission-deny = Denegar
# The permission card's button that allows this one call, beside a lasting allow; keep it short.
timeline-permission-allow-once = Permitir una vez
# The permission card's button that allows the call; keep it short.
timeline-permission-allow = Permitir

## The Task view's menus, header and footer.

# A right-click menu's item that copies the selected text; keep it short.
timeline-menu-copy = Copiar
# A right-click menu's item that selects all the text; keep it short.
timeline-menu-select-all = Seleccionar todo
# The tooltip of the button in the Task header that opens its Access level, Approval mode and Grants.
timeline-reach-tip = Nivel de acceso, modo de aprobación y autorizaciones
# When an Approval mode stops to ask, in a few words; starts lowercase and follows the Access level's name.
timeline-approval-ask = pregunta antes de actuar
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-auto = pregunta antes de eliminar definitivamente
# When an Approval mode stops to ask, in a few words; starts lowercase.
timeline-approval-never-ask = pregunta solo por los conectores
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-ask-line = Pregunta antes de actuar
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-auto-line = Pregunta antes de eliminar definitivamente
# What an Approval mode does, in a few words, as the line under its name in the composer footer's menu.
timeline-approval-never-ask-line = Pregunta solo por los conectores
# The error above the composer when the agent stopped. $agent is its name, $reason says why without a final full stop.
timeline-agent-stopped = { $agent } se detuvo: { $reason }. Tu próximo mensaje lo reinicia.
# Who a Task was shared by when the name isn't known.
timeline-the-owner = El propietario
# The empty Task's invitation. $agent is the agent's name.
timeline-say-what-you-need = Di qué necesitas. { $agent } empieza con tu primer mensaje.
# The history's line when the Task's Approval mode changed. $mode is its name.
timeline-notice-approval-mode = Modo de aprobación cambiado a { $mode }.
# The history's line when the Task's model changed. $model is its name.
timeline-notice-model = Modelo cambiado a { $model }.
# The history's line when the Task's thinking level changed. $level is its name.
timeline-notice-thinking-level = Nivel de razonamiento cambiado a { $level }.
# The history's line when the Task's Access level changed. $access is its name.
timeline-notice-access-level = Nivel de acceso cambiado a { $access }.
# The history's line when a Folder was attached read and write. $path is the Folder's path.
timeline-notice-folder-attached = Carpeta { $path } adjuntada.
# The history's line when a Folder was attached read only. $path is the Folder's path.
timeline-notice-folder-attached-read-only = Carpeta { $path } adjuntada, solo lectura.
# The history's line when a Folder was made read only. $path is the Folder's path.
timeline-notice-folder-made-read-only = Carpeta { $path } cambiada a solo lectura.
# The history's line when a Folder was made read and write. $path is the Folder's path.
timeline-notice-folder-made-read-write = Carpeta { $path } cambiada a lectura y escritura.
# The history's line when a Folder was detached. $path is the Folder's path.
timeline-notice-folder-detached = Carpeta { $path } desvinculada.
# The history's line when the Task was archived.
timeline-notice-archived = Archivada.
# The history's line when the Task came back from the archive.
timeline-notice-unarchived = Recuperada del archivo.
# The history's line when the user stopped a turn.
timeline-notice-stopped = Detenido.
