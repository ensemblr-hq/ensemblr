## The main window: its sidebar, title bar, welcome screen, confirmations, notices, and the words the composer's meter and Harness-specific lines use.

# The composer's context meter, to a screen reader and in its tooltip. $percent is a whole number.
main-window-context-window-full = Ventana de contexto al { $percent } %
# The context panel once the window is mostly full. $harness is the Harness's name.
main-window-context-window-compacts = { $harness } compacta la conversación cuando se llena la ventana de contexto.

# Above the composer when this Machine lacks the Task's Harness: the history reads, nothing can be sent. $harness is the Harness's name.
main-window-harness-missing = Esta tarea usa { $harness }, que no está instalado en este equipo. Instala { $harness } para continuar aquí.
# Under a Harness in a picker. $program is the command's name.
main-window-harness-pick-detail = Ejecuta el comando { $program } en este equipo.
# How the history names a Harness's own pick of a model or thinking level. $harness is the Harness's name.
main-window-harness-default = Opción predeterminada de { $harness }
# The composer's placeholder. $agent is the agent's name.
main-window-harness-ask-anything = Pregúntale lo que quieras a { $agent }…
# The question card's note field. $agent is the agent's name.
main-window-harness-note-placeholder = Agregar una nota para { $agent }
# The welcome line. $agent is the agent's name.
main-window-harness-welcome-question = ¿En qué debería trabajar { $agent }?
# The Connectors button's tooltip. $count is already worded, such as "2 Connectors"; $agent is the agent's name.
main-window-harness-connectors-tooltip = { $count } que { $agent } puede usar en esta tarea
# The Outputs panel's Work files heading tooltip. $agent is the agent's name.
main-window-harness-work-files-tooltip = Archivos que { $agent } guardó para uso propio, como capturas y registros
# The tooltip of "Send without it" in the composer's strip. $agent is the agent's name.
main-window-harness-wont-reach-folder = { $agent } no tendrá acceso a la carpeta de este mensaje
# The tooltip of "Send without it" under a message the daemon refused. $agent is the agent's name.
main-window-harness-wont-reach-unmapped = { $agent } no tendrá acceso a las carpetas sin ruta asignada en este equipo

## Notices about the daemon, Claude Code, the tray icon and the keyboard shortcut.

# The reason shown when nothing answers on the daemon's socket. $socket is its path.
main-window-status-nothing-answers = No hay respuesta en { $socket }
# A notice's headline when the Mac has no menu-bar icon.
main-window-status-menu-bar-missing = Concierge no pudo agregar su icono a la barra de menús.
# A notice's headline when the desktop has no tray icon.
main-window-status-tray-missing = Concierge no pudo agregar su icono a la bandeja del sistema.
# What a missing menu-bar icon means for closing the window, when the Dock icon brings the app back.
main-window-status-tray-mac-returns = Si cierras esta ventana, Concierge sigue en ejecución. Haz clic en su icono del Dock para volver a abrirla. Para salir de Concierge, usa el menú del icono.
# What a missing menu-bar icon means for closing the window, when nothing brings the app back.
main-window-status-tray-mac-quits = Si cierras esta ventana, Concierge se cierra.
# What a missing tray icon means for closing the window on Linux, when the app can be started again.
main-window-status-tray-linux-returns = Si cierras esta ventana, Concierge sigue en ejecución. Inicia Concierge de nuevo para abrirla y usa Ctrl+Q para salir. En GNOME, instala y activa la extensión AppIndicator para ver un icono en la bandeja del sistema.
# What a missing tray icon means for closing the window on Linux, when nothing brings the app back.
main-window-status-tray-linux-quits = Si cierras esta ventana, Concierge se cierra. En GNOME, instala y activa la extensión AppIndicator y vuelve a iniciar Concierge.
# What to do when the global shortcut couldn't be bound, on the Mac.
main-window-status-hotkey-mac = Puedes seguir abriendo el panel rápido desde el icono de la barra de menús.
# What to do when the global shortcut couldn't be bound, on Linux. Keep the quoted command as it is.
main-window-status-hotkey-linux = Asigna «concierge-app --quick-panel» a una tecla en la configuración de teclado del escritorio.
# A notice's headline when the global keyboard shortcut couldn't be set up.
main-window-status-hotkey-failed = Concierge no pudo configurar el atajo de teclado.
# A notice's headline while the UI reaches the daemon for the first time.
main-window-status-connecting = Conectando…
# A notice's headline while the connection to the daemon is coming back.
main-window-status-reconnecting = Reconectando…
# A notice's headline when the daemon isn't running.
main-window-status-not-running = Concierge no se está ejecutando en segundo plano.
# The notice's detail when the daemon isn't running. $reason says why.
main-window-status-not-running-detail = Selecciona «Reintentar» o espera a que Concierge vuelva a intentarlo. ({ $reason })
# A notice's headline when the daemon doesn't answer.
main-window-status-not-responding = Concierge no responde.
# The notice's detail when the daemon doesn't answer. $reason says why.
main-window-status-not-responding-detail = Reinicia el servicio. Las tareas en curso se detendrán y continuarán con tu próximo mensaje. ({ $reason })
# A notice's headline when the daemon can't be reached for another reason.
main-window-status-cant-reach = No se pudo conectar con Concierge en segundo plano.
# A notice's headline when the check couldn't tell whether Claude Code is signed in.
main-window-status-claude-unknown = Concierge no pudo comprobar si hay una sesión abierta en Claude Code.
# A notice's headline when the installed Claude Code is too old and its version is unknown. $oldest is a version number.
main-window-status-claude-old = Esta versión de Claude Code es anterior a { $oldest }, la más antigua que admite Concierge.
# A notice's headline when the installed Claude Code is too old. $version and $oldest are version numbers.
main-window-status-claude-old-version = Claude Code { $version } es anterior a { $oldest }, la versión más antigua que admite Concierge.
# The notice's detail for an old Claude Code. Keep the quoted command as it is.
main-window-status-claude-update = Actualízalo con «claude update» o con el método que usaste para instalarlo y vuelve a comprobarlo.
# A notice's headline when a Harness's check couldn't tell whether it is ready. $harness is its name.
main-window-status-harness-unknown = Concierge no pudo comprobar si { $harness } está listo.
# A notice's headline when the daemon couldn't be asked about Claude Code.
main-window-status-claude-check-failed = No se pudo comprobar Claude Code.

## The line under the Task header while changes wait for the turn at work to end.

# A waiting change, the first or a later one of the line below. $first is "yes" for the line's start, which takes a capital in English. $project is the Project's name.
main-window-waiting-moves = { $first ->
        [yes] Se mueve a { $project }
       *[no] se mueve a { $project }
    }
# A waiting change when the Project's name isn't known yet. $first is "yes" for the line's start.
main-window-waiting-moves-unnamed = { $first ->
        [yes] Se mueve a su nuevo proyecto
       *[no] se mueve a su nuevo proyecto
    }
# A waiting change. $first is "yes" for the line's start. $level is an Access level's name.
main-window-waiting-access-level = { $first ->
        [yes] Cambia a { $level }
       *[no] cambia a { $level }
    }
# A waiting change. $first is "yes" for the line's start. $grant is a Grant's name.
main-window-waiting-grant = { $first ->
        [yes] Activa { $grant }
       *[no] activa { $grant }
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-connectors = { $first ->
        [yes] Aplica la nueva configuración de conectores
       *[no] aplica la nueva configuración de conectores
    }
# A waiting change. $first is "yes" for the line's start.
main-window-waiting-writable = { $first ->
        [yes] Da acceso de lectura y escritura a una carpeta
       *[no] da acceso de lectura y escritura a una carpeta
    }
# Adds one more waiting change to the earlier ones of the line. $rest is what came before, $next the change.
# Same as English.
main-window-waiting-comma = { $rest }, { $next }
# Joins the waiting changes. $rest is the earlier ones, already joined, $last the final one.
main-window-waiting-and = { $rest } y { $last }
# The line under the Task header. $changes lists what waits, as "Moves into Taxes and switches to Full access".
main-window-waiting-line = { $changes } al terminar este turno.

# What the sidebar calls a Task that has no title yet.
main-window-untitled-task = Nueva tarea

## The Task rows: what a turn did and what the Task is doing now.

# What a turn did to its files, when it only changed some. $count is how many.
main-window-tally-changed = { $count ->
    [one] { $count } archivo modificado
   *[other] { $count } archivos modificados
}
# What a turn did to its files, when it only created some. $count is how many.
main-window-tally-created = { $count ->
    [one] { $count } archivo creado
   *[other] { $count } archivos creados
}
# What a turn did to its files, when it created some and changed others.
main-window-tally-created-changed = { $created ->
    [one] { $created } archivo creado, { $changed } con cambios
   *[other] { $created } archivos creados, { $changed } con cambios
}
# What the Task is doing, in a word: its message is on its way.
main-window-activity-sending = Enviando
# What the Task is doing, in a phrase: it asked a question.
main-window-activity-waiting = En espera de tu respuesta
# What the Task is doing, in a word: the agent is writing its answer.
main-window-activity-writing = Escribiendo
# What the Task is doing when several tools run at once. $count is how many.
main-window-activity-running-tools = { $count ->
    [one] Ejecutando { $count } herramienta
   *[other] Ejecutando { $count } herramientas
}
# What the Task is doing, in a word: the agent is thinking.
main-window-activity-thinking = Pensando
# The name a failure gives a tool call whose tool has no name.
main-window-failed-last-tool = la última llamada a una herramienta
# What a failed turn says. $name is the tool's name.
main-window-tool-failed = Falló { $name }
# What a failed turn says, with the reason. $name is the tool's name, $why the first line of its output.
main-window-tool-failed-why = Falló { $name }: { $why }

## The settings list's groups and sections.

# A heading over a group of settings sections.
main-window-group-app = Aplicación
# A heading over a group of settings sections.
main-window-group-tasks = Tareas
# A heading over a group of settings sections.
main-window-group-you = Tú
# A heading over a group of settings sections.
main-window-group-help = Ayuda
# A settings section's name in the list; keep it short.
# Same as English.
main-window-section-general = General
# A settings section's name in the list; keep it short.
main-window-section-hotkeys = Atajos
# A settings section's name in the list; keep it short.
main-window-section-defaults = Opciones predeterminadas de tareas nuevas
# A settings section's name in the list; keep it short.
main-window-section-account = Cuenta
# A settings section's name in the list; keep it short.
main-window-section-connectors = Conectores
# A settings section's name in the list; keep it short.
main-window-section-ensemblr = Puente de Ensemblr
# A settings section's name in the list; keep it short.
main-window-section-skills = Habilidades
# A settings section's name in the list; keep it short.
main-window-section-network = Red
# A settings section's name in the list; keep it short.
main-window-section-storage = Tareas y almacenamiento
# A settings section's name in the list; keep it short.
main-window-section-diagnostics = Diagnóstico
# A settings section's name in the list; keep it short.
main-window-section-about = Acerca de

## The sidebar's foot and the notice banner.

# A Task mark's tooltip while it works.
main-window-mark-working = En curso
# A Task mark's tooltip while it waits for the user.
main-window-mark-needs-you = Requiere tu atención
# A Task mark's tooltip when its last turn failed.
main-window-mark-failed = Falló
# At the foot of the sidebar while the connection to the daemon comes back; keep it short.
main-window-problem-reconnecting = Reconectando…
# At the foot of the sidebar when the daemon isn't running; keep it short.
main-window-problem-not-running = Concierge no se está ejecutando
# At the foot of the sidebar when the daemon doesn't answer; keep it short.
main-window-problem-not-responding = Concierge no responde
# At the foot of the sidebar when the daemon can't be reached; keep it short.
main-window-problem-cant-reach = No se pudo conectar con Concierge
# The Settings button's tooltip. $keys is its keyboard shortcut.
main-window-settings-tip = Configuración ({ $keys })
# The tooltip of a notice's close button.
main-window-dismiss = Descartar aviso
# A notice's button; keep it short.
main-window-remedy-try-again = Reintentar
# A notice's button; keep it short.
main-window-remedy-check-again = Volver a comprobar
# A notice's button; keep it short.
main-window-remedy-got-it = Entendido
# A notice's button; keep it short.
main-window-remedy-restart-when-idle = Reiniciar cuando esté inactivo
# A notice's button; keep it short.
main-window-remedy-restart-now = Reiniciar ahora
# A notice's button; keep it short.
main-window-remedy-cancel = Cancelar
# A notice's button; keep it short.
main-window-remedy-restart-service = Reiniciar el servicio

# A Task mark's label while it waits for the user's answer to a question.
main-window-mark-needs-your-answer = Requiere tu respuesta
# What a Task says while another Machine is at work on a message from another Account. $by is that Account, $machine the Machine.
main-window-elsewhere-working-on = Procesando el mensaje de { $by } en { $machine }
# What a Task says while another Machine is at work on it. $machine is the Machine's name.
main-window-elsewhere-at-work = En curso en { $machine }
# The note under a long tool text that was cut. $count is how many characters are not shown.
main-window-more-characters = { $count ->
    [one] … { $count } carácter más
   *[other] … { $count } caracteres más
}

## The sidebar's Automations and the row menus shared by Automations, Projects and Tasks.

# The question when the user leaves the Automation editor with unsaved edits.
main-window-automation-discard-question = ¿Guardar los cambios de esta automatización?
# A button in that question; keep it short.
main-window-automation-keep-editing = Seguir editando
# A button in that question; keep it short.
main-window-automation-discard = Descartar
# A button in that question; keep it short.
main-window-automation-save = Guardar
# The sidebar's placeholder when there are no Automations.
main-window-automations-none = Todavía no hay automatizaciones
# The sidebar section's heading over the Automations.
main-window-automations-heading = Automatizaciones
# The sidebar row that starts a new Automation.
main-window-new-automation = Nueva automatización
# A row menu's item that renames the row.
main-window-rename = Cambiar nombre
# A row menu's item that turns an Automation's Trigger off.
main-window-automation-disable = Desactivar
# A row menu's item that turns an Automation's Trigger on.
main-window-automation-enable = Activar
# A row menu's item that opens the dialog moving a thing to another Account.
main-window-move-to-account = Mover a otra cuenta…
# A row menu's item that deletes the row; the question follows.
main-window-delete = Eliminar…
# A row menu's submenu that moves a thing into a Project.
main-window-move-to-project = Mover a un proyecto
# The submenu's item that takes a thing out of any Project.
main-window-no-project = Sin proyecto

## The title bar's buttons.

# The tooltip of the title bar's button while the sidebar is shown.
main-window-title-hide-sidebar = Ocultar barra lateral
# The tooltip of the title bar's button while the sidebar is hidden.
main-window-title-show-sidebar = Mostrar barra lateral
# The tooltip of the window's minimize button.
main-window-title-minimize = Minimizar
# The tooltip of the window's restore button.
main-window-title-restore = Restaurar
# The tooltip of the window's maximize button.
main-window-title-maximize = Maximizar
# The tooltip of the window's close button.
main-window-title-close = Cerrar

## The sidebar's Projects.

# The label of the dialog button that confirms a deletion; keep it short.
main-window-confirm-delete = Eliminar
# The placeholder of the box a new Project is named in.
main-window-project-name-placeholder = Dale un nombre al proyecto
# The sidebar's placeholder when there are no Projects.
main-window-projects-none = Todavía no hay proyectos
# The sidebar section's heading over the Projects.
main-window-projects-heading = Proyectos
# The tooltip of the button that starts a new Project.
main-window-project-new-tip = Nuevo proyecto
# The tooltip of the line under the naming box, which moves the new Project to the next Account. $account is that Account's name.
main-window-project-account-tip = Haz clic para cambiar a { $account }
# The tooltip of a Project row's button that starts a Task in it.
main-window-project-new-task-tip = Nueva tarea en este proyecto
# The tooltip of a Project row's menu button.
main-window-project-actions = Acciones del proyecto
# The tooltip of a folded Project's chevron.
main-window-project-show-tasks = Mostrar sus tareas
# The tooltip of an open Project's chevron.
main-window-project-fold-tasks = Contraer sus tareas
# A Project menu's item that opens the Project.
main-window-project-open = Abrir proyecto
# A Project menu's item that opens the Project's Connectors.
main-window-project-connectors = Conectores…
# A Project menu's item that opens the Project's Instructions.
main-window-project-instructions = Instrucciones
# A Project menu's item that attaches a Folder.
main-window-project-attach-folder = Adjuntar carpeta
# A Project menu's item that attaches a Folder the agent can only read.
main-window-project-attach-folder-read-only = Adjuntar carpeta en solo lectura
# A Project menu's item that asks where the Project goes.
main-window-project-move-to = Mover a…
# A Project row's tooltip when it has no Folders. $name is the Project's name; the name goes on the first line.
main-window-project-tooltip-no-folders = { $name }
    Todavía no hay carpetas
# The tooltip of the arrow beside New Chat.
main-window-new-menu-tip = Más formas de empezar
# An item of the menu beside New Chat.
main-window-new-cowork-task = Nueva tarea Cowork
# An item of the menu beside New Chat.
main-window-new-project = Nuevo proyecto

## The sidebar's Tasks.

# The sidebar section's heading over the pinned Tasks.
main-window-tasks-pinned = Fijadas
# The sidebar's placeholder when there are no Tasks.
main-window-tasks-none = Tus tareas aparecen aquí
# The sidebar section's heading over the Tasks.
main-window-tasks-heading = Tareas
# A Task menu's item that unpins the Task.
main-window-task-unpin = Dejar de fijar
# A Task menu's item that pins the Task.
main-window-task-pin = Fijar
# A Task menu's item that opens its Project's directory in the file manager.
main-window-task-open-project-directory = Abrir directorio del proyecto
# The Move to Project submenu's disabled item when there are no Projects.
main-window-task-no-projects = Todavía no hay proyectos
# The Move to Project submenu's item that takes the Task out of its Project.
main-window-task-remove-from-project = Quitar del proyecto
# The question before deleting a Task. $title is the Task's title.
main-window-task-delete-question = ¿Eliminar «{ $title }»?

## The Setup screen and the welcome screen.

# The Setup screen's title.
main-window-setup-title = Configurar Concierge
# The Setup screen's first paragraph.
main-window-setup-intro = Para usar Concierge, instala Claude Code, Codex o Pi en este equipo e inicia sesión. Puedes configurar Claude Code o Codex abajo.
# What the Setup screen says while the daemon restarts to use a Harness it found. $harness is the Harness's name.
main-window-setup-restarting = Se detectó { $harness }. Concierge está reiniciando su servicio en segundo plano para usarlo…
# The line beside the Pi documentation button.
main-window-setup-pi-works = También puedes usar Pi. Consulta su documentación para configurarlo.
# The button that opens Pi's documentation.
main-window-setup-pi-docs = Documentación de Pi
# The Setup screen's button that checks the Harnesses again; keep it short.
main-window-setup-check-again = Volver a comprobar
# The welcome screen's hint under the question.
main-window-welcome-hint = Inicia un chat, trabaja en una de tus carpetas o retoma una tarea de la barra lateral.
# The welcome screen's button that starts a Chat; keep it short.
main-window-welcome-new-chat = Nuevo chat
# The welcome screen's button that starts a Cowork task; keep it short.
main-window-welcome-new-cowork = Nueva tarea Cowork
# The title of the pane shown while nothing answers for the daemon.
main-window-offline-title = Concierge no puede conectarse con su servicio en segundo plano
# The line under that title.
main-window-offline-detail = Tus chats, tareas y automatizaciones volverán a aparecer cuando el servicio responda. Concierge sigue intentando conectarse.
# The pane's button that reaches for the daemon again; keep it short.
main-window-offline-try-again = Reintentar

## The sidebar's search.

# The placeholder of the sidebar's search box.
main-window-search-placeholder = Buscar en todas las tareas
# The sidebar section's heading over the search hits.
main-window-search-results = Resultados de búsqueda
# The sidebar's placeholder when a search matches nothing.
main-window-search-no-match = No hay coincidencias
# The sidebar's placeholder in an Account group with nothing in it.
main-window-nothing-here = Todavía no hay nada aquí
# The tooltip over an Account's heading when the Account syncs. $name is the Account's name, $host the server it syncs through.
main-window-account-syncs-through = { $name }
    Se sincroniza con { $host }

# The line under the new Project's naming box. $account is the Account it will go in.
main-window-project-in-account = En { $account }

## Notices about an app and a background service of different versions.

# The notice's title when the background service is newer than the app.
main-window-skew-newer-title = Sal de Concierge y vuelve a abrirlo para actualizarlo.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-newer-detail = La aplicación es la versión { $app } y su servicio en segundo plano, la { $daemon }.
# The notice's title when the app was updated under a running background service.
main-window-skew-older-title = Concierge se actualizó. Reinicia su servicio en segundo plano para terminar.
# Under that title. $app is the app's version, $daemon the service's.
main-window-skew-older-detail = La aplicación es la versión { $app } y el servicio sigue en la { $daemon }. Si reinicias cuando esté inactivo, se esperará a que terminen las tareas en curso. Si reinicias ahora, se detendrán y continuarán con tu próximo mensaje.
# The notice's title while the app asks the service to restart.
main-window-skew-asking = Solicitando el reinicio del servicio en segundo plano…
# Under the waiting title: when the restart happens.
main-window-skew-waiting-detail = Se reiniciará en cuanto terminen.
# The notice's title while the service restarts.
main-window-skew-restarting = Reiniciando el servicio en segundo plano…
# The notice's title when the service couldn't be asked to restart.
main-window-skew-failed = Concierge no pudo solicitar el reinicio de su servicio en segundo plano.
# The notice's title while the restart waits for working Tasks. $busy is how many.
main-window-skew-waiting-title = { $busy ->
    [one] Se reiniciará cuando termine 1 tarea…
   *[other] Se reiniciará cuando terminen { $busy } tareas…
}
# The notice's title when the app is older than a service that speaks another protocol.
main-window-skew-incompatible-newer-title = Actualiza Concierge para seguir trabajando.
# Under that title. $app and $daemon are the two protocol versions.
main-window-skew-incompatible-newer-detail = Después vuelve a abrirlo. La aplicación es más antigua que su servicio en segundo plano ({ $app } y { $daemon }).
# The notice's title when the service speaks an older protocol than the app.
main-window-skew-incompatible-older-title = Reinicia el servicio para terminar la actualización.
# Under that title.
main-window-skew-incompatible-older-detail = Las tareas en curso se detendrán y continuarán con tu próximo mensaje.
# The notice's title when the protocol versions are equal but the service refuses.
main-window-skew-incompatible-equal-title = Reinicia Concierge para que las versiones coincidan.

# The header's menu entry for the Task's own scratch folder.
main-window-place-scratch = Carpeta de trabajo privada
# The header's menu entry for the Project's own folder.
main-window-place-project-directory = Directorio del proyecto
