## The shell's words: the title band, History, the empty and error states (phase 7, Builder A).

# The product's name, beside its mark when nothing else is named.
# Same as English.
shell-product = Ensemblr
# What the breadcrumb calls a view that isn't one Workspace. Case: workspace.
shell-view-workspace = Espacio de trabajo
# What the breadcrumb calls a view that isn't one Workspace. Case: board.
shell-view-board = Tablero
# What the breadcrumb calls a view that isn't one Workspace. Case: history.
shell-view-history = Historial
# What the breadcrumb calls a view that isn't one Workspace. Case: linear.
# Same as English.
shell-view-issues = Incidencias
# What the breadcrumb calls a view that isn't one Workspace. Case: cutover.
shell-view-cutover = Revisión
# What the breadcrumb calls a view that isn't one Workspace. Case: settings.
shell-view-settings = Configuración
# What the breadcrumb calls a view that isn't one Workspace. Case: onboarding.
shell-view-onboarding = Configuración inicial
# A disabled command's tooltip: what it is, and why it can't run now.
# Same as English.
shell-disabled = { $label }: { $reason }
# The Linux title band's menu button.
shell-main-menu = Menú
# The welcome screen's line under the wordmark, with no Project yet.
shell-welcome-first = Ejecuta agentes de programación en paralelo, cada uno en su propio árbol de trabajo.
# The line with Projects but no Workspace shown.
shell-welcome-again = Elige un espacio de trabajo en la barra lateral o agrega otro proyecto.
# The failure's action: connect again now.
shell-retry = Reintentar
# The centre when the daemon can't be reached; the app keeps trying.
shell-unreachable = No se pudo conectar con el servicio en segundo plano de Ensemblr.
# Unreachable next.
shell-unreachable-next = Ensemblr seguirá intentándolo y esperará más entre intentos mientras nada cambie.
# The button that copies the path a refusal shows, and what it says once it has.
shell-copy-path = Copiar ruta
# Path copied.
shell-path-copied = Copiado.
# Said once a command is copied.
shell-copied = Copiado
# The local history couldn't be opened: what the screen says.
shell-history-unreadable = Ensemblr no puede abrir su historial local.
# History unreadable next.
shell-history-unreadable-next = El archivo de la base de datos está dañado o no se puede leer. La ayuda de recuperación indica dónde está. Muévelo a otro lugar y vuelve a intentarlo para que Ensemblr inicie un historial vacío. Tus repositorios y árboles de trabajo se conservan.
# Shows the database file in the file manager.
shell-recovery-help = Ayuda de recuperación
# The disclosure over the log's last lines.
shell-details = Detalles
# Hide details.
shell-hide-details = Ocultar detalles
# The buttons beside Retry when the daemon left a log: open it, and copy what the screen says with the log's end, to paste in a report.
shell-open-log = Abrir registro
# Copy diagnostics.
shell-copy-diagnostics = Copiar diagnóstico
# Diagnostics copied.
shell-diagnostics-copied = Copiado.
# The no-daemon screen as text: what it says, the log's path and end.
shell-diagnostics = Registro: { $display }
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-reason = El servicio en segundo plano informó: { $why }. Soluciónalo y vuelve a intentarlo.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-forbidden-place-next = Cierra Ensemblr, asigna a { $dirs } una carpeta propia o quita su valor y vuelve a abrir Ensemblr.
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-places-next = Comprueba que HOME esté definida y que { $dirs } contenga una ruta absoluta. Cierra Ensemblr y vuelve a abrirlo.
# The centre when the daemon speaks another protocol version.
shell-incompatible = El servicio en segundo plano en ejecución es de otra versión de Ensemblr.
# Incompatible next.
shell-incompatible-next = Ejecuta esto en una terminal para detenerlo y vuelve a intentarlo. Ensemblr iniciará el servicio en segundo plano de su versión.
# The command that stops it. The app can't ask it to stop: it refuses this version's handshake.
# Same as English.
shell-stop-old-daemon = pkill -x ensemblr-daemon
# An archived Workspace's changes when it changed nothing.
shell-no-changes = Sin cambios
# The button that widens History back to every Project.
shell-every-project = Mostrar todos los proyectos
# History with nothing archived.
shell-nothing-archived = Aún no hay nada archivado
# Nothing archived line.
shell-nothing-archived-line = Un espacio de trabajo archivado conserva su rama y su trabajo. Puedes restaurarlo desde aquí.
shell-lock = Bloquear contra el borrado en bloque
shell-unlock = Desbloquear
shell-locked-no-tick = Bloqueado contra el borrado en bloque. Desbloquéalo para seleccionarlo.
# The box over History's rows, with none ticked.
shell-select-all = Seleccionar todo
# The same box once some are ticked.
shell-selected = Seleccionados: { $count }
# The button that deletes the ticked Workspaces, after asking.
shell-delete-selected = Eliminar { $count }
# Its dialog's title, for more than one; one alone asks as its row's Delete does.
shell-delete-many-title = ¿Eliminar { $count } espacios de trabajo?
# Its body.
shell-delete-many-body = Se eliminarán de forma permanente el trabajo archivado, los árboles de trabajo y las ramas que crearon.

# The right panel's tab for the agents; keep it short.
shell-right-panel-tab-agents = Agentes
# The right panel's tab for every file in the Workspace; keep it short.
shell-right-panel-tab-all-files = Todos los archivos
# The right panel's tab for the changes; keep it short.
shell-right-panel-tab-changes = Cambios
# The right panel's tab for the pull request's checks; keep it short.
shell-right-panel-tab-checks = Comprobaciones
# The dock's tab that runs the setup script; keep it short.
shell-dock-tab-setup = Configuración
# The dock's tab that runs the run script; keep it short.
shell-dock-tab-run = Ejecutar
# The dock's tab for a terminal; keep it short.
# Same as English.
shell-dock-tab-terminal = Terminal

# Why the daemon is down, in the no-daemon screen: it is the generic next step.
shell-down-log-says = El registro indica el motivo. Soluciónalo y vuelve a intentarlo.
# The no-daemon screen's headline when the daemon stopped as it started.
shell-down-stopped = El servicio en segundo plano de Ensemblr se detuvo al iniciarse.
# What to do when Ensemblr couldn't run the daemon at all.
shell-down-not-run = Ensemblr no pudo ejecutarlo. Comprueba que esté instalado y vuelve a intentarlo.
# The no-daemon screen's headline when the daemon refused the folder it was given.
shell-down-forbidden-place = El servicio en segundo plano no usará esta carpeta. Pertenece a otro canal de Ensemblr, a Ensemblr 0.2 o a Concierge.
# The no-daemon screen's headline when something else sits where the daemon's socket goes.
shell-down-socket-occupied = Otro archivo ocupa la ruta del socket del servicio en segundo plano.
# What to do when something else sits where the daemon's socket goes.
shell-down-socket-occupied-next = Muévelo o elimínalo y vuelve a intentarlo.
# The no-daemon screen's headline when the daemon couldn't listen on its socket.
shell-down-listen = El servicio en segundo plano no pudo escuchar en su socket.
# The no-daemon screen's headline when the daemon couldn't prepare one of its folders.
shell-down-directory = El servicio en segundo plano no pudo preparar una de sus carpetas.
# What to do when the daemon couldn't prepare one of its folders.
shell-down-directory-next = El registro indica la carpeta y el error. Soluciónalo y vuelve a intentarlo.
# The no-daemon screen's headline when the daemon couldn't start watching files.
shell-down-watch = El servicio en segundo plano no pudo empezar a vigilar los archivos.
# The no-daemon screen's headline when the daemon couldn't read an environment variable.
shell-down-environment = El servicio en segundo plano no pudo leer una de sus variables de entorno.
# What to do when the daemon couldn't read an environment variable.
shell-down-environment-next = El registro indica qué variable es. Corrígela o quita su valor, cierra Ensemblr y vuelve a abrirlo.
# The no-daemon screen's headline when the daemon couldn't work out where to keep its files.
shell-down-places = El servicio en segundo plano no pudo determinar dónde guardar sus archivos.

# A Workspace with no changes against its Base branch, in the title band.
shell-changes-none = Aún no hay cambios
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-files = { $files ->
        [one] { $files } archivo
       *[other] { $files } archivos
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added = +{ $added } · { $files ->
        [one] { $files } archivo
       *[other] { $files } archivos
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-removed = −{ $removed } · { $files ->
        [one] { $files } archivo
       *[other] { $files } archivos
    }
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added-removed = +{ $added } −{ $removed } · { $files ->
        [one] { $files } archivo
       *[other] { $files } archivos
    }
# History's title line: how many Workspaces are archived.
shell-archived = { $count ->
        [one] { $count } espacio de trabajo archivado
       *[other] { $count } espacios de trabajo archivados
    }
# History's title line narrowed to one Project.
shell-archived-in = { $count ->
        [one] { $count } espacio de trabajo archivado en { $project }
       *[other] { $count } espacios de trabajo archivados en { $project }
    }
