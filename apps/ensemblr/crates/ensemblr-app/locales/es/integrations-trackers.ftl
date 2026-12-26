## Builder C's words (ADR 0115): the Backlog's and the Workspaces from issues' codes, the Board's issue cards and toolbar, and the new Workspace dialog's Issues tab.

# What `failure` says. Case: no-linked-issue.
integrations-trackers-failure-no-linked-issue = Este espacio de trabajo no se creó a partir de una incidencia.
# What `failure` says. Case: issue-not-taken.
integrations-trackers-failure-issue-not-taken = Esta incidencia no pertenece a ese repositorio. Elige otro repositorio o añade su equipo o proyecto en Ajustes › { settings-rows-repository } › { settings-pane-issues }.
integrations-trackers-failure-issue-links-unreadable = No se puede leer lo que se eligió para este repositorio en Ajustes › { settings-rows-repository } › { settings-pane-issues }. No admite incidencias y no se puede cambiar en este equipo.
# A change under Repository → Issues was refused, because it would have copied a list the settings file has a mistake in. $key is where, such as linear.projects.
integrations-trackers-failure-issue-links-file-unread = No se ha cambiado nada: no se puede leer { $key } en .ensemblr/settings.toml. Corrígelo ahí y vuelve a intentarlo.
# The same for a settings file that doesn't parse at all.
integrations-trackers-failure-issue-links-file-unparseable = No se ha cambiado nada: no se puede leer .ensemblr/settings.toml. Corrige el archivo y vuelve a intentarlo.
# What `notice` says.
integrations-trackers-notice-team-key-ambiguous = La clave de equipo { $key } se usa en { $organizations }. Elige el equipo correcto en Ajustes › { settings-rows-repository } › { settings-pane-issues }.
# The toast after a dismissal.
integrations-trackers-dismissed = Se ocultó la incidencia de los pendientes de este equipo.
# The source facet's choices. Case: all.
integrations-trackers-source-all = Todas las incidencias
# The source facet's choices. Case: linear.
# Same as English.
integrations-trackers-source-linear = Linear
# The source facet's choices. Case: github.
# Same as English.
integrations-trackers-source-github = GitHub
# The source facet's choices. Case: gitlab.
# Same as English.
integrations-trackers-source-gitlab = GitLab
# The sort's choices. Case: priority.
integrations-trackers-sort-priority = Prioridad
# The sort's choices. Case: updated.
integrations-trackers-sort-updated = Última actualización
# The Assignee filter with nobody chosen.
integrations-trackers-anyone = Cualquiera
# The Assignee filter's signed-in user.
integrations-trackers-me = Yo
# The Assignee filter's nobody.
integrations-trackers-unassigned = Sin asignar
# The Assignee menu's heading over the people.
integrations-trackers-assignee = Responsable
# The issue view menu's heading over its sources.
integrations-trackers-source = Origen
# The issue view menu's heading over its sorts.
integrations-trackers-sort-by = Ordenar por
# Refresh, the toolbar's.
integrations-trackers-refresh = Actualizar incidencias
# The toolbar's Refresh tooltip with when the issues were last refreshed. $stamp says it.
integrations-trackers-refresh-stamped = Actualizar incidencias · { $stamp }
# The stamp before the sources answered once.
integrations-trackers-never-updated = Aún sin actualizar
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-stale = Última consulta { $ago }
# The freshness stamp: "Updated 4 min ago" while every source answers, "Last fetched 4 min ago" once one fails and the rows are the cache's.
integrations-trackers-updated-fresh = Actualizado { $ago }
# One banner: the sources folded, and why they couldn't be read.
integrations-trackers-banner-sources = { $count } fuentes
# One banner: the sources folded, and why they couldn't be read. Case: forge-missing. $forge is github or gitlab; gh and glab are the forges' command-line tools and stay as written.
integrations-trackers-banner-forge-missing = { $forge ->
    [gitlab] No se pudo leer { $what } porque glab no está instalado. Se muestran las últimas incidencias consultadas.
   *[other] No se pudo leer { $what } porque gh no está instalado. Se muestran las últimas incidencias consultadas.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-not-authenticated. $forge is github or gitlab.
integrations-trackers-banner-forge-not-authenticated = { $forge ->
    [gitlab] No se pudo leer { $what } porque glab no tiene una sesión iniciada. Se muestran las últimas incidencias consultadas.
   *[other] No se pudo leer { $what } porque gh no tiene una sesión iniciada. Se muestran las últimas incidencias consultadas.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-rate-limited. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-banner-forge-rate-limited = { $forge ->
    [gitlab] No se pudo leer { $what } porque GitLab está limitando las solicitudes. Inténtalo más tarde. Se muestran las últimas incidencias consultadas.
   *[other] No se pudo leer { $what } porque GitHub está limitando las solicitudes. Inténtalo más tarde. Se muestran las últimas incidencias consultadas.
}
# One banner: the sources folded, and why they couldn't be read. Case: forge-failed. $forge is github or gitlab.
integrations-trackers-banner-forge-failed = { $forge ->
    [gitlab] No se pudo leer { $what } porque falló glab. Consulta su registro. Se muestran las últimas incidencias consultadas.
   *[other] No se pudo leer { $what } porque falló gh. Consulta su registro. Se muestran las últimas incidencias consultadas.
}
# One banner: the sources folded, and why they couldn't be read. Case: linear.
integrations-trackers-banner-linear = No se pudo leer { $what } porque Linear no respondió. Se muestran las últimas incidencias consultadas.
# A priority's name, Linear's scale.
integrations-trackers-priority-urgent = Urgente
# A priority's name, Linear's scale.
integrations-trackers-priority-high = Alta
# A priority's name, Linear's scale.
integrations-trackers-priority-medium = Media
# A priority's name, Linear's scale.
integrations-trackers-priority-low = Baja
# A priority's name, Linear's scale.
integrations-trackers-priority-no-priority = Sin prioridad
# The empty Backlog when no tracker is connected.
integrations-trackers-no-trackers = Aún no hay incidencias. Conecta una cuenta de Linear o Kaneo en Configuración o añade un repositorio de GitHub o GitLab.
# Where a card's issue comes from: its tracker, then its Linear project, else its team's key, or its GitHub repository's name, short enough to stay whole on a narrow card.
# Same as English.
integrations-trackers-origin = { $tracker } · { $place }
# The card menu's.
integrations-trackers-open-in-linear = Abrir en Linear
# The card menu's. $forge is github or gitlab; GitHub and GitLab are product names.
integrations-trackers-open-in-forge = { $forge ->
    [gitlab] Abrir en GitLab
   *[other] Abrir en GitHub
}
# The card menu's.
integrations-trackers-create-workspace = Crear espacio de trabajo desde una incidencia…
# The card menu's.
integrations-trackers-dismiss = Ocultar de pendientes
# How to start work on a Board issue.
integrations-trackers-issue-card-tip = Haz doble clic o arrastra la tarjeta a «{ board-column-in-progress }» para crear un espacio de trabajo.
# A card waiting for its Workspace.
integrations-trackers-creating = Creando espacio de trabajo…
# The repository choice's title.
integrations-trackers-choose-repository = ¿A qué repositorio corresponde la incidencia?
# The Issues dialog's title.
integrations-trackers-picker-title = Nuevo espacio de trabajo desde una incidencia
# Its repository picker's label.
# Its button.
integrations-trackers-picker-create = Crear espacio de trabajo
# Its cancel button.
integrations-trackers-picker-cancel = Cancelar
# Its list with nothing in it.
integrations-trackers-picker-empty = No hay incidencias pendientes de iniciar en este repositorio.
# Its list when the search matches nothing.
integrations-trackers-picker-no-match = No hay incidencias pendientes de iniciar que coincidan en este repositorio.
# Its list with no Project yet.
integrations-trackers-picker-no-project = Primero abre un proyecto.
# Why no Workspace was made on another Machine. $machine is its name.
integrations-trackers-issue-not-signed-in = { $machine } no tiene la sesión iniciada en la cuenta de esta incidencia, así que no se creó ningún Workspace allí. Inicia sesión allí y vuelve a intentarlo.
# How many issues the picker lists.
integrations-trackers-picker-count = { $count ->
        [one] { $count } incidencia
       *[other] { $count } incidencias
    }

# The chip of a linked issue from a tracker the app has no name for; keep it short.
integrations-trackers-linked-issue-label = Incidencia
# Same as English.
integrations-trackers-source-kaneo = Kaneo
integrations-trackers-open-in-kaneo = Abrir en Kaneo
integrations-trackers-kaneo-column = Columna
integrations-trackers-kaneo-labels = Etiquetas

integrations-trackers-kaneo-due = Fecha límite
integrations-trackers-kaneo-no-due = Sin fecha límite
