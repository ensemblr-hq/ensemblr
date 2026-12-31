## Settings > Diagnostics: the daemon, the agents, this machine, storage and logs.

# Line under the pane's top, beside the Refresh button.
diagnostics-intro = Estado actual de Concierge, de sus ejecutores y de este equipo.

# Button that reads the diagnostics again; keep it short.
diagnostics-refresh = Actualizar

# Alert when the diagnostics couldn't be read. { $reason } is why.
diagnostics-read-failed = No se pudo leer el diagnóstico: { $reason }

# Row label: the daemon (the background service) and, in Logs, where its log goes.
diagnostics-row-daemon = Servicio

# Row label: a version number.
diagnostics-row-version = Versión

# Row label: how long the daemon has run.
diagnostics-row-running-for = Tiempo en ejecución

# Row label: the daemon's process.
diagnostics-row-process = Proceso

# Row value: the daemon's process id. { $pid } is the number.
# Same as English.
diagnostics-process-pid = pid { $pid }

# Row label: the daemon's socket path.
# Same as English.
diagnostics-row-socket = Socket

# Button that restarts the daemon's service; keep it short.
diagnostics-restart-service = Reiniciar el servicio

# Button that cancels a restart waiting for working Tasks; keep it short.
diagnostics-cancel = Cancelar

# Note above the command that restarts the daemon from a terminal; it ends in a colon because the command follows.
diagnostics-restart-note = Espera a que terminen las tareas en curso, igual que este comando en una terminal:

# Row label: the program a Harness runs.
diagnostics-row-program = Programa

# Row label: whether a Harness is signed in.
diagnostics-row-signed-in = Sesión iniciada

# Row label: a sign-in the daemon started.
diagnostics-row-sign-in = Inicio de sesión

# Status word when Claude Code isn't found; one or two words.
diagnostics-not-found = No encontrado

# Reason under "Not found" for Claude Code. "claude" is the program's name.
diagnostics-not-found-reason = Instala Claude Code o agrega claude a tu PATH.

# Row label: the sandbox that confines Tasks.
diagnostics-row-sandbox = Aislamiento

# Row label: the Wayland layer shell (Linux only).
diagnostics-row-layer-shell = Protocolo layer shell

# Row label: the display server, Wayland or X11 (Linux only).
diagnostics-row-display-server = Servidor gráfico

# Row label for the global hotkey on macOS.
diagnostics-row-hotkey-macos = Atajo global

# Row label for the global hotkey on Linux: the GlobalShortcuts portal.
diagnostics-row-hotkey-linux = Portal GlobalShortcuts

# Section title: what this computer supports.
diagnostics-section-machine = Este equipo

# Section title: the login shell's environment.
diagnostics-section-environment = Entorno

# Line under the Environment title.
diagnostics-environment-line = Todos los agentes se ejecutan con el entorno de tu shell de inicio de sesión. El diagnóstico solo muestra su PATH.

# Row value when the daemon found no login shell PATH. PATH is the environment variable's name.
diagnostics-path-none = Se usa el PATH del servicio porque no se encontró el de una shell de inicio de sesión.

# Section title: where Concierge keeps its data.
diagnostics-section-storage = Almacenamiento

# Size line under a storage path when the size couldn't be read.
diagnostics-storage-unmeasured = No se pudo medir

# Button that opens the folder holding Concierge's data in the file manager.
diagnostics-open-data-folder = Abrir carpeta de datos

# Storage row label: the database.
diagnostics-storage-database = Base de datos

# Storage row label: the Projects folder.
diagnostics-storage-projects = Proyectos

# Storage row label: the Scratch folder.
diagnostics-storage-scratch = Carpeta de trabajo privada

# Section title: where the logs go.
diagnostics-section-logs = Registros

# Tooltip on the button that copies the daemon's log path.
diagnostics-copy-path = Copiar la ruta

# Where the daemon's log goes when it writes to standard error.
diagnostics-log-stderr = Salida de error estándar del proceso que lo inició.

# Where the daemon's log goes before the daemon has answered.
diagnostics-log-pending = Aparece cuando responde el servicio.

# Row label: the app's own log.
diagnostics-row-this-app = Esta aplicación

# Where the app's log goes on Linux; it ends in a colon because a command follows.
diagnostics-app-log-journal = Salida de error estándar. Si inicias la aplicación desde el escritorio, suele quedar en el registro de la sesión:

# Where the app's log goes on macOS; it ends in a colon because a command follows.
diagnostics-app-log-macos = Salida de error estándar. macOS no la guarda. Para leerla, cierra Concierge e inícialo desde una terminal:

# Button that copies the whole diagnostics report to the clipboard.
diagnostics-copy-diagnostics = Copiar diagnóstico

# Note beside the Copy diagnostics button after a copy.
diagnostics-copied-note = Copiado. Se omiten los secretos y las variables de entorno, salvo PATH.

# Note beside the Copy diagnostics button before a copy.
diagnostics-copy-note = Para informar de un error. Se omiten los secretos y las variables de entorno, salvo PATH.

# Under the Restart button while the service restarts.
diagnostics-restart-asking = Reiniciando el servicio…

# Under the Restart button while the daemon waits for working Tasks. { $count } is how many.
diagnostics-restart-waiting = { $count ->
    [one] Se reiniciará cuando termine { $count } tarea…
   *[other] Se reiniciará cuando terminen { $count } tareas…
  }

# Under the Restart button while the daemon restarts.
diagnostics-restart-restarting = Reiniciando…

# Under the Restart button when the restart failed. { $message } is why.
diagnostics-restart-failed = No se pudo reiniciar el servicio. { $message }

## Status words: one or two words with a coloured dot.

# Status word: the daemon answers.
diagnostics-word-running = En ejecución

# Status word: the app is connecting to the daemon.
diagnostics-word-connecting = Conectando

# Status word: the daemon doesn't answer.
diagnostics-word-not-reachable = Sin conexión

# Status word: nothing is known yet or the daemon said nothing.
diagnostics-word-unknown = Desconocido

# Status word: a Harness isn't installed on this Machine.
diagnostics-word-not-installed = Sin instalar

# Status word: yes, signed in.
diagnostics-word-yes = Sí

# Status word: no, not signed in.
# Same as English.
diagnostics-word-no = No

# Status word: a sign-in is waiting for the user in the browser.
diagnostics-word-waiting = En espera

# Status word: a sign-in failed.
diagnostics-word-failed = Falló

# Status word: something works.
diagnostics-word-available = Disponible

# Status word: something doesn't work here.
diagnostics-word-unavailable = No disponible

# Status word: still asking.
diagnostics-word-checking = Comprobando

# Status word: the global hotkey is turned off.
diagnostics-word-off = Desactivado

## Status reasons: the sentence under a status word.

# Reason: the version of Claude Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-claude = Anterior a { $oldest }, la versión más antigua que admite Concierge. Actualízala con «claude update» o con el método que usaste para instalarla

# Reason: the version of Codex, Pi or Muse Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-harness = Anterior a { $oldest }, la versión más antigua que admite Concierge. Actualízala con el método que usaste para instalarla

# The same, where the update is offered below. $oldest is the oldest version that works.
diagnostics-too-old-updatable = Anterior a { $oldest }, la versión más antigua que admite Concierge

# Reason under "Not installed". { $program } is the program's name, such as codex.
diagnostics-not-installed-reason = Concierge detecta { $program } cuando está en tu PATH

# Reason under "Yes" for Pi: what signed in means for it.
diagnostics-pi-signed-in = Ofrece modelos de tus proveedores

# Reason under "No": the sign-in button is above; the command follows after the colon.
diagnostics-sign-in-or-run = Inicia sesión abajo o ejecuta esto en una terminal:

# Reason when a Harness's program isn't installed. { $program } is its name.
diagnostics-program-missing = { $program } no está instalado

# Reason when Claude Code isn't installed. "claude" is the program's name.
diagnostics-claude-missing = claude no está instalado

# Reason under "Yes" for Claude Code. { $how } says how it is signed in.
diagnostics-signed-in-with = Con { $how }

# Reason while a sign-in waits. { $target } is the service signed in to.
diagnostics-sign-in-waiting = Iniciando sesión en { $target } en el navegador

# Reason under the portal's status when its keys can't be changed by the app.
diagnostics-portal-keys = Puedes cambiar sus teclas en la configuración del escritorio

# Reason under "Off". { $switch } is an environment variable's name.
diagnostics-hotkey-off = Desactivado por { $switch }

# Reason when the compositor has no layer shell.
diagnostics-layer-missing = Este compositor no admite layer shell, así que el panel rápido se abre como una ventana normal

# Reason when the display server is X11, which has no layer shell.
diagnostics-layer-x11 = X11 no admite layer shell, así que el panel rápido se abre como una ventana normal
