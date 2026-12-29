## Connectors: Settings' section, the Task's popover, a Project's and an Automation's list, and the Ensemblr Bridge.

# Settings' Connectors section, the line under its title.
connectors-intro = Los conectores les dan herramientas a las tareas. Un conector permitido funciona con cualquier nivel de acceso.

# Settings, under the defaults' title: what the three settings do.
connectors-defaults-line = Conectores de cada tarea, salvo que la tarea, su proyecto o su automatización indiquen otra configuración.

# Settings, before any Claude Code session has reported its servers.
connectors-empty = Tus conectores aparecen aquí cuando una tarea se inicia y su agente los enumera.

# Settings, on a computer without Claude Code.
connectors-no-claude-code = Los conectores propios de Claude Code y los de claude.ai están desactivados aquí porque Claude Code no está instalado en este equipo. Instálalo para usarlos.

# Under a Program on this computer that isn't Off.
connectors-program-warning = Se ejecuta en este equipo con tus permisos. Las tareas pueden usarlo para acceder a tus archivos con cualquier nivel de acceso.

# Under a Connector that needs signing in. The command stays as it is.
connectors-sign-in = Inicia sesión con `/mcp` en Claude Code.

# Under a Codex app that needs signing in. The command stays as it is.
connectors-codex-sign-in = Inicia sesión en Codex con `codex login`.

# Shown when Concierge's background service is older than the app.
connectors-unsupported = El servicio de Concierge en segundo plano es anterior a esta versión de la aplicación. Reinícialo para ver aquí tus conectores.

# The row for every Connector a scope doesn't name.
connectors-others = Otros conectores

# The Task's Connectors popover, under the list. $agent is Claude Code or Codex.
connectors-task-note = Abrir más los conectores espera a que termine el turno; cualquier otro cambio detiene a { $agent } en esta tarea al instante. Tu próximo mensaje lo reinicia.

# The Automation editor's Connectors section.
connectors-automation-line = Conectores de cada ejecución. Desactiva «Otros conectores» para limitar la ejecución a los que necesita.

# A Project's Connectors list, under its title.
connectors-project-line = Conectores de cada tarea de este proyecto, salvo que la propia tarea indique otra configuración. Los cambios se aplican la próxima vez que se inicia el agente de cada tarea.

# Tooltip on the Allowed choice.
connectors-hint-allowed = El agente lo usa según el modo de aprobación de la tarea

# Tooltip on the Ask first choice.
connectors-hint-ask-first = Pide permiso en cada llamada, incluso en modo automático

# Tooltip on the Off choice.
connectors-hint-off = El agente no tiene acceso al conector

# Where a Connector comes from, quiet text on its row. $plugin is the plugin's name.
connectors-origin-plugin = Complemento de { $plugin }

# Under a Connector that didn't start.
connectors-couldnt-connect = No se pudo conectar. Concierge volverá a intentarlo en la próxima tarea.

# A Connector's status, next to a dot.
connectors-status-connected = Conectado

# A Connector's status, next to a dot.
connectors-status-needs-sign-in = Requiere iniciar sesión

# A Connector's status, next to a dot.
connectors-status-didnt-start = No se inició

# A Connector's status, next to a dot.
connectors-status-starting = Iniciando

# A Connector's status when the Codex app turned it off.
connectors-status-off-in-codex = Desactivado en Codex

# A Connector's status when Claude Code turned it off.
connectors-status-off-in-claude-code = Desactivado en Claude Code

# How many tools a Connector offers, on its row. $count is a number.
connectors-tools = { $count ->
    [0] Sin herramientas
    [one] 1 herramienta
   *[other] { $count } herramientas
}

# Where a Program runs, on its row. $location is a command, shown in code.
connectors-location-runs = Ejecuta `{ $location }`

# Where an online service or app is, on its row. $location is a URL, shown in code.
connectors-location-at = En `{ $location }`

# Tag on a tool that only reads.
connectors-hint-read-only = Solo lectura

# Tag on a tool that can delete things.
connectors-hint-can-delete = Puede eliminar

# How many Connectors a Task gets, in the Task's header button. $count is a number.
connectors-count = { $count ->
    [0] Sin conectores
    [one] 1 conector
   *[other] { $count } conectores
}

# The first choice of a Connector's setting picker.
connectors-default = Predeterminado

# A Connector's picker button while it follows the default. $setting is Allowed, Ask first or Off.
connectors-default-shown = Predeterminado · { $setting }

# Under the Default choice. $setting is Allowed, Ask first or Off.
connectors-default-detail = Usar la opción predeterminada, ahora «{ $setting }»

# The Other Connectors row, under its title.
connectors-others-line = Todos los conectores que no se configuraron arriba y los que se agreguen más adelante.

# Other Connectors' first choice.
connectors-follow-default = Usar la opción predeterminada

# Under the first choice of Other Connectors.
connectors-follow-default-detail = Cada uno sigue la opción predeterminada, como si no existiera esta lista

# Under the Off choice of Other Connectors.
connectors-off-others-detail = Solo los conectores configurados arriba, sin incluir los que se agreguen después

# Title of a Project's Connectors dialog. $name is the Project's name.
connectors-project-title = Conectores para «{ $name }»

# Title of the Task header's Connectors popover.
connectors-task-title = Conectores para esta tarea

# Button in that popover; opens Settings. Keep it short.
connectors-defaults-button = Opciones predeterminadas…

# Tooltip on that button.
connectors-defaults-tip = Abrir la sección «Conectores» de la configuración

# Button that restarts Concierge's background service.
connectors-restart-service = Reiniciar el servicio

# Tooltip on that button.
connectors-restart-service-tip = Reinicia el servicio de Concierge en segundo plano cuando terminen las tareas en curso

## The Ensemblr Bridge Connector.

# The Bridge row, while it is Off.
connectors-ensemblr-off-unless = Desactivado hasta que lo actives.

# The Bridge row, while it isn't Off.
connectors-ensemblr-warning = Inicia y dirige agentes de Ensemblr en este equipo. Estos agentes se ejecutan sin aislamiento. Una tarea puede usar este conector para modificar tus repositorios con cualquier nivel de acceso.

# Label of the Bridge Task picker.
connectors-ensemblr-bridge-label = Enviar mensajes de Ensemblr a

# Under the picker while a Task takes the messages.
connectors-ensemblr-bridge-hint = Los mensajes de los agentes de Ensemblr van a la tarea que inició o dirigió por última vez el árbol de sesiones del agente. La tarea Bridge recibe solo el resto, cuando está libre, e inicia su próximo turno.

# Under the Bridge Task picker while that Task's Ensemblr Connector is Off.
connectors-ensemblr-bridge-off = El conector de Ensemblr está desactivado en esta tarea, así que no recibe mensajes. Hasta que lo actives, se convierten en notificaciones en Ensemblr.

# Above the Composer while Ensemblr waits for the user to confirm a write.
connectors-ensemblr-confirming = Ensemblr pide confirmación. Abre Ensemblr para responder.

# Under the picker while no Task takes the messages.
connectors-ensemblr-no-bridge-hint = Los mensajes de los agentes de Ensemblr van a la tarea que inició o dirigió por última vez el árbol de sesiones del agente. Sin tarea Bridge, un mensaje que nadie recibe se guarda en Ensemblr como notificación.

# The picker's choice of no Task.
connectors-ensemblr-none = Ninguna

# Under that choice.
connectors-ensemblr-none-detail = Desactiva solo la alternativa para los mensajes que ninguna tarea recibe

# The picker's button for a Task this computer doesn't list.
connectors-ensemblr-unknown-task = Una tarea que no aparece en la lista

# Starts the notice when a pick is refused.
connectors-ensemblr-bridge-refused = No se pudo cambiar el destino de los mensajes de Ensemblr

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-running = Ensemblr está en ejecución

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-running = Ensemblr no está en ejecución

# Status of the Ensemblr Bridge in Settings. $ensemblr and $concierge are version numbers.
connectors-ensemblr-version-mismatch = Las versiones de Ensemblr ({ $ensemblr }) y Concierge ({ $concierge }) deben coincidir. Actualiza ambas aplicaciones.

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-answering = Ensemblr no respondió

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-untrusted = Ensemblr está bloqueado por seguridad

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-running = En ejecución

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-not-running = No está en ejecución

## The composer's Ensemblr Bridge button and its menu.

# The menu's text under its title.
connectors-bridge-about = Claude puede iniciar y dirigir agentes de Ensemblr desde esta tarea solo en los proyectos de Ensemblr que vincules aquí.

# The menu's setting label.
connectors-bridge-setting-label = Para esta tarea

# The menu, while the Task links Projects and the Bridge is Off.
connectors-bridge-off-with-links = El puente de Ensemblr está desactivado para esta tarea, así que Claude aún no puede acceder a estos proyectos.

# The button's text beside the e: the first Project and how many more. $first is a name, $count a number.
# Same as English.
connectors-bridge-label-more = { $first } +{ $count }

# The button's text while the Bridge is Off. $label is a name, or a name and a count.
connectors-bridge-label-off = { $label } · Desactivado

# Tooltip on the button when the Task links nothing. $no_links is the sentence about linking a Project.
connectors-bridge-tip-no-links = Puente de Ensemblr. { $no_links }

# Tooltip while the Bridge is Off. $names lists Projects.
connectors-bridge-tip-off = El puente de Ensemblr está desactivado para esta tarea. Actívalo para acceder a { $names }.

connectors-bridge-tip-pending = Vinculada a { $names }.

# Tooltip while Ensemblr isn't running. $word says how Ensemblr is; $names lists Projects.
connectors-bridge-tip-not-running = { $word }. Esta tarea puede acceder a { $names } cuando se ejecute.

# Tooltip while every call asks first. $names lists Projects.
connectors-bridge-tip-ask-first = Claude puede trabajar en { $names } desde esta tarea a través de Ensemblr, pero antes te pide permiso.

# Tooltip while the Bridge is on. $names lists Projects.
connectors-bridge-tip-on = Claude puede trabajar en { $names } desde esta tarea a través de Ensemblr.

# Two or three Project names. $first is a comma-separated list, $last the final name.
connectors-bridge-names-few = { $first } y { $last }

# More than three Project names. $shown is a comma-separated list, $count the rest.
connectors-bridge-names-more = { $shown } y { $count } más

## Linking Ensemblr Projects to a Concierge Project or Task.

# Title of the Project screen's section.
connectors-links-section-title = Proyectos de Ensemblr

# Under that title.
connectors-links-project-line = Todas las tareas de este proyecto pueden acceder a estos proyectos de Ensemblr a través del puente de Ensemblr, además de los que cada tarea vincule por su cuenta.

# Tag on a linked Project this computer doesn't have.
connectors-links-not-here = No está en este equipo

# Tooltip on a Project linked by the Task's own Project.
connectors-links-from-project = Lo vinculó el proyecto de esta tarea. Cámbialo allí.

# Quiet tag on such a row. Keep it short.
connectors-links-from-project-note = Del proyecto

# What a Task's row both it and its Project link says after its name.
connectors-links-both-note = Tarea y proyecto

# Shown when nothing is linked.
connectors-links-no-links = Vincula un proyecto de Ensemblr para usarlo.

# Shown when Ensemblr has no Projects.
connectors-links-no-projects = Ensemblr aún no tiene proyectos.

# Shown while the list loads.
connectors-links-loading = Leyendo los proyectos de Ensemblr…

# Starts the notice when reading the list failed.
connectors-links-couldnt-read = No se pudieron leer los proyectos de Ensemblr

# Retry button after a failed read. Keep it short.
connectors-links-try-again = Reintentar

# The tip of the button that reads Ensemblr's Projects again, to find one added since.
connectors-links-refresh = Actualizar los proyectos de Ensemblr

# Starts the notice when a change was refused.
connectors-links-refused = No se pudieron cambiar los proyectos de Ensemblr vinculados

# Placeholder of the search field.
connectors-links-search = Vincular un proyecto de Ensemblr…

# Shown when a search finds nothing.
connectors-links-no-match = Ningún otro proyecto de Ensemblr coincide.

# Tooltip on a linked Project's remove button.
connectors-links-unlink = Desvincular

# Screen reader label of that button. $name is the Project's name.
connectors-links-unlink-named = Desvincular { $name }

# The tip of the remove button on such a row.
connectors-links-unlink-own = Quitar el vínculo de la tarea. El vínculo del proyecto se conservará.

# The accessible name of that button.
connectors-links-unlink-own-named = Quitar el vínculo de esta tarea con { $name }

# Under the offered Projects when more match. $count is a number.
connectors-links-more = { $count ->
    [one] 1 más. Escribe para encontrarlo.
   *[other] { $count } más. Escribe para encontrarlos.
}

# Why no new link can be picked while Ensemblr and Concierge versions differ. $word says how Ensemblr is.
connectors-links-unavailable-mismatch = { $word }. Luego podrás vincular otro de sus proyectos.

# Why no new link can be picked while Ensemblr is blocked. $word says how Ensemblr is.
connectors-links-unavailable-untrusted = { $word }. Consulta el motivo en la configuración.

# Why no new link can be picked while Ensemblr is closed or silent. $word says how Ensemblr is.
connectors-links-unavailable-open-it = { $word }. Ábrelo para vincular otro de sus proyectos.

# A Connector's kind: a service reached over the internet. Keep it short.
connectors-kind-online-service = Servicio en línea

# A Connector's kind: an app installed on this computer. Keep it short.
connectors-kind-app-on-this-computer = Aplicación en este equipo

# A Connector's kind: a program that runs on this computer. Keep it short.
connectors-kind-program-on-this-computer = Programa en este equipo
