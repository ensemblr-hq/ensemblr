
## Settings: the model and state layers (defaults, storage, network, about, shortcuts, skills, open at login, keys)

# Defaults for new Tasks, line at the top of the pane. `concierge chat` is a command; keep it in backticks.
settings-m-defaults-applies-to = Se aplica a las tareas nuevas de la ventana principal, el panel rápido y `concierge chat`. Las automatizaciones conservan su configuración.

# Defaults for new Tasks, note under the "Follow my last choice" switch.
settings-m-defaults-follow-note = Cuando cambias el nivel de acceso o el modo de aprobación de una tarea, las tareas nuevas también usan ese ajuste.

# Note after a change switched Grants off. { $name } is a Grant such as Browser control, { $level } the Access level.
settings-m-defaults-off-one = Se desactivó { $name } porque { $level } no lo permite.

# Same for several Grants. { $names } is a list of Grants.
settings-m-defaults-off-many = Se desactivaron { $names } porque { $level } no los permite.

# Confirm dialog title before every new Task starts at Full access.
settings-m-defaults-full-title = ¿Iniciar todas las tareas nuevas con acceso completo?

# Confirm dialog text for Full access.
settings-m-defaults-full-detail = Las tareas nuevas actúan en tu nombre sin aislamiento.

# Confirm button for Full access.
settings-m-defaults-full-confirm = Usar acceso completo

# Confirm dialog title before every new Task starts in Never ask mode.
settings-m-defaults-never-ask-title = ¿Iniciar todas las tareas nuevas con «No preguntar nunca»?

# Confirm dialog title before every new Task starts in Auto mode.
settings-m-defaults-auto-title = ¿Iniciar todas las tareas nuevas en modo automático?

# Confirm dialog text for Auto mode.
settings-m-defaults-auto-detail = Las tareas nuevas harán todo lo que permita su nivel de acceso sin pedirte permiso.

# Confirm button for Auto mode.
settings-m-defaults-auto-confirm = Usar modo automático

# Confirm dialog title before a Grant is on for every new Task. { $grant } is the Grant's name.
settings-m-defaults-grant-title = ¿Iniciar todas las tareas nuevas con { $grant }?

# Confirm dialog text for the browser control Grant.
settings-m-defaults-grant-detail-browser = Las tareas nuevas podrán usar tu navegador con la sesión iniciada.

# Confirm dialog text for the computer use Grant.
settings-m-defaults-grant-detail-computer = Las tareas nuevas podrán ver tu pantalla y controlar el ratón y el teclado cuando les des permiso en cada turno.

# Confirm button for a Grant. { $grant } is the Grant's name.
settings-m-defaults-grant-confirm = Activar { $grant }

# Access level row note. { $note } is what the level allows, { $names } the Grants it switches off.
settings-m-defaults-level-switches-off = { $note } Desactiva { $names }.

# Approval mode row note for Ask.
settings-m-defaults-mode-ask = Pide permiso antes de cada escritura, comando de terminal y acción saliente.

# Approval mode row note for Auto.
settings-m-defaults-mode-auto = Actúa por su cuenta, pero pide permiso antes de eliminar definitivamente archivos fuera de la carpeta de trabajo privada de la tarea.

# Approval mode row note for Never ask. Ask first is a Connector setting.
settings-m-defaults-mode-never-ask = Actúa sin pedir permiso, salvo para los conectores con «Preguntar primero».

# Model and thinking level lists, first row: Claude Code's own default.
settings-m-defaults-claude-code-default = Opción predeterminada de Claude Code

# Model list, shown while Claude Code has not said which models it offers.
settings-m-defaults-models-unknown = Los modelos aparecen cuando se inicia Claude.

# Model list, line under the first row when Claude Code gives no description.
settings-m-defaults-whichever-model = El modelo que elija Claude Code.

# Model list, line under the first row when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-in-use-until = En uso hasta que Claude Code vuelva a ofrecer { $name }.

# Model list, warning when the saved model is not offered. { $name } is the model's name.
settings-m-defaults-no-longer-offered = Claude Code ya no ofrece { $name }. Las tareas nuevas usan el modelo predeterminado de Claude Code.

# Model name with the 1M token context suffix. { $name } is the model alias, such as Sonnet.
settings-m-defaults-wide-context = { $name } (contexto de 1 M)

# Thinking level row, line under Claude Code default.
settings-m-defaults-think-default-detail = Claude Code decide cuánto tiempo razonar.

# Thinking level row name.
settings-m-defaults-think-low = Bajo

# Thinking level row, line under Low.
settings-m-defaults-think-low-detail = El más rápido

# Thinking level row name.
settings-m-defaults-think-medium = Medio

# Thinking level row, line under Medium.
settings-m-defaults-think-medium-detail = Equilibrado

# Thinking level row name.
settings-m-defaults-think-high = Alto

# Thinking level row, line under High.
settings-m-defaults-think-high-detail = Más exhaustivo

# Thinking level row name.
settings-m-defaults-think-xhigh = Muy alto

# Thinking level row, line under Extra high.
settings-m-defaults-think-xhigh-detail = Aún más exhaustivo

# Thinking level row name.
settings-m-defaults-think-max = Máximo

# Thinking level row, line under Max.
settings-m-defaults-think-max-detail = El más exhaustivo

# Storage settings, line at the top of the pane.
settings-m-storage-intro = Tus tareas y todo lo que Concierge y sus tareas guardan en este equipo, incluidas las tareas eliminadas. Los archivos que quites aquí se envían a la papelera.

# Storage settings, line under the "Clean up deleted Tasks" button: what it takes and what it leaves.
settings-m-storage-cleanup-line = Sus carpetas de trabajo privadas y los archivos de sesión de sus agentes. Los archivos que crearon en tus carpetas o en la carpeta personal se conservan. Puedes quitarlos uno por uno en «Tareas».

# Storage settings, line above the list of Tasks.
settings-m-storage-tasks-line = Tareas activas y tareas eliminadas que aún tienen archivos en el disco, con sus datos. Selecciona varias para eliminarlas juntas.

# Storage settings, line above the orphans: files that belong to no Task.
settings-m-storage-orphans-line = Carpetas de trabajo privadas y archivos de Claude Code que no pertenecen a ninguna tarea conocida por Concierge.

# Storage settings, note under the speech model row: what removing it costs.
settings-m-storage-speech-model-note = El dictado volverá a descargar el modelo que necesite la próxima vez que lo uses.

# Storage settings, tooltip on a disabled Move to trash button for a live Task's Scratch or Claude Code files.
settings-m-storage-in-use = La tarea todavía lo usa. Elimina la tarea para quitarlo.

# Storage settings, tooltip on a disabled Move to trash button for an Output outside the cleanable folders.
settings-m-storage-outside = Está fuera de las carpetas que Concierge puede limpiar.

# Storage settings, title for a Task that has no title yet.
settings-m-storage-untitled = Sin título

# Storage settings, filter choice: all Tasks, live and deleted.
settings-m-storage-shown-all = Todas

# Storage settings, filter choice: only Tasks that were not deleted.
settings-m-storage-shown-live = Activas

# Storage settings, filter choice: only deleted Tasks.
settings-m-storage-shown-deleted = Eliminadas

# Storage settings, sort choice: largest first.
settings-m-storage-sort-size = Tamaño

# Storage settings, sort choice: latest first.
settings-m-storage-sort-date = Fecha

# Storage settings, Project filter choice for a Project without a name.
settings-m-storage-unnamed-project = Proyecto sin nombre

# Storage settings, Project filter choice for Tasks in no Project.
settings-m-storage-no-project = Sin proyecto

# Storage settings, Project filter button when no Project is picked.
settings-m-storage-all-projects = Todos los proyectos

# Dialog title before a deleted Task is removed from the Sync server. { $title } is the Task's title.
settings-m-storage-remove-title = ¿Quitar «{ $title }» del servidor?

# Dialog text under that title. { $server } is the Sync server's host.
settings-m-storage-remove-note = El historial, los archivos y las copias publicadas se eliminan definitivamente de { $server }. Todos los equipos que tengan la tarea, los tuyos y los de las personas con quienes la compartiste, quitarán su copia al sincronizarse. Hasta entonces, cada equipo conserva su copia. Esta acción es irreversible.

# Task title used inside the remove-from-server question when the Task has no title.
settings-m-storage-untitled-task = Tarea sin título

# Line under a Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-active = Activa { $when }

# Line under a deleted Task's title. { $when } is a relative time such as "2 days ago".
settings-m-storage-deleted = Eliminada { $when }

# Storage totals bar legend: Task Scratch folders.
settings-m-storage-share-scratch = Carpeta de trabajo privada

# Storage totals bar legend: files attached to messages.
settings-m-storage-share-attachments = Adjuntos

# Storage totals bar legend: Outputs kept outside a Scratch folder.
settings-m-storage-share-outputs-elsewhere = Archivos generados fuera de la carpeta de trabajo privada

# Storage totals bar legend: Claude Code session files.
settings-m-storage-share-claude-sessions = Sesiones de Claude Code

# Storage totals bar legend: Codex session files.
settings-m-storage-share-codex-sessions = Sesiones de Codex

# Storage totals bar legend: Pi session files.
settings-m-storage-share-pi-sessions = Sesiones de Pi

# Storage totals bar legend: Muse Code session files.
settings-m-storage-share-muse-sessions = Sesiones de Muse Code

# Storage totals bar legend: downloaded speech models.
settings-m-storage-share-speech-models = Modelos de voz

# Storage totals bar legend: Concierge's database.
settings-m-storage-share-database = Base de datos

# Storage item kind label: a Scratch folder.
settings-m-storage-kind-scratch = Carpeta de trabajo privada

# Storage item kind label: an Output the Task created.
settings-m-storage-kind-created = Creado

# Storage item kind label: an Output the Task changed.
settings-m-storage-kind-changed = Modificado

# Storage item kind label: a folder the Task works in.
settings-m-storage-kind-work-folder = Carpeta de trabajo

# Storage item kind label: the downloaded speech model.
settings-m-storage-kind-speech-model = Modelos de voz

# Storage item line when the file is gone.
settings-m-storage-missing = No encontrado

# Storage item line. { $size } is a size such as 2.1 MB.
settings-m-storage-in-attachments = { $size } en adjuntos

# Storage item line for an Output or work folder inside the Task's Scratch.
settings-m-storage-in-scratch = En su carpeta de trabajo privada

# Summary of files a bulk action moves to the trash, such as "3 items, 2.1 MB".
settings-m-storage-batch-summary = { $count ->
    [one] { $count } elemento, { $size }
   *[other] { $count } elementos, { $size }
}

# Count of files, such as "3 items".
settings-m-storage-items = { $count ->
    [one] { $count } elemento
   *[other] { $count } elementos
}

# Message after files were moved to the trash. { $size } is the space freed.
settings-m-storage-trashed = { $count ->
    [one] Se movió { $count } elemento ({ $size }) a la papelera.
   *[other] Se movieron { $count } elementos ({ $size }) a la papelera.
}

# Storage settings, tooltip on a deleted Task that can't be picked for bulk cleanup.
settings-m-storage-nothing-to-clean = Solo quedan los archivos en tus carpetas o en la carpeta personal. Puedes quitarlos uno por uno.

settings-m-storage-hidden-tasks = { $count ->
    [one] Se oculta { $count } tarea eliminada que ya no tiene nada en el disco.
   *[other] Se ocultan { $count } tareas eliminadas que ya no tienen nada en el disco.
}

# Storage settings, bulk summary under the list. "Tasks" are Concierge Tasks.
settings-m-storage-bulk-summary = { $count ->
    [one] { $count } tarea, { $size }
   *[other] { $count } tareas, { $size }
}

# Dialog title before deleting one picked Task. { $title } is the Task's title.
settings-m-storage-bulk-delete-one = ¿Eliminar «{ $title }»?

# Dialog title before deleting several picked Tasks.
settings-m-storage-bulk-delete-many = { $count ->
    [one] ¿Eliminar { $count } tarea?
   *[other] ¿Eliminar { $count } tareas?
}

# Dialog text when the one picked Task was deleted already. { $size } is the space its files take.
settings-m-storage-bulk-description-already-one = La tarea ya se eliminó. Su carpeta de trabajo privada y sus archivos de sesión ({ $size }) se envían a la papelera. Los archivos que creó en tus carpetas o en la carpeta personal se conservan.

# Dialog text when every picked Task was deleted already.
settings-m-storage-bulk-description-already-many = Las tareas ya se eliminaron. Sus carpetas de trabajo privadas y sus archivos de sesión ({ $size }) se envían a la papelera. Los archivos que crearon en tus carpetas o en la carpeta personal se conservan.

# Dialog text when the one picked Task is live.
settings-m-storage-bulk-description-live-one = Se elimina la conversación y se envían a la papelera la carpeta de trabajo privada y los archivos de sesión ({ $size }). Los archivos que creó en tus carpetas o en la carpeta personal se conservan.

# Dialog text when several live Tasks are picked.
settings-m-storage-bulk-description-live-many = Se eliminan las conversaciones y se envían a la papelera las carpetas de trabajo privadas y los archivos de sesión ({ $size }). Los archivos que crearon en tus carpetas o en la carpeta personal se conservan.

# Dialog text when live Tasks are picked together with exactly one that was deleted already.
settings-m-storage-bulk-description-mixed-one = Se eliminan las conversaciones y se envían a la papelera las carpetas de trabajo privadas y los archivos de sesión ({ $size }). Una tarea ya se eliminó y solo quedan sus archivos. Los archivos que crearon en tus carpetas o en la carpeta personal se conservan.

# Dialog text when live Tasks are picked together with { $already } that were deleted already (two or more).
settings-m-storage-bulk-description-mixed-many = Se eliminan las conversaciones y se envían a la papelera las carpetas de trabajo privadas y los archivos de sesión ({ $size }). Ya se eliminaron { $already } tareas y solo quedan sus archivos. Los archivos que crearon en tus carpetas o en la carpeta personal se conservan.

# Storage settings, row over the list while nothing is picked.
settings-m-storage-select-all = Seleccionar todo

# Storage settings, row over the list. { $picked } of { $selectable } Tasks are picked and take { $size }.
settings-m-storage-selection-line = { $picked } de { $selectable } seleccionadas · { $size }

# Message after Tasks were deleted from the Storage list.
settings-m-storage-bulk-deleted = { $count ->
    [one] Se eliminó { $count } tarea.
   *[other] Se eliminaron { $count } tareas.
}

# Error when the one live Task could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-one = No se pudo eliminar la tarea. ({ $error })

# Error when some of several live Tasks could not be deleted. { $error } is the first error.
settings-m-storage-bulk-failed-many = No se pudieron eliminar { $failed } de { $asked } tareas. ({ $error })

# Delete Task dialog text when the Task's storage was not read yet.
settings-m-storage-deletion-general = Se elimina la conversación y se envían a la papelera la carpeta de trabajo privada y los archivos de sesión. Los archivos que modificó en tus carpetas se conservan.

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-scratch = su carpeta de trabajo privada ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-claude = su sesión de Claude Code ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-codex = su sesión de Codex ({ $size })

# Delete Task dialog, one thing that goes to the trash. { $size } is its size.
settings-m-storage-deletion-pi = su sesión de Pi ({ $size })

# Part of the delete question: the Muse Code session. { $size } is its size, such as 48 KB.
settings-m-storage-deletion-muse = su sesión de Muse Code ({ $size })

# Delete Task dialog text when no files go to the trash.
settings-m-storage-deletion-nothing = Se elimina la conversación.

# Delete Task dialog text when one thing goes to the trash. { $what } is such as "its Scratch (2.1 MB)".
settings-m-storage-deletion-one = Se elimina la conversación y se envía a la papelera { $what }.

# Delete Task dialog text when two things go to the trash.
settings-m-storage-deletion-two = Se elimina la conversación y se envían a la papelera { $first } y { $second }.

# Delete Task dialog, added after the text above when the Task created Outputs outside its Scratch.
settings-m-storage-deletion-with-outputs = { $moved } La tarea también creó los archivos que ves abajo. Se conservarán los que dejes sin seleccionar.

# Network settings, line at the top of the pane: what the lists are for and when a change takes hold.
settings-m-network-applies-to = Se aplica a cada tarea y ejecución con un nivel inferior a «Acceso a la carpeta personal» la próxima vez que se inicie su agente. Las que ya estén en curso conservan los servidores con los que se iniciaron.

# Network settings note on what no list can do. `:28981` is a port.
settings-m-network-ports-note = Por debajo de «Acceso a la carpeta personal», las tareas solo pueden acceder a los puertos 80 y 443. Para usar otro puerto, como Paperless en `:28981`, usa «Acceso a la carpeta personal».

# Network settings note on why a host on this computer can stay blocked after it was added.
settings-m-network-localhost-note = Un nombre que solo apunta a este equipo permanece bloqueado a menos que también incluyas `localhost` o su dirección.

# Network settings line above the user's own hosts. Folder access and Sandboxed are access levels.
settings-m-network-your-hosts-line = «Acceso a carpetas» puede conectarse a estos servidores. «Acceso aislado» se limita a los servidores que necesita su ejecutor.

# Network settings line above a Connector's hosts. Home access, Sandboxed are access levels.
settings-m-network-servers-line = Cada conector puede acceder a sus servidores en todos los niveles inferiores a «Acceso a la carpeta personal», incluido «Acceso aislado».

# Network settings line above the built-in hosts.
settings-m-network-built-in-line = Todas las tareas ya tienen acceso a estos servidores.

# Network settings line above the hosts a Task's proxy refused.
settings-m-network-refused-line = Agrega un servidor para permitir el acceso desde «Acceso a carpetas». Se rechazaron los intentos de las tareas de acceder a estos servidores.

# Alert note when the network settings file is invalid; what is wrong with the file shows under it.
settings-m-network-problem-note = Las tareas con un nivel inferior a «Acceso completo» no pueden iniciarse hasta que se corrija el archivo de configuración de red. Ábrelo, corrige el problema indicado abajo y vuelve a intentarlo.

# Placeholder of the host field while it is empty.
# Same as English.
settings-m-network-placeholder = example.com

# Refusal under the host field when the host is already listed. { $host } is the typed host.
settings-m-network-already-in-list = `{ $host }` ya está en la lista.

# Refusal under the host field when a listed pattern covers the typed host.
settings-m-network-list-covers = `{ $listed }`, que ya está en la lista, cubre `{ $host }`.

settings-m-network-invalid = `{ $host }` no es un nombre de host, un comodín `*.` ni una dirección IP.
settings-m-network-apex = Esto cubre los subdominios de { $apex }, no { $apex }. Añade { $apex } aparte si también lo necesitas.
settings-m-network-shared-service = { $service } aloja sitios de cualquiera, así que *.{ $service } permite a las tareas llegar a todos, incluidos los de desconocidos. Indica el host exacto.
settings-m-network-top-level = *.{ $domain } cubre todos los sitios bajo .{ $domain }. Indica en su lugar los hosts que necesitas.

# Refusal under the host field when a built-in host is reached at every access level.
settings-m-network-reached-every-level = Todos los niveles ya pueden acceder a `{ $host }`.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-every-level-through = Todos los niveles ya pueden acceder a `{ $host }` mediante `{ $through }`.

# Refusal under the host field when a built-in host is reached by Folder access.
settings-m-network-reached-folder-access = «Acceso a carpetas» ya puede acceder a `{ $host }`.

# Same, when a wider built-in host `{ $through }` covers it.
settings-m-network-reached-folder-access-through = «Acceso a carpetas» ya puede acceder a `{ $host }` mediante `{ $through }`.

# About, and the copied version info: the build of a development build.
settings-m-about-development-build = Compilación de desarrollo

# About, "Installed" row: the app was built from source, not installed as an AppImage or from Nix.
settings-m-about-install-mac-app = Aplicación para Mac
settings-m-about-install-source = Compilado desde el código fuente

# Copied version info line. { $build } is a commit and date, or the development build text.
settings-m-about-build-line = Compilación: { $build }

# Copied version info line. { $install } is AppImage, Nix or the built-from-source text.
settings-m-about-installed-line = Instalación: { $install }

# Copied version info line. { $id } is the app id, such as dev.ensemblr.concierge.
settings-m-about-app-id-line = ID de la aplicación: { $id }

# Copied version info line. { $version } is the daemon's version.
settings-m-about-service-line = Servicio en segundo plano: { $version }

# Row label in the report's App section.
settings-m-about-row-version = Versión

# Row label in the report's App section.
settings-m-about-row-build = Compilación

# Row label in the report's App section.
settings-m-about-row-installed = Instalación

# Row label in the report's App section.
settings-m-about-row-app-id = ID de la aplicación

# Shortcuts settings, command name: start a new chat.
settings-m-shortcuts-label-new-chat = Nuevo chat

# Shortcuts settings, command name: open Settings.
settings-m-shortcuts-label-open-settings = Abrir configuración

# Shortcuts settings, command name: search across all Tasks.
settings-m-shortcuts-label-search-tasks = Buscar en todas las tareas

# Shortcuts settings, command name: go to the previous Task in the sidebar.
settings-m-shortcuts-label-previous-task = Tarea anterior

# Shortcuts settings, command name: go to the next Task in the sidebar.
settings-m-shortcuts-label-next-task = Tarea siguiente

# Shortcuts settings, command name: scroll to the message the user wrote before.
settings-m-shortcuts-label-previous-prompt = Mensaje anterior

# Shortcuts settings, command name: scroll to the message the user wrote after.
settings-m-shortcuts-label-next-prompt = Mensaje siguiente

# Shortcuts settings, command name: toggle the sidebar.
settings-m-shortcuts-label-toggle-sidebar = Mostrar u ocultar la barra lateral

# Shortcuts settings, command name: toggle the Outputs panel.
settings-m-shortcuts-label-toggle-outputs = Mostrar u ocultar los archivos generados

# Shortcuts settings, command name on macOS: the app stays in the menu bar, so this closes windows only.
settings-m-shortcuts-label-close-all-windows = Cerrar todas las ventanas

# Shortcuts settings, command name on Linux: quit the app.
settings-m-shortcuts-label-quit = Salir

# Shortcuts settings, line under the search command.
settings-m-shortcuts-description-search-tasks = Coloca el cursor en el campo de búsqueda de la barra lateral.

# Shortcuts settings, line under the previous and next prompt commands.
settings-m-shortcuts-description-prompt-jump = Desplaza la tarea abierta al mensaje anterior o siguiente que escribiste.

# Shortcuts settings, line under the close-all-windows command on macOS.
settings-m-shortcuts-description-quit-mac = Concierge sigue en ejecución en la barra de menús. Usa el icono de la barra de menús para salir.

# Shortcuts settings, line under the quit command on Linux.
settings-m-shortcuts-description-quit = Funciona desde cualquier ventana de Concierge.

# Shortcuts settings, warning under a command whose keystroke another command has. { $command } is that command's name.
settings-m-shortcuts-clash-command = También es el atajo para { $command }

# Shortcuts settings, warning under a command whose keystroke text fields act on.
settings-m-shortcuts-clash-text-fields = Los campos de texto usan esta tecla

# Send key setting, detail under the Enter option on Linux.
settings-m-shortcuts-detail-enter-linux = Shift+Enter inserta una línea nueva.

# Send key setting, detail under the Enter option on macOS. ⇧ is the Shift key glyph.
settings-m-shortcuts-detail-enter-mac = ⇧Enter inserta una línea nueva.

# Send key setting, detail under the Ctrl+Enter (⌘Enter on macOS) option.
settings-m-shortcuts-detail-ctrl-enter = Enter inserta una línea nueva.

# Composer hint. { $keys } is the key that sends, such as Enter or Ctrl+Enter.
settings-m-shortcuts-hint-send = { $keys } para enviar

# Quick panel hint under an answer. { $keys } is the key that sends.
settings-m-shortcuts-hint-quick-panel = { $keys } pregunta · Esc cierra

# Skills section, text under the section title. Scratch is a Task's own folder.
settings-m-skills-intro = Las habilidades son instrucciones que todos los agentes cargan cuando son pertinentes para el trabajo. Se sincronizan con tus otros equipos. Con un nivel inferior a «Acceso completo», las tareas dejan las habilidades nuevas en su carpeta de trabajo privada para que puedas agregarlas.

# Skills section, line under the Concierge Skills title.
settings-m-skills-concierge-line = Las tareas nuevas reciben las habilidades activadas además de las propias de cada agente.

# Skills section, shown when the list of Concierge Skills is empty.
settings-m-skills-none-yet = Concierge aún no tiene habilidades. Agrega una para que todos los agentes puedan usarla.

# Skills section, line under the agents' own skills title.
settings-m-skills-harnesses-line = Concierge solo las muestra porque las guarda cada agente. Agrégalas o quítalas en el agente.

# Skills section, shown when an agent's list holds none.
settings-m-skills-no-own = Todavía no tiene habilidades propias.

# Delete dialog title. { $name } is the Skill's name.
settings-m-skills-delete-title = ¿Eliminar «{ $name }»?

# Delete dialog text under the title.
settings-m-skills-delete-note = Las tareas nuevas dejarán de recibir esta habilidad en todos los equipos de tu cuenta. Esta acción es irreversible.

# Count of an agent's own skills, next to its name.
settings-m-skills-counted = { $count ->
    [0] Sin habilidades
    [one] { $count } habilidad
   *[other] { $count } habilidades
}

# Where an agent keeps its skills, one folder. { $directory } is a path in backticks, drawn as code.
settings-m-skills-looks-in-one = Busca en { $directory }.

# Where an agent keeps its skills, several folders. { $first } is a comma-separated list of paths in backticks, { $last } the final one.
settings-m-skills-looks-in-many = Busca en { $first } y { $last }.

# Skill editor title for a new Skill.
settings-m-skills-new-title = Nueva habilidad

# Skill editor title for an existing Skill. { $name } is the Skill's name.
settings-m-skills-edit-title = Editar { $name }

# Where on macOS the user turns Concierge back on after turning it off. Match the wording of the system's own Settings app.
settings-m-open-at-login-login-items = Ajustes del Sistema › General › Ítems de inicio y extensiones

# Open at login row where a Nix configuration decides.
settings-m-open-at-login-managed-by-nix = Tu configuración de Nix administra esta opción.

# Open at login row when the user turned the Mac app off in System Settings. { $where } is the System Settings path.
settings-m-open-at-login-system-settings = Concierge está desactivado en { $where }. Vuelve a activarlo allí.

# Open at login row on Linux where home-manager decides. { $option } is a home-manager option name.
settings-m-open-at-login-nix-linux = Cámbialo con `{ $option }`.

# Open at login row on macOS where a Nix configuration decides.
settings-m-open-at-login-nix-mac = Cámbialo donde tu configuración de Nix inicia Concierge.

# Open at login row when the AppImage leaves the autostart entry to another installation.
settings-m-open-at-login-other-installation = Concierge también está instalado de otra forma en este equipo, por ejemplo con home-manager. El AppImage no modifica esa instalación. Cambia la opción en la configuración de esa instalación.

# Open at login row on Linux for a build that is neither the AppImage nor started by Nix.
settings-m-open-at-login-nothing-linux = Solo el AppImage o la versión de Nix de Concierge se abren al iniciar sesión. Esta compilación no es ninguna de ellas.

# Open at login row on macOS for a binary run outside its app bundle.
settings-m-open-at-login-nothing-mac = Solo se abre al iniciar sesión si Concierge.app está en Aplicaciones. Esta compilación se ejecuta fuera del paquete de la aplicación.

# Recovery key field, while it is empty. Shows the shape of the key; keep the groups of four.
# Same as English.
settings-m-keys-placeholder = XXXX-XXXX-XXXX-…

# Recovery key row while signing in to an Account that exists already.
settings-m-keys-sign-in-key-line = Esta clave cifra todo el contenido de la cuenta. Sin ella, este equipo inicia sesión, pero no sincroniza datos.

# Row that unlocks an Account. The key is 32 letters and digits.
settings-m-keys-unlock-line = 32 letras y dígitos, tal como los anotaste.

# Fingerprint row in Settings. Collaborators are the people a Task is shared with.
settings-m-keys-fingerprint-line = Es la huella tuya que ven tus colaboradores. Si la que ven es distinta, espera a que coincida antes de compartir.

# Recovery key row of an Account that can make a new key.
settings-m-keys-recovery-row-line = Permite abrir esta cuenta en un equipo nuevo.

# Dialog title before a new Recovery key replaces the old one.
settings-m-keys-new-key-title = ¿Crear una clave de recuperación?

# Dialog note under the new-key question.
settings-m-keys-new-key-note = La clave de recuperación actual dejará de funcionar. Un equipo nuevo solo podrá leer la cuenta con la clave nueva. Los equipos que ya tengan una sesión abierta seguirán sincronizándose.

# Title of the screen that shows a Recovery key made with the Account.
settings-m-keys-save-title = Guardar tu clave de recuperación

# Title of the screen that shows a Recovery key that replaced another.
settings-m-keys-save-new-title = Guardar tu nueva clave de recuperación

# Line on the Recovery key screen saying what the key is for.
settings-m-keys-save-line = Un equipo nuevo necesita esta clave para leer el contenido de la cuenta. Guárdala en un gestor de contraseñas o anótala. Solo se muestra una vez.

# Line on the Recovery key screen saying the old key no longer works.
settings-m-keys-old-key-gone = La clave de recuperación anterior ya no funciona.

# Warning on the Recovery key screen about losing the key.
settings-m-keys-loss-warning = Si pierdes esta clave y todos los equipos con una sesión abierta en la cuenta, perderás los datos para siempre. Nadie puede recuperarlos, ni siquiera el administrador del servidor.

# Checkbox label that has to be ticked before the Recovery key screen closes.
settings-m-keys-kept-label = Ya la guardé en un lugar seguro

# Line above the fingerprints in a shared Task's Collaborator list.
settings-m-keys-compare-line = Compara cada huella con la otra persona fuera de Concierge. Si no coinciden, puede que se haya sustituido una clave. Espera a que coincidan antes de compartir.

# Warning under a Collaborator whose key changed after they were invited.
settings-m-keys-changed-since-invited = Su clave cambió desde que recibió la invitación. Verifica la huella con esa persona antes de seguir compartiendo.

# Warning under the Task's starter whose key changed after the Collaborator joined.
settings-m-keys-changed-since-joined = Su clave cambió desde que te uniste. Verifica la huella con esa persona antes de seguir compartiendo.

# Line under the Recovery key screen's title. { $email } is the Account's email, { $host } the server.
settings-m-keys-for-line = Para `{ $email }` en `{ $host }`.

# Defaults for new Tasks, error line when a change failed. { $error } is the daemon's reason.
settings-m-defaults-change-failed = No se pudieron cambiar las opciones predeterminadas. Inténtalo de nuevo. ({ $error })

# Network settings, error line when a change to the hosts failed. { $error } is the daemon's reason.
settings-m-network-change-failed = No se pudieron cambiar los servidores. Inténtalo de nuevo. ({ $error })

# Skills section, error line when turning a Skill on or off failed. { $error } is the daemon's reason.
settings-m-skills-toggle-failed = No se pudo cambiar el estado de la habilidad. Inténtalo de nuevo. ({ $error })

# Skills section, error line when deleting a Skill failed. { $error } is the daemon's reason.
settings-m-skills-delete-failed = No se pudo eliminar la habilidad. Inténtalo de nuevo. ({ $error })

# Skills section, error line when reading a Skill failed. { $error } is the daemon's reason.
settings-m-skills-read-failed = No se pudo leer la habilidad. ({ $error })

# Storage settings, error line when removing a Task from the Sync server failed. { $error } is the reason.
settings-m-storage-remove-failed = No se pudo quitar del servidor. Inténtalo de nuevo. ({ $error })

# Storage settings, error line when moving files to the trash failed. { $error } is the reason.
settings-m-storage-trash-failed = No se pudieron mover a la papelera. Inténtalo de nuevo. ({ $error })

# Storage settings, error line when moving deleted Tasks' files to the trash failed. { $error } is the reason.
settings-m-storage-bulk-trash-failed = No se pudieron mover sus archivos a la papelera. ({ $error })

# Open at login row, error line when changing the setting failed. { $error } is the reason.
settings-m-open-at-login-change-failed = No se pudo cambiar si Concierge se abre al iniciar sesión. Inténtalo de nuevo. ({ $error })

# Open at login row, error line when reading what starts at login failed. { $error } is the reason.
settings-m-open-at-login-read-failed = No se pudo comprobar qué se abre al iniciar sesión. ({ $error })

## Settings panes: General, Hotkeys, Network, Storage, Skills, About, Defaults, Ensemblr Bridge, Connectors, and the parts they share.

# General pane, the Open at login row's description.
settings-general-open-at-login-description = Iniciar Concierge al iniciar sesión.

# General pane, under the Startup heading (macOS).
settings-general-startup-line-macos = Cuando inicias sesión, Concierge aparece en la barra de menús sin abrir ninguna ventana. Las automatizaciones se ejecutan al iniciar sesión aunque desactives esta opción.

# General pane, under the Startup heading (Linux).
settings-general-startup-line-other = Cuando inicias sesión, Concierge aparece en la bandeja del sistema sin abrir ninguna ventana. Las automatizaciones se ejecutan al iniciar sesión aunque desactives esta opción.

# General pane, shown while the system hasn't answered yet.
settings-general-checking = Comprobando qué se abre al iniciar sesión…

# General pane, the locked value when a Nix configuration turns Open at login on; keep it short.
settings-general-on = Activado

# General pane, the locked value when a Nix configuration turns Open at login off; keep it short.
settings-general-off = Desactivado

# General pane, the label of the Open at login row.
settings-general-open-at-login = Abrir al iniciar sesión

# General pane, button that reads the login list again after a failure.
settings-general-try-again = Reintentar

# General pane, the section heading.
settings-general-startup = Inicio

# Settings panes, button that loads a pane again after a failure.
settings-parts-try-again = Reintentar

# Settings panes, the failure line: what failed, then why. $what is the pane's own sentence, $reason the daemon's words.
# Same as English.
settings-parts-failed-with-reason = { $what }: { $reason }

# About pane, under the name. { $version } is the version number.
settings-about-version = Versión { $version }

# About pane, row label for the build.
settings-about-build = Compilación

# About pane, row label for how Concierge was installed.
settings-about-installed = Instalación

# About pane, row label for who made Concierge.
settings-about-creator = Autoría

# About pane, row label for the application id.
settings-about-app-id = ID de la aplicación

# About pane, row label for the background service.
settings-about-background-service = Servicio en segundo plano

# About pane, row label for the license.
settings-about-license = Licencia

# About pane, row label for the Rust crates' licenses.
settings-about-rust-crates = Crates de Rust

# About pane, heading of the open source software section.
settings-about-open-source = Software de código abierto

# About pane, button that copies the version info; keep it short.
settings-about-copy-version = Copiar información de versión

# About pane, shown beside the Copy button for a moment after copying.
settings-about-copied = Copiado

# About pane, tooltip of the Quit button. { $keys } is the shortcut.
settings-about-quit-tooltip = Salir de Concierge ({ $keys })

# About pane, button that quits the app; keep it short.
settings-about-quit = Salir de Concierge

# Connectors pane, heading of the section with the default for every Task.
settings-connectors-default-title = Opción predeterminada para todas las tareas

# Connectors pane, shown when reading the Connectors failed, before the reason.
settings-connectors-waiting-failed = No se pudieron leer los conectores

# Connectors pane, shown while the Connectors load.
settings-connectors-waiting-loading = Leyendo los conectores…

# Connectors pane, button that shows or hides how a Connector starts and its tools' own names.
settings-connectors-technical = Detalles técnicos

# Connectors pane, shown under an open Connector that listed no tools.
settings-connectors-no-tools = No ofreció herramientas la última vez que se conectó.

# Connectors pane, in an opened Connector that isn't connected and has no known tools.
settings-connectors-tools-once-connected = Sus herramientas aparecen cuando se conecta.

# Connectors pane, button that shows or hides a Connector's tools. { $count } is how many.
settings-connectors-tools-count = Herramientas · { $count }

# Ensemblr Bridge pane, the line under the default section's heading.
settings-ensemblr-default-line = Configuración que recibe cada tarea, salvo que la cambie la propia tarea o su proyecto. También necesita un proyecto de Ensemblr vinculado. Puedes vincularlo en la pestaña «Ensemblr» de un proyecto o con el botón del puente en el editor de mensajes.

# Ensemblr Bridge pane, the line under the Messages heading.
settings-ensemblr-messages-line = Aquí los agentes de Ensemblr pueden escribirle a una tarea.

# Ensemblr Bridge pane, heading of the section that says how Ensemblr is.
settings-ensemblr-status = Estado

# Ensemblr Bridge pane, heading of the section with the default for every Task.
settings-ensemblr-default-title = Opción predeterminada para todas las tareas

# Ensemblr Bridge pane, heading of the section that picks the Task that takes Ensemblr's agents' messages.
settings-ensemblr-messages = Mensajes

# Defaults pane, shown when reading the defaults failed, before the reason.
settings-defaults-waiting-failed = No se pudieron leer las opciones predeterminadas

# Defaults pane, shown while the defaults load.
settings-defaults-waiting-loading = Leyendo las opciones predeterminadas…

# Defaults pane, the Harness row's description.
settings-defaults-harness-line = Agente con el que empieza una tarea nueva. Puedes cambiarlo hasta enviar el primer mensaje.

# Defaults pane, under the model section's heading.
settings-defaults-model-line = Modelo y nivel de razonamiento que usa una tarea nueva de Claude Code. Las tareas de otros agentes usan sus propias opciones predeterminadas. Si el modelo no ofrece el nivel elegido, usa el más cercano.

# Defaults pane, heading of the Access level section.
settings-defaults-access-title = Nivel de acceso

# Defaults pane, under the Access level heading.
settings-defaults-access-line = A qué puede acceder una tarea nueva.

# Defaults pane, heading of the Approval mode section.
settings-defaults-approval-title = Modo de aprobación

# Defaults pane, under the Approval mode heading. Ask, Auto and Never ask are the mode names.
settings-defaults-approval-line = Determina si una tarea nueva pide permiso antes de actuar. Con «Preguntar» y «Automático», lo que queda fuera del nivel de acceso requiere permiso. Con «No preguntar nunca», se rechaza.

# Defaults pane, heading of the Grants section.
settings-defaults-grants-title = Autorizaciones

# Defaults pane, under the Grants heading.
settings-defaults-grants-line = A qué puede acceder una tarea nueva más allá de su nivel de acceso.

# Defaults pane, the Model row's description when the chosen model has none.
settings-defaults-model-fallback = Modelo con el que empieza una tarea nueva.

# Defaults pane, label of the Model row.
settings-defaults-model = Modelo

# Defaults pane, title of the section on the Subagents a Task's agent starts.
settings-defaults-agents-title = Subagentes

# Defaults pane, under that title.
settings-defaults-agents-line = Agentes que inicia el agente de una tarea para repartir el trabajo. Un cambio se aplica a todas las tareas de este equipo desde su siguiente turno.

# Defaults pane, label of the switch that lets a Task's agent start Subagents on other agents than its own, such as Codex from Claude Code.
settings-defaults-cross-harness = Orquestación entre ejecutores

# Defaults pane, that switch's description.
settings-defaults-cross-harness-line = El agente de una tarea puede iniciar subagentes en cualquier agente instalado aquí. Si está desactivado, solo puede iniciarlos en el suyo.

# Defaults pane, label of the switch for the Subagents an agent has itself. `{ $harness }` is its name, such as Codex.
settings-defaults-native-subagents = Subagentes propios de { $harness }

# Defaults pane, that switch's description.
settings-defaults-native-subagents-line = { $harness } también puede iniciar subagentes con sus propias herramientas. Si está desactivado, solo los inicia a través de Concierge.

# Defaults pane, label of the row for Muse Code's Contributor mode, a setting of Muse Code's own.
settings-defaults-contributor = Modo Contributor

# Defaults pane, the Contributor mode row's description.
settings-defaults-contributor-line = Con una suscripción a Muse, Meta puede entrenar sus modelos con tus prompts, tu código y las respuestas. A cambio, obtienes más uso.

# Defaults pane, Contributor mode: the choice that follows Muse Code's own setting.
settings-defaults-contributor-as-in-muse = Como esté en Muse Code

# Under that choice in the menu. /settings is a command in Muse Code; keep it.
settings-defaults-contributor-as-in-muse-line = Sigue lo que indique /settings en el propio Muse.

# Defaults pane, Contributor mode: the choice that turns it off for every Muse Code Task.
settings-defaults-contributor-off = Desactivado

# Under that choice in the menu.
settings-defaults-contributor-off-line = Meta no entrena con lo que envían tus tareas. Se aplica la próxima vez que se inicie una tarea.

# Defaults pane, heading of the model and thinking level section.
settings-defaults-model-title = Modelo y nivel de razonamiento

# Defaults pane, label of the Harness row.
settings-defaults-harness = Ejecutor

# Defaults pane, label of the Thinking level row.
settings-defaults-thinking = Nivel de razonamiento

# Defaults pane, label of the switch that makes a Task's last level or mode the default.
settings-defaults-follow = Usar mi última elección

# Hotkeys pane, the recorder's button text while it waits for the new keys; keep it short, it sits in a button.
settings-hotkeys-recording = Pulsa el nuevo atajo · Esc cancela

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Linux keyboards.
settings-hotkeys-needs-modifier-linux = Mantén pulsada Ctrl, Alt o Super junto con la tecla, o usa una tecla de función.

# Hotkeys pane, shown when a recorded key can't be a shortcut, on Mac keyboards.
settings-hotkeys-needs-modifier-mac = Mantén pulsada Control, Option o Command junto con la tecla, o usa una tecla de función.

# Hotkeys pane, what an unbound global shortcut shows; keep it short.
settings-hotkeys-not-set = Sin asignar

# Hotkeys pane, under a global shortcut whose keys change only in the desktop's settings.
settings-hotkeys-change-in-desktop = Cámbialo en la configuración de teclado del escritorio.

# Hotkeys pane, macOS: under a global shortcut that couldn't be registered.
settings-hotkeys-keys-taken = Otra aplicación ya usa estas teclas. Puedes seguir abriendo el panel rápido desde el icono de la barra de menús.

# Hotkeys pane, macOS: under a shortcut other than the Quick panel's that couldn't be registered.
settings-hotkeys-keys-taken-other = Otra aplicación ya usa estas teclas.

# Hotkeys pane, heading of the global shortcuts section.
settings-hotkeys-global-title = Atajos globales

# Hotkeys pane, under the global shortcuts heading.
settings-hotkeys-global-line = El escritorio administra estos atajos. Funcionan desde cualquier aplicación mientras Concierge esté en ejecución.

# Hotkeys pane, macOS: under the global shortcuts heading.
settings-hotkeys-global-line-mac = Concierge define estos atajos. Funcionan desde cualquier aplicación mientras esté en ejecución.

# Hotkeys pane, heading of the section that picks the key that sends a message.
settings-hotkeys-send-title = Enviar mensajes con

# Hotkeys pane, under the Send messages with heading.
settings-hotkeys-send-line = En la ventana principal y en el panel rápido.

# Hotkeys pane, button that resets every in-app shortcut.
settings-hotkeys-reset-all = Restablecer todos los atajos

# Hotkeys pane, heading of the in-app shortcuts section.
settings-hotkeys-in-app-title = Atajos de la aplicación

# Hotkeys pane, under the in-app shortcuts heading.
settings-hotkeys-in-app-line = Haz clic en un atajo, o pulsa Enter sobre él, y luego pulsa las teclas nuevas.

# Hotkeys pane, tooltip of a shortcut's keys button. { $command } is the command's name.
settings-hotkeys-change-for = Cambiar el atajo de { $command }

# Hotkeys pane, tooltip of the button that resets one shortcut. { $keys } are its default keys.
settings-hotkeys-back-to = Volver a { $keys }

# Hotkeys pane, shown while the global shortcuts are being set up.
settings-hotkeys-setting-up = Configurando…

# Hotkeys pane, button that opens the desktop's shortcut settings; keep it short.
settings-hotkeys-change = Cambiar…

# Hotkeys pane, warning when the desktop's shortcut settings couldn't be opened. { $failure } is the reason.
settings-hotkeys-settings-failed = No se pudo abrir la configuración de atajos del escritorio. ({ $failure })

# Hotkeys pane, the value of a global shortcut that is turned off; keep it short.
settings-hotkeys-off = Desactivado

# Hotkeys pane, under a turned-off global shortcut. { $switch } is an environment variable name.
settings-hotkeys-turned-off = Desactivado por { $switch }.

# Hotkeys pane, above the command to bind by hand.
settings-hotkeys-bind-by-hand = Asigna este comando a una tecla en la configuración del escritorio:

# Network pane, button that adds a refused host to the allowed hosts; keep it short.
settings-network-add = Agregar

# Network pane, button that hides the refused hosts; keep it short.
settings-network-dismiss = Descartar aviso

# Network pane, heading of the section that lists hosts a Task's proxy refused.
settings-network-refused-title = Acceso denegado a una tarea

# Network pane, shown in an empty host list the user can add to.
settings-network-none-yet = Todavía no hay ninguno.

# Network pane, shown in an empty host list the user can't change.
settings-network-none = Ninguno.

# Network pane, heading of the section with the hosts the user allows.
settings-network-your-hosts-title = Tus servidores

# Network pane, heading of the section with the hosts each Connector may reach.
settings-network-connectors-title = Conectores

# Network pane, row label for the hosts every level may reach.
settings-network-every-level = Todos los niveles

# Network pane, row label for the hosts Folder access adds.
settings-network-folder-access-adds = «Acceso a carpetas» agrega

# Network pane, heading of the section with the hosts that are always allowed.
settings-network-built-in-title = Integrados

# Network pane, row label for the path of the settings file.
settings-network-file = Archivo

# Network pane, row label for the path a settings file link points to.
settings-network-links-to = Apunta a

# Network pane, button that opens the settings file; keep it short.
settings-network-open-settings-file = Abrir archivo de configuración

# Network pane, note under the lists. { $path } is where the list is kept; the backticks show it in the code font.
settings-network-kept-in = Concierge guarda esta lista en `{ $path }`.

# Network pane, button that reads the network settings again; keep it short.
settings-network-try-again = Reintentar

# Network pane, shown when the settings couldn't be read. { $failure } is the reason.
settings-network-load-failed = No se pudo leer la configuración de red. Inténtalo de nuevo. ({ $failure })

# Network pane, shown while the network settings load.
settings-network-loading = Leyendo la configuración de red…

# Network pane, tooltip of the button that takes a host out of a list.
settings-network-remove = Quitar

# Network pane, label before the paths a Connector may read; keep it short, it has a fixed width.
settings-network-reads = Lecturas

# Network pane, label before the paths a Connector may write; keep it short, it has a fixed width.
settings-network-writes = Escrituras

# Network pane, Pictures section, the switch row's description.
settings-network-pictures-load-line = Muestra las imágenes enlazadas en las respuestas. Concierge descarga cada imagen una vez mediante una conexión segura y sin cookies. La guarda con su tarea. Si desactivas esta opción, cada imagen se carga solo cuando eliges «Cargar imagen».

# Network pane, Pictures section, under its heading.
settings-network-pictures-line = Las imágenes de las respuestas provienen de tus carpetas, de los archivos de una tarea y de la web.

# Network pane, Pictures section, label of the switch row.
settings-network-pictures-load = Cargar imágenes de la web

# Network pane, heading of the Pictures section.
settings-network-pictures-title = Imágenes

# Skills pane, shown when listing the Skills failed, before the reason.
settings-skills-waiting-failed = No se pudieron enumerar las habilidades

# Skills pane, shown while the Skills load.
settings-skills-waiting-loading = Leyendo las habilidades…

# Skills pane, button that starts a new Skill; keep it short.
settings-skills-new = Nueva habilidad

# Skills pane, heading of the section with the Skills every agent gets.
settings-skills-concierge-title = Habilidades de Concierge

# Skills pane, heading of the section with the skills each installed agent keeps itself.
settings-skills-harnesses-title = Habilidades propias de cada agente

# Skills pane, button that hides a refusal message; keep it short.
settings-skills-dismiss = Descartar aviso

# Skills pane, under a Skill's description when the Machine has several Accounts. { $account } is the Account's name.
settings-skills-in-account = En { $account }

# Skills pane, tooltip of the button that moves a Skill to another Account.
settings-skills-move = Mover a otra cuenta…

# Skills pane, tooltip of the button that edits a Skill.
settings-skills-edit = Editar

# Skills pane, tooltip of the button that deletes a Skill. The dots mean a question follows.
settings-skills-delete = Eliminar…

# Skills pane, the editor's line under its title. name: and description: are the SKILL.md front matter keys, which stay as they are.
settings-skills-editor-line = El contenido completo de SKILL.md. En el encabezado de metadatos, name: indica el nombre de la habilidad y description: indica cuándo debe usarla un agente.

# Skills pane, the editor's label before the Account picker.
settings-skills-account = Cuenta

# Skills pane, editor button that saves the Skill; keep it short.
settings-skills-save = Guardar

# Skills pane, editor button that closes the editor without saving; keep it short.
settings-skills-cancel = Cancelar

# Skills pane, the confirm button of the dialog that deletes a Skill; keep it short.
settings-skills-delete-confirm = Eliminar

# Storage pane, shown when measuring failed, before the reason.
settings-storage-waiting-failed = No se pudo calcular cuánto espacio ocupa Concierge en el disco

# Storage pane, shown while the daemon measures.
settings-storage-waiting-loading = Calculando cuánto espacio ocupa Concierge en el disco…

# Storage pane, label of the measure-again button while it measures; keep it short.
settings-storage-measuring = Calculando…

# Storage pane, label of the button that measures again; keep it short.
settings-storage-refresh = Actualizar

# Storage pane, button that hides the notices after a move to the trash; keep it short.
settings-storage-dismiss = Descartar aviso

# Storage pane, warning heading over the files the daemon kept. { $what } is a count with its noun, such as "2 files".
settings-storage-stayed = Elementos que no se movieron ({ $what }):

# Storage pane, the cleanup row's description when no deleted Task has files left.
settings-storage-nothing-to-clean = No hay nada para limpiar.

# Storage pane, button that opens the question about cleaning up deleted Tasks; keep it short.
settings-storage-clean-up = Limpiar…

# Storage pane, label of the cleanup row.
settings-storage-deleted-files = Archivos de tareas eliminadas

# Storage pane, heading of the cleanup section.
settings-storage-cleanup-title = Limpiar tareas eliminadas

# Storage pane, button that opens the question about removing every orphan; keep it short.
settings-storage-remove-all = Quitar todo…

# Storage pane, title of the question about removing every orphan.
settings-storage-remove-orphans-title = ¿Quitar todos los archivos huérfanos?

# Storage pane, heading of the orphans section.
settings-storage-orphans-title = Archivos huérfanos

# Storage pane, heading of the speech model section.
settings-storage-speech-title = Modelos de voz

# Storage pane, title of the question about cleaning up deleted Tasks.
settings-storage-cleanup-question = ¿Limpiar las tareas eliminadas?

# Storage pane, tooltip of the button that opens a file or folder.
settings-storage-open = Abrir

# Storage pane, tooltip of the button that shows a file or folder in the file manager.
settings-storage-show = Mostrar en el administrador de archivos

# Storage pane, tooltip of the button that moves a file or folder to the trash.
settings-storage-move-to-trash = Mover a la papelera

# Storage pane, title of the question before moving one file or folder to the trash. { $name } is its name.
settings-storage-move-question = ¿Mover «{ $name }» a la papelera?

# Storage pane, button that opens the question about deleting the picked Tasks; keep it short.
settings-storage-delete = Eliminar…

# Storage pane, heading of the totals section.
settings-storage-on-disk = En disco

# Storage pane, small text after the total size, as in "1.2 GB in total".
settings-storage-in-total = en total

# Storage pane, the confirm button of the question about moving files to the trash; keep it short.
settings-storage-confirm-trash = Mover a la papelera

# Storage pane, the confirm button of the question about deleting the picked Tasks; keep it short.
settings-storage-confirm-delete = Eliminar

# Storage pane, beside a Task in the delete question when the Task is already deleted.
settings-storage-deleted-already = Ya eliminada

# Storage pane, under the list in the trash questions. { $summary } is a count and a size, such as "3 items, 2.1 MB".
# Same as English.
settings-storage-total = Total: { $summary }

# Storage pane, shown in the Tasks list when the filters match no Task.
settings-storage-no-match = No hay tareas que coincidan.

# Storage pane, shown in the Tasks list when the Tasks that remain keep no files.
settings-storage-no-files = Ninguna tarea guarda datos en el disco.

# Storage pane, shown in the Tasks list when there are no Tasks.
settings-storage-no-tasks = Todavía no hay tareas.

# Storage pane, heading of the Tasks section.
settings-storage-tasks-title = Tareas

# Storage pane, label before the sort buttons.
settings-storage-sort-by = Ordenar por

# Storage pane, button on a deleted Task that removes it from the Sync server.
settings-storage-remove-from-server = Quitar del servidor

# Storage pane, the confirm button of the question about removing a Task from the Sync server; keep it short.
settings-storage-remove = Quitar

# Storage pane, small mark beside a deleted Task's title; keep it short.
settings-storage-deleted = Eliminadas

# Storage pane, shown under an open Task that keeps no files.
settings-storage-nothing-on-disk = No hay datos en el disco.

# Settings, the line under the Ensemblr Bridge page's title.
settings-view-ensemblr-intro = Permite que estas tareas inicien y dirijan agentes en Ensemblr y que esos agentes les respondan.

# Settings, tooltip of the Back button in the narrow header. (Esc) is the key that does the same.
settings-view-back-tip = Volver (Esc)

# Settings, the word before the section's name in the narrow header; keep it short.
settings-view-title = Configuración

# Settings, the Back button at the top of the section list; keep it short.
settings-view-back = Volver

## Settings, General pane: the Language section (ADR 0212).

# General pane, heading of the Language section.
settings-language-title = Idioma

# General pane, the label of the row that picks the language.
settings-language-row = Idioma

# General pane, the line under the Language row's label.
settings-language-description = Idioma de la interfaz de Concierge.

# General pane, first choice of the language picker: follow the computer's language. Other choices are language names in their own language and are not translated.
settings-language-system = Usar el idioma del sistema

# General pane, heading of the dictation section.
settings-dictation-title = Dictado

# General pane, label of the row that picks the speech model dictation uses.
settings-dictation-model = Modelo de voz
