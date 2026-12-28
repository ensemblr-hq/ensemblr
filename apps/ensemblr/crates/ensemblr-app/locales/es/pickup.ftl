## Issue pickup in Repository → Scripts (ADR 0275): its rows, its Add and Edit dialog, the ready marker's menu and a run's record. Tracker names, branches, Workspace names, spans and file names stay as written.

# The section's title.
pickup-title = Recogida de incidencias
# What the section is for.
pickup-intro = Inicia agentes para las incidencias que estén listas.
pickup-empty = Este proyecto no recoge incidencias.
pickup-loading = Leyendo las recogidas…
# Button that opens the dialog for a new pickup.
pickup-add = Añadir recogida
pickup-edit = Editar
# Menu item of a row.
pickup-remove = Eliminar…
# Menu item on a pickup the Workspace removes: puts the block back.
pickup-keep = Conservar
# Button that opens the menu of statuses and labels.
pickup-choose = Elegir
# Tooltip of a row's ⋯ button.
pickup-more = Más
# A refused write: somebody else changed settings.toml meanwhile.
pickup-file-changed = El archivo cambió desde que se leyó, así que no se guardó nada. Repite el cambio.
pickup-file-unwritable = No se ha guardado nada. Al escribirlo se perdería algo de settings.toml, así que haz el cambio en el archivo.

# The card of teams and projects whose issues are picked up.
pickup-scope-title = Incidencias de
pickup-scope-linear-teams = Equipos de Linear
pickup-scope-linear-teams-hint = También determina qué incidencias de Linear muestra aquí el trabajo pendiente.
pickup-scope-linear-teams-all = Todos los equipos de estos proyectos
pickup-scope-linear-projects = Proyectos de Linear
pickup-scope-linear-projects-all = Todos los proyectos de estos equipos
pickup-scope-kaneo-projects = Proyectos de Kaneo
# A list of teams or projects with nothing in it. $tracker is Linear or Kaneo.
pickup-scope-none = Ninguno: no se recogen incidencias de { $tracker }
pickup-scope-add-team = Añadir equipo
pickup-scope-add-linear-project = Añadir proyecto de Linear
pickup-scope-add-kaneo-project = Añadir proyecto de Kaneo
# Tooltip of a chip's × button. $name is the team or project.
pickup-scope-remove-tip = Eliminar { $name }
# Under a list that the Workspace changes. $entries is the list on the base branch.
pickup-scope-merged = En la rama base: { $entries }
pickup-scope-merged-none = En la rama base: ninguno
# Under a list of the file that isn't used, because the user picked links for the tracker in Repository → Issues. $tracker is Linear or Kaneo.
pickup-scope-picked = No se usa: en su lugar cuenta lo elegido para { $tracker } en { settings-pane-issues }.
pickup-scope-from-app = Elegido en { settings-pane-issues }.
# Tooltip of a chip no connected account knows.
pickup-scope-unknown = Ninguna cuenta conectada tiene este elemento.
pickup-scope-repository = Repositorio

# Before the ready status or label of a row, which follows it.
pickup-row-marked = Incidencias marcadas
# $active is how many picked-up Sessions are at work, $limit how many are allowed.
pickup-row-at-work = { $active } de { $limit } en curso
# $limit is the most Sessions at once, 1 to 10.
pickup-row-at-most = Como máximo { $limit } a la vez
pickup-row-batched = Una sesión para todas las incidencias listas
pickup-row-unbatched = Una sesión por incidencia
# $ago is a span such as 4m. $started and $left are counts of issues.
pickup-row-latest = Última vez hace { $ago }: { $started } iniciadas, { $left } omitidas
# $ago is a span such as 4m.
pickup-row-latest-none = Última vez hace { $ago }: ninguna incidencia estaba lista
pickup-row-latest-checked = Última vez hace { $ago }: se comprobó si se puede archivar
pickup-row-changed = Su estado o prompt cambió desde que la activaste. Revísala y actívala de nuevo.
# Under a pickup that is off because what is picked under Repository → Issues is no longer what it was when the user turned it on.
pickup-row-links-changed = Lo elegido en { settings-pane-issues } cambió desde que la activaste. Revísalo y actívala de nuevo.
pickup-repository-changed = Cuando la activaste, las incidencias venían de { $approved }. Ahora vienen de { $now }. Actívala de nuevo para usarlo.
pickup-repository-gone = Cuando la activaste, las incidencias venían de { $approved }. Ahora no se lee ningún repositorio. Actívala de nuevo.
pickup-repository-new = Cuando la activaste no se leía ningún repositorio. Ahora las incidencias vienen de { $now }. Actívala de nuevo para usarlo.
pickup-row-not-merged = Sin fusionar
# Over the keys the Workspace changes. $branch is the Workspace's branch.
pickup-row-after-merge = Tras fusionar { $branch }:
# A pickup the Workspace removes. $branch is its branch.
pickup-row-removed = { $branch } la elimina. Sigue ejecutándose hasta que se fusione.
# Tooltip of the switch of a pickup that isn't merged.
pickup-row-switch-not-merged = Fusiona primero: solo se ejecuta lo que está en la rama base.

pickup-skip-linear = No se recogen incidencias de Linear: indica al menos un equipo o un proyecto.
pickup-skip-kaneo = No se recogen incidencias de Kaneo: indica al menos un proyecto.
# $tracker is Linear or Kaneo. The pick made in Repository → Issues is damaged on that Machine.
pickup-skip-links-unreadable = No se recogen incidencias de { $tracker }: no se puede leer lo elegido en { settings-pane-issues }.
# $key is a Linear team's key.
pickup-skip-team-ambiguous = { $key } identifica equipos en varias organizaciones de Linear, así que se omite. Elige el equipo de la lista para indicar el correcto.
# $key is a Kaneo project's key.
pickup-skip-project-ambiguous = { $key } identifica proyectos en varias organizaciones de Kaneo, así que se omite. Elige el proyecto de la lista para indicar el correcto.
pickup-forge-unknown = No se pudo identificar la forja del repositorio. Si solo usas Linear o Kaneo, define git.forge = "none".
pickup-skip-unknown-link = Ninguna cuenta de { $tracker } conectada tiene { $name }, así que no se recoge ninguna incidencia de ahí.
pickup-skip-unknown-marker = No hay ninguna etiqueta ni ningún estado abierto llamado { $marker } ({ $trackers }), así que no hay incidencias listas.

pickup-form-add-title = Añadir recogida de incidencias
# $name is the pickup.
pickup-form-edit-title = Editar { $name }
pickup-form-name = Nombre
pickup-form-status = Estado de disponibilidad
pickup-form-label = Etiqueta de disponibilidad
pickup-form-status-or-label = Estado o etiqueta de disponibilidad
# Same as English.
pickup-form-prompt = Prompt
pickup-form-prompt-hint = El enlace de la incidencia se añade después.
# Field label: how often it looks for issues.
pickup-form-every = Cada
# Field label: the most Sessions at once.
pickup-form-at-most = Como máximo
# After the At most field.
pickup-form-at-most-unit = incidencias a la vez
pickup-form-at-most-unit-batched = sesiones a la vez
pickup-form-batch = Tomar juntas las incidencias listas
pickup-form-batch-help = Una sola sesión toma todas las incidencias listas, hasta { $count } a la vez.
# $workspace is the Workspace whose settings.toml is written.
pickup-form-saved-in = Se guarda en { $workspace }. Se aplica al fusionar esa rama.
pickup-form-turns-off = Se desactiva al fusionar, hasta que la actives de nuevo.
pickup-form-stale = El archivo cambió desde que abriste este diálogo. Ciérralo y vuelve a abrirlo.
pickup-form-add = Añadir
pickup-form-save = Guardar
pickup-form-saving = Guardando…

pickup-problem-name = Usa letras, dígitos y guiones, hasta 64 caracteres.
pickup-problem-name-taken = Otra automatización tiene este nombre.
pickup-problem-marker = Escribe el estado o la etiqueta.
pickup-problem-prompt = Escribe un prompt.
pickup-problem-goal = El prompt no puede ser un comando /goal. Solo tú puedes fijar un objetivo.
pickup-problem-every = Escribe un número entero y s, m o h, como 15m.
pickup-problem-every-short = El intervalo mínimo es 1m.
pickup-problem-at-most = Escribe un número del 1 al 10.

# A group of the ready marker's menu. $forge is GitHub or GitLab.
pickup-choices-labels = Etiquetas de { $forge }
pickup-choices-reading = Leyendo los estados…
pickup-choices-reading-labels = Leyendo las etiquetas…
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-choices-failed = Ahora no se puede leer { $tracker }. Puedes escribir el nombre igualmente.
pickup-choices-no-team = Indica primero un equipo de Linear.
pickup-choices-no-project = Indica primero un proyecto.
# $tracker is Linear or Kaneo. Every link was removed under Repository → Issues, which counts instead of the file.
pickup-choices-none-picked = No se recogen incidencias de { $tracker }: no hay nada elegido en { settings-pane-issues }.
pickup-choices-no-status = { $tracker } no tiene ningún estado abierto con este nombre.
pickup-choices-no-label = { $tracker } no tiene ninguna etiqueta con este nombre.
# $teams is a list of team or project keys.
pickup-choices-partly = No está en todos los equipos de Linear: falta en { $teams }.
pickup-choices-partly-projects = No está en todos los proyectos: falta en { $projects }.

pickup-remove-title = ¿Eliminar { $name }?
# $workspace is the Workspace whose settings.toml is written.
pickup-remove-body = Se elimina del settings.toml de { $workspace }. La recogida sigue ejecutándose hasta que se fusione esa rama.
pickup-remove-body-unmerged = Se elimina del settings.toml de { $workspace }.
pickup-remove-ok = Eliminar

pickup-run-show = Ver ejecución
# $name is the pickup.
pickup-run-title = Última ejecución de { $name }
pickup-run-started = Iniciadas
pickup-run-left-out = Omitidas
# A reason issues were left out; their identifiers follow it.
pickup-run-taken = Ya tiene un espacio de trabajo
pickup-run-over-limit = Supera el límite
# $reason says why.
pickup-run-not-created = No se creó su espacio de trabajo: { $reason }
pickup-run-interrupted = Se detuvo antes de iniciarse
# After the first identifiers of a long list.
pickup-run-more = y { $count } más
pickup-run-more-left-out = { $count ->
        [one] Se omitió { $count } incidencia más.
        [many] Se omitieron { $count } incidencias más.
       *[other] Se omitieron { $count } incidencias más.
    }
pickup-run-none-ready = Ninguna incidencia estaba lista.
pickup-run-archive-check = Se comprobó si los espacios de trabajo terminados se pueden archivar. Las incidencias nuevas esperan al intervalo.
pickup-run-looking = Buscando incidencias listas…
# After an issue whose agent never started. $reason says why.
pickup-run-not-started = Su agente no se inició: { $reason }
pickup-run-starting = Iniciando su agente…
# Where an issue's Workspace name would be once it is gone.
pickup-run-gone = Espacio de trabajo eliminado
pickup-run-archived = { $workspace } (archivado)
pickup-run-not-connected = No se ha iniciado sesión en { $tracker } allí.
pickup-run-truncated = { $tracker } tiene más incidencias de las que lee una ejecución.
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-run-unread = No se pudo leer { $tracker }.
# $tool is gh or glab.
pickup-run-unread-missing = No se pudo leer { $tracker }: { $tool } no está instalado.
pickup-run-unread-signed-out = No se pudo leer { $tracker }: no se ha iniciado sesión en { $tool }.
pickup-run-unread-limited = No se pudo leer { $tracker }: está limitando las solicitudes.