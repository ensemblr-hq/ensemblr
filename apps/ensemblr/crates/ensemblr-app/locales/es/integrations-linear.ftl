## Linear's view, account and failure words.

# What `failure` says. Case: linear-client-id-missing.
integrations-linear-failure-linear-client-id-missing = Esta versión no tiene una aplicación de Linear configurada.
# What `failure` says. Case: linear-not-connected.
integrations-linear-failure-linear-not-connected = Conecta Linear para ver sus incidencias.
# What `failure` says. Case: linear-reconnect-required.
integrations-linear-failure-linear-reconnect-required = Vuelve a iniciar sesión en esta cuenta de Linear.
# What `failure` says. Case: linear-ambiguous-account.
integrations-linear-failure-linear-ambiguous-account = Varias organizaciones tienen esa incidencia. Elige una organización.
# What `failure` says.
integrations-linear-failure-linear-not-found = Linear no tiene ninguna incidencia { $issue }.
# What `failure` says. Case: linear-rate-limited.
integrations-linear-failure-linear-rate-limited = Linear está limitando las solicitudes. Vuelve a intentarlo en unos instantes.
# What `failure` says. Case: linear-permission-denied.
integrations-linear-failure-linear-permission-denied = Linear no permitió ese cambio.
# What `failure` says. Case: linear-unreachable.
integrations-linear-failure-linear-unreachable = No se pudo conectar con Linear.
# What `failure` says. Case: linear-sign-in-timed-out.
integrations-linear-failure-linear-sign-in-timed-out = Se agotó el tiempo para iniciar sesión en Linear.
# What `failure` says. Case: linear-sign-in-denied.
integrations-linear-failure-linear-sign-in-denied = Se denegó el inicio de sesión en Linear.
# What `failure` says. Case: linear-sign-in-canceled.
integrations-linear-failure-linear-sign-in-canceled = Se canceló el inicio de sesión en Linear.
# What `failure` says. Case: linear-sign-in-ports-busy.
integrations-linear-failure-linear-sign-in-ports-busy = No hay ningún puerto local libre para la respuesta del inicio de sesión en Linear.
# What `failure` says. Case: linear-asset-host-refused.
integrations-linear-failure-linear-asset-host-refused = La imagen no proviene del servidor de archivos de Linear.
# Why an organization's issues didn't load, as the clause after its name. Case: reconnect-required.
integrations-linear-why-reconnect-required = vuelve a iniciar sesión en Configuración
# Why an organization's issues didn't load, as the clause after its name. Case: rate-limited.
integrations-linear-why-rate-limited = Linear está limitando las solicitudes
# Why an organization's issues didn't load, as the clause after its name. Case: permission-denied.
integrations-linear-why-permission-denied = Linear rechazó el acceso
# Why an organization's issues didn't load, as the clause after its name. Case: unreachable.
integrations-linear-why-unreachable = no se pudo conectar con Linear
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
# Same as English.
integrations-linear-narrowed-account = { $organization } ({ $why })
# The strip over the list when some organizations' issues didn't load: what failed, for whom and why, and that the list is the last one read.
integrations-linear-narrowed = No se pudieron cargar nuevas incidencias de { $who }. Se muestran las incidencias cargadas antes.
# Loads the list again after some organizations failed.
integrations-linear-retry = Reintentar
# What `notice` says. Case: linear-narrowed.
integrations-linear-notice-linear-narrowed = No se pudieron cargar nuevas incidencias de todas las organizaciones. Se muestran las incidencias cargadas antes.
# What `notice` says. Case: linear-revoke-failed.
integrations-linear-notice-linear-revoke-failed = Se quitó la cuenta de este equipo, pero Linear no confirmó la revocación.
# What `notice` says. Case: linear-close-out-skipped.
integrations-linear-notice-linear-close-out-skipped = No se movió la incidencia vinculada porque su organización no está conectada en este equipo.
# Issues.
integrations-linear-issues = Incidencias
# Reset filters.
integrations-linear-reset-filters = Restablecer filtros
# Refresh's tooltip: what it reloads.
integrations-linear-refresh = Volver a cargar incidencias
# The search box's placeholder: what it searches.
integrations-linear-search = Buscar por título o número
# While Linear's search answers and the loaded issues hold no match.
integrations-linear-searching = Buscando incidencias…
# The empty search's way out.
integrations-linear-clear-search = Borrar búsqueda
# The list's words when `query` matches no issue.
integrations-linear-no-match = No hay incidencias que coincidan con «{ $query }».
# Connect.
integrations-linear-connect = Conectar Linear
# Disconnect.
integrations-linear-disconnect = Desconectar
# The question before a Linear organization is disconnected.
integrations-linear-disconnect-title = ¿Desconectar esta organización de Linear?
# What disconnecting removes.
integrations-linear-disconnect-body = Se eliminarán de este equipo el token y las incidencias en caché.
# Reconnect.
integrations-linear-reconnect = Volver a conectar
# The open issue's Edit, beside its title.
integrations-linear-edit-issue = Editar incidencia
# The open issue's way to its page on Linear, beside Edit.
integrations-linear-open-in-linear = Abrir en Linear
# Loading.
integrations-linear-loading = Cargando incidencias…
# Empty.
integrations-linear-empty = No hay incidencias que coincidan con estos filtros.
# Above the open issue when it replaces the list in a narrow window.
integrations-linear-back = Volver a incidencias
# Pick.
integrations-linear-pick = Elige una incidencia para ver sus detalles.
# Comments.
integrations-linear-comments = Comentarios
# Description.
integrations-linear-description = Descripción
# Priority.
integrations-linear-priority = Prioridad
# Accounts.
# Same as English.
integrations-linear-accounts = Linear
# Accounts line.
integrations-linear-accounts-line = Organizaciones conectadas. Elige en { settings-rows-repository } › { settings-pane-issues } qué incidencias pertenecen a cada repositorio.
# The connect row's name while no account is listed.
integrations-linear-not-connected = No hay ninguna cuenta de Linear conectada
# All organizations.
integrations-linear-all-organizations = Todas las organizaciones
# Organization.
# All teams.
integrations-linear-all-teams = Todos los equipos
# Team.
integrations-linear-team = Equipo
# Any assignee.
integrations-linear-any-assignee = Cualquier responsable
# Assigned to me.
integrations-linear-assigned-to-me = Asignadas a mí
# Unassigned.
integrations-linear-unassigned = Sin asignar
# State.
integrations-linear-state = Estado
# The state filter with none chosen.
integrations-linear-all-states = Todos los estados
# A workflow type's name, where Linear's own state name isn't known. Case: triage.
integrations-linear-state-triage = Por clasificar
# A workflow type's name, where Linear's own state name isn't known. Case: backlog.
integrations-linear-state-backlog = Pendientes
# A workflow type's name, where Linear's own state name isn't known. Case: unstarted.
integrations-linear-state-unstarted = Sin iniciar
# A workflow type's name, where Linear's own state name isn't known. Case: started.
integrations-linear-state-started = En curso
# A workflow type's name, where Linear's own state name isn't known. Case: completed.
integrations-linear-state-completed = Completada
# A workflow type's name, where Linear's own state name isn't known. Case: canceled.
integrations-linear-state-canceled = Cancelada
# A workflow type's name, where Linear's own state name isn't known. Case: open.
integrations-linear-state-open = Abierta
# Assignee.
integrations-linear-assignee = Responsable
# No states.
integrations-linear-no-states = No se conocen los estados
# Title.
integrations-linear-title = Título
# Writes the title and the description, then leaves editing.
integrations-linear-save = Guardar
# Leaves editing, dropping what wasn't saved.
integrations-linear-cancel = Cancelar
# The issue window's label. Case: window.
integrations-linear-scope-window = Recientes
# The issue window's label. Case: started.
integrations-linear-scope-started = En curso
# The issue window's label. Case: unstarted.
integrations-linear-scope-unstarted = Sin iniciar
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-urgent = Urgente
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-high = Alta
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-medium = Media
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-low = Baja
# Linear's name for priority `level`, 0 to 4.
integrations-linear-priority-no-priority = Sin prioridad
# An issue with no description.
integrations-linear-no-description = Sin descripción.
# No comments.
integrations-linear-no-comments = Aún no hay comentarios.
# An issue in no Linear project.
integrations-linear-no-project = Sin proyecto de Linear
# Why Connect Linear is off with no OAuth app.
integrations-linear-no-client-id = Esta versión no tiene una aplicación de Linear para iniciar sesión. Define el ID de cliente de tu aplicación OAuth de Linear en app.linear.clientId en config.json.
# The Connect button while the sign-in starts.
integrations-linear-starting = Iniciando…
# Why Connect Linear is off with no secret store.
integrations-linear-store-first = Elige primero arriba dónde guardar los secretos.
# An organization whose token lapsed.
integrations-linear-reconnect-required = Hace falta volver a conectar
# An account that signs in fine.
integrations-linear-connected = Conectado
# Stops a sign-in under way.
integrations-linear-cancel-sign-in = Cancelar inicio de sesión
# An organization's line: who is signed in, and its state.
integrations-linear-signed-in-as = Sesión iniciada como { $viewer } · { $state }
# An account row's line: who signed in, its state, and why Reconnect is off when it is.
integrations-linear-account-line-blocked = Sesión iniciada como { $viewer } · { $state }. { $why }
# The Settings row's title: Linear's Work on issue → Custom script opening an issue here.
integrations-linear-script-title = Trabajar en una incidencia desde Linear
# The row's words while Linear's coding tools file is read.
integrations-linear-script-checking = Leyendo el archivo de herramientas de programación de Linear…
# The row's words when Linear's file has no Work on issue command.
integrations-linear-script-missing = Configura Work on issue → Custom script de Linear para abrir una incidencia aquí, en un espacio de trabajo nuevo con la incidencia en un borrador.
# The row's words when Linear's file runs this install.
integrations-linear-script-ensemblr = Script instalado.
# The row's words when Linear's file runs an Ensemblr at another path.
integrations-linear-script-other-ensemblr = Custom script de Linear ejecuta un Ensemblr desde { $path }. Actualízalo para que ejecute este.
# The row's words when Linear's file runs another program's command.
integrations-linear-script-other = Custom script de Linear ejecuta { $path }. Reemplázalo para abrir las incidencias aquí.
# The row's words when Linear's file can't be read as JSON.
integrations-linear-script-unreadable = El archivo de herramientas de programación de Linear en { $path } no se puede leer como JSON, así que Ensemblr lo deja como está. Corrígelo o elimínalo y vuelve a abrir Ajustes.
# The note that Custom script is also a switch in Linear's settings.
integrations-linear-script-turn-on = Activa Custom script en los ajustes de Linear.
# The link to Linear's coding tools settings.
integrations-linear-script-open-linear = Abrir los ajustes de Linear
# The row's button when Linear's file has no entry.
integrations-linear-script-set-up = Configurar
# The row's button when the entry runs an Ensemblr at another path.
integrations-linear-script-update = Actualizar
# The row's button when the entry runs another command, and the confirmation's button.
integrations-linear-script-replace = Reemplazar
# The row's button while the file is written.
integrations-linear-script-working = Escribiendo…
# The question before another command is replaced.
integrations-linear-script-replace-title = ¿Reemplazar el custom script de Linear?
# What replacing copies first and what it keeps.
integrations-linear-script-replace-body = Custom script de Linear ejecuta { $path }. Ensemblr copia primero el archivo de Linear a coding-tools.json.bak y cambia solo el comando de Work on issue; el resto del archivo se queda igual.
# A toast: no connected organization has the issue Linear passed.
integrations-linear-script-refused-not-found = Ninguna organización de Linear conectada tiene { $identifier }.
# A toast: the issue is in more than one connected organization.
integrations-linear-script-refused-ambiguous = Más de una organización de Linear conectada tiene { $identifier }. En la vista de Incidencias, elige la organización de la incidencia y pulsa «{ integrations-linear-new-workspace }».
# A toast: no Project fits the issue.
integrations-linear-script-refused-no-project = Ningún proyecto encaja con { $identifier }. Elige en Linear una carpeta de un proyecto que admita la incidencia o añade su equipo o proyecto en Ajustes › { settings-rows-repository } › { settings-pane-issues }.
# A toast: several Projects fit the issue, named.
integrations-linear-script-refused-several-projects = { $identifier } encaja con varios proyectos: { $projects }. Elige en Linear una carpeta de uno de ellos.
# A toast: several Projects fit the issue.
integrations-linear-script-refused-several-projects-unnamed = { $identifier } encaja con varios proyectos. Elige en Linear una carpeta de uno de ellos.
# A toast: Linear's coding tools file can't be read and was left alone.
integrations-linear-script-refused-unreadable = Ensemblr no puede leer el archivo de herramientas de programación de Linear en { $path } y lo dejó como estaba.
# A toast: another program's command is in Linear's file and was left alone.
integrations-linear-script-refused-other-command = Custom script de Linear ejecuta { $path }, así que Ensemblr lo dejó como estaba. Reemplázalo desde Ajustes › Integraciones › Linear.

integrations-linear-open-integrations = Abrir integraciones
integrations-linear-new-workspace = Nuevo espacio de trabajo
# The Issues view's button when a live Workspace already holds the issue.
integrations-linear-open-workspace = Abrir espacio de trabajo
integrations-linear-apply-immediately = Los cambios se aplican de inmediato
integrations-linear-open-in-view = Abrir en la vista de Incidencias
integrations-linear-open-in-browser = Abrir en el navegador
integrations-linear-another-organization = Otra organización
integrations-linear-waiting-for-organization = Selecciona { $organization } en el navegador para volver a conectarla.
integrations-issues-view-refused-project = Selecciona un espacio de trabajo de un proyecto que admita { $identifier } y vuelve a intentarlo aquí. En Ajustes › { settings-rows-repository } › { settings-pane-issues } eliges qué incidencias admite un proyecto.
integrations-issues-view-refused-several-projects = { $identifier } encaja con varios proyectos: { $projects }. Selecciona un espacio de trabajo de uno de ellos y vuelve a intentarlo aquí.

integrations-linear-waiting = Esperando a la flota

integrations-linear-waiting-line = Linear ha rechazado este inicio de sesión y un equipo de tu flota que puede tener uno más reciente no ha respondido.

integrations-linear-connect-again = Volver a conectar

integrations-linear-why-waiting = está esperando a la flota

integrations-linear-disconnect-body-fleet = Se eliminarán el token y las incidencias en caché de todos los equipos de tu flota.
integrations-linear-state-closed = Cerrada
integrations-issues-all-repositories = Todos los repositorios
integrations-issues-all-containers = Todos los equipos y repositorios
integrations-issues-capped-one = { $repository } muestra sus 100 incidencias abiertas actualizadas más recientemente. La búsqueda encuentra las demás.
integrations-issues-capped-many = { $count ->
    [one] { $count } repositorio muestra solo sus 100 incidencias abiertas actualizadas más recientemente. La búsqueda encuentra las demás.
   *[other] { $count } repositorios muestran solo sus 100 incidencias abiertas actualizadas más recientemente. La búsqueda encuentra las demás.
}
integrations-issues-read-only = No puedes cambiar esta incidencia.
integrations-issues-picture = Imagen
integrations-issues-repositories = { $count ->
    [one] { $count } repositorio
   *[other] { $count } repositorios
}
integrations-issues-saving = Guardando…
integrations-issues-stale = Se perdió la conexión, así que esta incidencia no se puede cambiar hasta que se vuelva a leer. Lo que has escrito se conserva.
integrations-issues-replaced = Ahora hay otra incidencia en su dirección, así que esta no se puede abrir ni cambiar aquí.
integrations-issues-switched = Has cambiado de cuenta desde que abriste esta incidencia. Vuelve a la anterior para cambiarla, o ábrela de nuevo.
integrations-issues-switched-editing = Has cambiado de cuenta desde que abriste esta incidencia. Vuelve a la anterior para guardar el borrador, o pulsa Cancelar para empezar de nuevo.
integrations-issues-search-capped-one = { $repository } tiene más resultados de los que se muestran. Añade palabras para acotar la búsqueda.
integrations-issues-search-capped-many = { $count ->
    [one] { $count } repositorio tiene más resultados de los que se muestran. Añade palabras para acotar la búsqueda.
   *[other] { $count } repositorios tienen más resultados de los que se muestran. Añade palabras para acotar la búsqueda.
}
integrations-issues-conflict-title = Otra persona cambió el título. Tu borrador se conserva y, si vuelves a guardar, reemplaza el suyo.
integrations-issues-conflict-description = Otra persona cambió la descripción. Tu borrador se conserva y, si vuelves a guardar, reemplaza la suya.
integrations-issues-conflict-both = Otra persona cambió el título y la descripción. Tu borrador se conserva y, si vuelves a guardar, reemplaza sus cambios.
integrations-issues-current-title = { $forge ->
    [gitlab] Título actual en GitLab
   *[other] Título actual en GitHub
}
integrations-issues-current-description = { $forge ->
    [gitlab] Descripción actual en GitLab
   *[other] Descripción actual en GitHub
}
integrations-issues-dropped = { $field ->
    [title] No se aceptó el título nuevo.
    [description] No se aceptó la descripción nueva.
    [state] No se aceptó el cambio de estado.
   *[assignee] No se aceptó el cambio de responsables.
}
integrations-issues-failure-unknown-repository = Esa incidencia no está en el repositorio de ningún proyecto de este equipo.
integrations-issues-failure-not-found = La incidencia ya no existe.
integrations-issues-failure-not-an-issue = Eso no es una incidencia.
integrations-issues-failure-denied = No tienes permiso para cambiar esa incidencia.
integrations-issues-failure-sign-in-changed = Has cambiado de cuenta desde que abriste esa incidencia.
integrations-issues-failure-unread-missing = { $forge ->
    [gitlab] glab no está instalado.
   *[other] gh no está instalado.
}
integrations-issues-failure-unread-signed-out = { $forge ->
    [gitlab] glab no tiene una sesión iniciada.
   *[other] gh no tiene una sesión iniciada.
}
integrations-issues-failure-unread-limited = { $forge ->
    [gitlab] GitLab está limitando las solicitudes. Vuelve a intentarlo más tarde.
   *[other] GitHub está limitando las solicitudes. Vuelve a intentarlo más tarde.
}
integrations-issues-failure-unread-failed = { $forge ->
    [gitlab] glab falló. Su registro dice por qué.
   *[other] gh falló. Su registro dice por qué.
}
