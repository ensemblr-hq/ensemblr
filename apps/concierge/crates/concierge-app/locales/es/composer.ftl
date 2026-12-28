## The composer: its buttons, popups, strips, the model picker's words, and the dialogs that move things between Accounts.

# The composer button that opens the file chooser. Tooltip.
composer-attach-files = Adjuntar archivos
# The Remove button on an Attachment chip. Tooltip.
composer-attachment-remove = Quitar este adjunto
# The composer's Stop button, while a turn runs. Tooltip and accessibility label.
composer-stop = Detener
# The composer's Send button. Accessibility label; the tooltip is the send key.
composer-send = Enviar

# What the empty field says: $agent is the Harness's agent name, such as Claude. Keep it on one line.
composer-placeholder = Pregunta a { $agent } lo que quieras. / para comandos, @ para archivos.

# Shown when a directory is dropped on the composer.
composer-attachments-no-folders = No puedes enviar una carpeta en un mensaje. Adjúntala a la tarea con el + debajo del cuadro de redacción.

# Shown when a directory is dropped on the Quick panel, which has no button that attaches a Folder.
composer-attachments-no-folders-quick = No puedes enviar una carpeta en un mensaje. Abre una tarea en la ventana principal y adjúntala ahí.

# Shown when more files are added than a message takes. $max is the limit.
composer-attachments-too-many = Un mensaje admite hasta { $max } adjuntos.

## The "/" and "@" popups.

# The tag on a slash command that only works in Claude Code's terminal; keep it short.
composer-popup-terminal-only = Solo en la terminal
# The file popup, while the first search runs.
composer-popup-searching = Buscando archivos…
# The file popup, when nothing matched.
composer-popup-no-files = Sin archivos
# What the "@" popup calls where a file was found; keep it short.
composer-place-folder = Carpeta
composer-place-project = Proyecto
composer-place-scratch = Carpeta de trabajo privada
composer-place-output = Archivo generado
composer-place-home = Carpeta personal

## The model picker.

# What the model picker says for a model or thinking level left to the Harness when it can't name it.
composer-model-default = Predeterminado
# The model button's tooltip before the Harness has started and listed its models. $agent is the Harness's agent name.
composer-model-tip-empty = Los modelos aparecen cuando se inicia { $agent }
# The model button's tooltip once models are listed.
composer-model-tip = Modelo y nivel de razonamiento que usará la tarea a partir del próximo mensaje
# The picker's empty state. $agent is the Harness's agent name.
composer-model-empty = Los modelos aparecen cuando se inicia { $agent }.
# Why another Harness's models can't be picked once the Task has sent. $harness is the Harness's name.
composer-model-held = Inicia una tarea nueva para usar { $harness }
# The picker's footer menu heading for the Task's Access level.
composer-footer-access = Nivel de acceso
# The picker's footer menu heading for the Task's Approval mode.
composer-footer-approval = Modo de aprobación

## The context window meter.

# The meter popover's title.
composer-context-title = Ventana de contexto
# How much of the context window is used. $percent is a whole number.
composer-context-used = { $percent } % en uso

## The Folders this Machine hasn't mapped, above the composer.

# What the strip says when the daemon refused a message for Folders it can't name here.
composer-unmapped-refused = Una carpeta no está disponible en este equipo.
# The strip's button that sends the message anyway, when one Folder is unmapped.
composer-unmapped-send-without-one = Enviar sin la carpeta
# The same button when several Folders are unmapped.
composer-unmapped-send-without-many = Enviar sin las carpetas
# The button that asks for the directory a Folder is in here, when several Folders are listed. $name is the Folder's name.
composer-unmapped-map-named = Asignar ruta a { $name }…
# The same button when one Folder is listed.
composer-unmapped-map = Asignar ruta…
# That button's tooltip for a Folder attached on another Machine. $machine is that Machine's name, $path where it sits.
composer-unmapped-attached-on = Adjunto en { $machine } como { $path }

## The voice button's status line.

# A failed dictation's button that tries again.
composer-voice-retry = Reintentar
# A failed dictation's button that downloads the speech model again.
composer-voice-redownload = Volver a descargar

## The Ensemblr Bridge strip.

# The button that opens Settings' Ensemblr Bridge section; keep it short.
composer-bridge-defaults = Opciones predeterminadas…
# That button's tooltip.
composer-bridge-defaults-tip = Abrir la sección «Puente de Ensemblr» de la configuración

## Where a Task syncs: the Account chip and its menu, and the sign-out and move dialogs.

# The line under This Machine only in a picker.
composer-placement-this-machine-detail = Se queda en este equipo, sin sincronizarse con ningún servidor.
# What a group, a picker or a mark calls a thing whose Account this Machine has left.
composer-placement-unknown-account = Otra cuenta
# The composer's Account chip tooltip, after the Account's name and detail.
composer-placement-chip-tooltip = Dónde se sincroniza esta tarea. Elige antes de enviar.
# The name of the place for things that never sync.
composer-placement-this-machine-only = Solo en este equipo
# The line under an Account this Machine has left, in a picker.
composer-placement-account-gone = Este equipo ya no tiene una sesión abierta en esa cuenta.
# The line under an Account that has an Alias. $email is its address, $host its server.
composer-placement-detail-alias = { $email } en { $host }
# The line under an Account in a picker. $host is its server.
composer-placement-detail-syncs = Se sincroniza con { $host }

# A count in the sign-out line.
composer-placement-count-project = { $count ->
    [one] 1 proyecto
   *[other] { $count } proyectos
}
composer-placement-count-task = { $count ->
    [one] 1 tarea
   *[other] { $count } tareas
}
composer-placement-count-automation = { $count ->
    [one] 1 automatización
   *[other] { $count } automatizaciones
}
composer-placement-count-skill = { $count ->
    [one] 1 habilidad
   *[other] { $count } habilidades
}
# Joins the counts in the sign-out line. $rest is the earlier counts, already separated by commas.
composer-placement-list-end = { $rest } y { $last }

# The sign-out dialog's line when nothing of the Account is here.
composer-placement-leaving-none = Este equipo no tiene contenido de esta cuenta.
# What signing out removes. $list is the counts, such as "2 Projects and 1 Task". The Sync server keeps them.
composer-placement-leaving-kept = Se quitará de este equipo lo siguiente: { $list }. El servidor de sincronización lo conserva. Para recuperarlo, vuelve a iniciar sesión con la clave de recuperación.
# The same when a Project is among them.
composer-placement-leaving-kept-projects = Se quitará de este equipo lo siguiente: { $list }. El servidor de sincronización lo conserva. Para recuperarlo, vuelve a iniciar sesión con la clave de recuperación. Cada proyecto se quita junto con sus tareas, su memoria y sus automatizaciones.
# What signing out removes when this is the Account's last Machine, so the server keeps nothing.
composer-placement-leaving-last = Se quitará de este equipo lo siguiente: { $list }.
# The same when a Project is among them.
composer-placement-leaving-last-projects = Se quitará de este equipo lo siguiente: { $list }. Cada proyecto se quita junto con sus tareas, su memoria y sus automatizaciones.

# The warning when this Machine is the Account's last.
composer-placement-last-machine = Este es el último equipo de la cuenta. Si cierras sesión, se eliminará la cuenta y todo su contenido del servidor de sincronización. Esta acción es irreversible.
# The warning when the server's list of Machines hasn't been read.
composer-placement-last-machine-maybe = Este podría ser el último equipo de la cuenta. El servidor de sincronización aún no indicó qué equipos tiene registrados. Si es el último, cerrar sesión elimina la cuenta y todo su contenido del servidor. Esta acción es irreversible.
# The sign-out dialog's title. $account is the Account's address.
composer-placement-sign-out-question = ¿Cerrar sesión en { $account }?
# The sign-out dialog's title once the sign-out failed.
composer-placement-sign-out-failed = No se pudo cerrar sesión en { $account }
# The sign-out dialog's checkbox, followed by a picker of where to move things.
composer-placement-move-first = Moverlos primero a
# The sign-out dialog's body while it counts what leaves.
composer-placement-counting = Contando qué se quitará de este equipo…
# The sign-out dialog's button while things move. $done is the one being moved, $total how many.
composer-placement-signing-progress = Moviendo { $done } de { $total }…
# The sign-out dialog's button while it signs out.
composer-placement-signing-out = Cerrando sesión…
# The sign-out dialog's button when this is the Account's last Machine.
composer-placement-sign-out-delete = Cerrar sesión y eliminar la cuenta
# The sign-out dialog's button.
composer-placement-sign-out = Cerrar sesión

# The move dialog's line for a Project: what moves with it. Nothing is removed from a server.
composer-placement-move-project = Se mueven también sus tareas, sus instrucciones, su memoria y sus automatizaciones.
# The same for a Project that syncs through $host, whose first copy is removed.
composer-placement-move-project-removed = Se mueven también sus tareas, sus instrucciones, su memoria y sus automatizaciones. Se elimina definitivamente de { $host }.
# The move dialog's line for an Automation.
composer-placement-move-automation = Se mueven también sus ejecuciones.
# The same for an Automation that syncs through $host.
composer-placement-move-automation-removed = Se mueven también sus ejecuciones. Se elimina definitivamente de { $host }.
# The move dialog's line for a Task or a Skill that syncs through $host.
composer-placement-move-removed = Se elimina definitivamente de { $host }.
# The move dialog's title. $name is the thing's name.
composer-placement-move-question = Mover «{ $name }»
# The move dialog's title once the move failed.
composer-placement-move-failed = No se pudo mover «{ $name }»
# The move dialog's label before the picker of where to move to.
composer-placement-move-to = Mover a
# The move dialog's button while it moves.
composer-placement-moving = Moviendo…
# The move dialog's button after a refusal.
composer-placement-move-retry = Reintentar
# The move dialog's button.
composer-placement-move = Mover

# The strip above the composer for a message that takes files from another Account's things to the Task's server. $count is the number of files, $from picks the source (machine, others or account), $name is the Account's name, $host the server.
composer-placement-reach = Este mensaje lleva { $count ->
    [one] un archivo { $from ->
        [machine] guardado solo en este equipo
        [others] de otras cuentas
       *[account] de { $name }
    }
   *[other] { $count } archivos { $from ->
        [machine] guardados solo en este equipo
        [others] de otras cuentas
       *[account] de { $name }
    }
} a { $host }.

## The Quick panel, the file right-click menu and the daemon start notices.

# Quick panel, Account picker button tooltip. $account is the Account the next click moves to.
composer-quick-account-tip = Dónde se sincroniza este chat. Haz clic para cambiar a { $account }.

# Quick panel, line under the box while no Harness is set up.
composer-quick-setup-missing = Concierge aún no está configurado.

# Quick panel, button beside that line; opens Concierge's Setup screen. Keep it short.
composer-quick-setup-open = Abrir Concierge

# Quick panel, button that moves the Chat to the Main window. Keep it short.
composer-quick-pop-out = Abrir en otra ventana

# Quick panel, the agent's name before the daemon names a Harness; the subject of the sentences below.
composer-quick-agent-generic = El agente

# Quick panel, working line while the agent has not answered yet. $agent is its name.
composer-quick-thinking = { $agent } está pensando…

# Quick panel, card title when the Chat waits for a permission. $agent is its name.
composer-quick-permission-title = { $agent } necesita permiso para continuar

# Quick panel, the card's explanation.
composer-quick-permission-why = Responde en la ventana principal.

# Quick panel, the card's button; opens the permission in the Main window.
composer-quick-permission-review = Revisar permiso

# File menu, item that opens the file.
composer-menu-open = Abrir

# File menu, item that shows the file in the file manager.
composer-menu-show-in-folder = Mostrar en la carpeta

# File menu, item that asks which app opens the file.
composer-menu-open-with = Abrir con…

# File menu, item that puts the file's path on the clipboard.
composer-menu-copy-path = Copiar ruta

# File menu, item that puts the picture on the clipboard.
composer-menu-copy-image = Copiar imagen

# File menu, item that makes a SKILL.md a new Skill.
composer-menu-add-to-skills = Agregar a habilidades…

# File menu, greyed-out line when the file is gone.
composer-menu-missing = El archivo ya no está en disco

# Error notice when copying a picture fails. $reason is the system's reason.
composer-menu-copy-image-failed = No se pudo copiar la imagen. Inténtalo de nuevo. ({ $reason })

# Settings note under Restart on macOS: what restarting goes through.
composer-parts-service-restarts-launchd = Reinicia el agente de launchd del servicio.

# Settings note under Restart on Linux: what restarting goes through.
composer-parts-service-restarts-systemd = Reinicia la unidad de usuario de systemd del servicio.

# Notice title when the app could not start the daemon.
composer-parts-service-failed-title = No se pudo iniciar Concierge en segundo plano.

# Notice detail. $reason is why it failed.
composer-parts-service-failed-detail = Selecciona «Reintentar» o espera a que Concierge vuelva a intentarlo. ({ $reason })

# Notice title when the daemon starts but keeps stopping.
composer-parts-service-stopping-title = Concierge se detiene repetidamente en segundo plano.

# Notice detail. $log says where to look: a file path on macOS, a command on Linux.
composer-parts-service-stopping-detail = Selecciona «Reintentar». Si vuelve a detenerse, consulta su registro para ver la causa: { $log }.

# Notice title while the app starts the daemon.
composer-parts-service-starting = Iniciando Concierge…

# Shown in the history when Edit can't put a message back. $held is how many Attachments the message box holds, $most how many a message takes.
composer-too-many-attachments = El editor de mensajes tiene { $held } adjuntos y un mensaje admite como máximo { $most }. Quita algunos y vuelve a elegir «Editar».
