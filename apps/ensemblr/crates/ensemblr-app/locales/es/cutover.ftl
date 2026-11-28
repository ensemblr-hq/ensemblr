## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Trasladar desde Ensemblr 0.2

# Closes the review.
cutover-close = Cerrar

# Copies the review as a text report.
cutover-copy-report = Copiar informe

# Button that runs the reviewed plan.
cutover-run = Ejecutar transición

# Leaves a review with nothing left to run.
cutover-done = Listo

# Shown while the old installation is scanned.
cutover-scanning = Comprobando la instalación existente…

# Shown while the plan runs.
cutover-applying = Trasladando los elementos revisados…

# Headline when the plan is ready.
cutover-ready = Listo para el traslado

# Explains the ready plan.
cutover-ready-detail = Revisa todos los elementos que aparecen abajo. «Ejecutar transición» aplica este plan tal como está. Si cambia el origen, Ensemblr se detiene antes de escribir.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Cierra Ensemblr 0.2 antes de continuar.

# Explains the blocked state.
cutover-blocked-detail = Ensemblr volverá a comprobarlo cuando se cierren la aplicación anterior y su servicio en segundo plano.

# Headline when there is nothing to move.
cutover-empty = No hay nada que trasladar

# Explains the empty state.
cutover-empty-detail = No se encontraron proyectos, espacios de trabajo ni sesiones que se puedan reanudar en las carpetas de Ensemblr 0.2.

# Headline when the scan failed.
cutover-failed = Ensemblr no pudo comprobar la instalación existente.

# Headline after the plan ran.
cutover-applied = Transición completada

# Headline when everything was already moved.
cutover-repeated = Todo estaba ya en su lugar

# Button that scans again.
cutover-try-again = Volver a comprobar

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Solo la versión Release permite ejecutar la transición.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Esperando al servicio en segundo plano de Ensemblr.

# How to go back to Ensemblr 0.2 after cutover.
cutover-rollback = Los archivos de Ensemblr 0.2 siguen donde estaban. Para volver atrás, cierra esta versión de Ensemblr y abre de nuevo la 0.2.

# The place items move from; a product name.
# Same as English.
cutover-source = Ensemblr 0.2

# The place items move to: this Release build; a channel name.
# Same as English.
cutover-destination = Release

# Summary row label.
cutover-projects = Proyectos

# Summary row label.
cutover-workspaces = Espacios de trabajo

# Summary row label.
cutover-sessions = Sesiones que se pueden reanudar

# Summary row label: items left behind.
cutover-skipped = Se conserva en Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = Sin trasladar

# A row's verdict before a run: the item will be moved.
cutover-adopt = Se trasladará

# A row's verdict once cutover ran.
cutover-adopted = Trasladado

# A row's verdict: the item is already here.
cutover-already-present = Ya presente

# The summary's labels, read after their number: "3 will move".
cutover-already-present-count = ya en destino

cutover-skipped-count = en 0.2

# The summary's two rows: what the scan found, and what happens to it.
cutover-found = Encontrado

cutover-outcome = Resultado

cutover-not-migrated-count = sin trasladar

# The summary's label for moved items, after a run: "3 moved".
cutover-adopt-count-moved = trasladados

# The summary's label for items that will move, before a run: "3 will move".
cutover-adopt-count-will = por trasladar

# The noun after a number of Projects in the summary; singular.
cutover-project-one = Proyecto

# The noun after a number of Projects in the summary; plural.
cutover-project-other = Proyectos

# The noun after a number of Workspaces in the summary; singular.
cutover-workspace-one = Espacio de trabajo

# The noun after a number of Workspaces in the summary; plural.
cutover-workspace-other = Espacios de trabajo

# The noun after a number of resumable Sessions in the summary; singular.
cutover-session-one = sesión que se puede reanudar

# The noun after a number of resumable Sessions in the summary; plural.
cutover-session-other = sesiones que se pueden reanudar

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = Traslado completado: { $projects } { $projects ->
    [one] proyecto
    *[other] proyectos
    }, { $workspaces } { $workspaces ->
    [one] espacio de trabajo
    *[other] espacios de trabajo
    } y { $sessions } { $sessions ->
    [one] sesión que se puede reanudar
    *[other] sesiones que se pueden reanudar
    }.

# A kind of data cutover doesn't move.
cutover-not-migrated-board = Columnas y orden del tablero
cutover-not-migrated-pins = Espacios de trabajo fijados
cutover-not-migrated-chat-tabs = Pestañas de chat abiertas y su orden
cutover-not-migrated-ui-preferences = Preferencias de ventana e interfaz

# One kind of data not moved, whose count Ensemblr 0.2 never kept; singular. Shown after a number of kinds.
cutover-not-counted-one = tipo adicional sin trasladar, cantidad desconocida

# The same, plural.
cutover-not-counted-other = tipos adicionales sin trasladar, cantidades desconocidas

# A row's count when Ensemblr 0.2 kept none.
cutover-observed-unknown = Sin contar en Ensemblr 0.2

# A row's count in Ensemblr 0.2. { $count } is a number.
cutover-observed-count = { $count ->
    [one] { $count } encontrado en Ensemblr 0.2
   *[other] { $count } encontrados en Ensemblr 0.2
}

# Why an item is left in Ensemblr 0.2.
cutover-skip-unsafe-path = Ruta no segura
cutover-skip-missing = La ruta ya no existe
cutover-skip-not-directory = Se esperaba una carpeta
cutover-skip-not-repository = No hay un repositorio de Git compatible
cutover-skip-broken-worktree = Árbol de trabajo de Git dañado
cutover-skip-branch-collision = Otro espacio de trabajo ya usa la rama
cutover-skip-session-collision = La sesión ya pertenece a otro espacio de trabajo
cutover-skip-malformed-config = No se pudo leer la configuración de forma segura

# A Harness's name; product names, keep as is.
# Same as English.
cutover-harness-claude-code = Claude Code
# Same as English.
cutover-harness-codex = Codex
# Same as English.
cutover-harness-pi = Pi
cutover-harness-fake = Agente de prueba

# A skipped item 0.2's files don't name.
cutover-unreadable-item = Elemento ilegible
