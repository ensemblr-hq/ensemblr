## What each daemon failure code says to the user, in a toast or beside the
## control that failed. One message per code.

# What a code a group doesn't expect says; it never shows while the codes are sorted right.
failures-any = El servicio en segundo plano de Ensemblr rechazó la solicitud.

# Toast: the connection to Ensemblr's own daemon dropped.
failures-lost-daemon = Ensemblr perdió la conexión con su servicio en segundo plano y está intentando recuperarla. Vuelve a intentarlo en unos instantes.
# Toast: a request to another computer could not be routed. "Its entry in the sidebar" is that computer's row.
failures-unroutable = Ensemblr no pudo conectarse a ese equipo. Consulta el motivo en la barra lateral.
# Toast: the running daemon's version differs from the app's.
failures-incompatible = El servicio en segundo plano tiene otra versión. Cierra Ensemblr y detén el servicio para que se inicie la versión correspondiente.
# Toast: an agent's process started Ensemblr, which turns it away from the daemon's socket.
failures-agent-process = Un agente inició Ensemblr. Los agentes llegan a Ensemblr mediante sus herramientas de control, no mediante su socket.
# Toast: the daemon could not be started.
failures-daemon-start = Ensemblr no pudo iniciar su servicio en segundo plano. Consulta el motivo en su registro.

# Toast: the Harness refused a request.
failures-refused = El ejecutor rechazó la solicitud.
failures-command-unavailable = El ejecutor no cargó el { $command } de Ensemblr en esta sesión, así que el mensaje no se envió.
# Toast: a background run's output was cleaned up.
failures-background-run-gone = La salida de esta ejecución ya no está disponible.
# Toast: clearing a Goal needs the turn to stop first, and it did not in time.
failures-goal-clear-timed-out = El turno interrumpido no terminó a tiempo para borrar el objetivo.

# Toast: why a read of a file on another computer was refused.
failures-blob-not-found = El archivo ya no existe.
failures-blob-outside-reach = Ensemblr no puede abrir ese archivo.
failures-blob-changed = El archivo cambió durante la lectura. Vuelve a intentarlo.
failures-blob-too-large = El archivo es demasiado grande para abrirlo aquí.

# Toast: why an upload to another computer was refused. $max is the limit in megabytes.
failures-upload-too-large = El archivo supera el límite de { $max } MB por adjunto.
failures-upload-unknown = La carga ya no está disponible. Vuelve a adjuntar el archivo.
failures-upload-garbled = El archivo no llegó íntegro. Intenta adjuntarlo de nuevo.
failures-upload-disk = El otro equipo no pudo guardar el archivo.

# Toast: why a folder on another computer couldn't be listed.
failures-folder-not-found = La carpeta no existe.
failures-folder-not-a-folder = La ruta no corresponde a una carpeta.
failures-folder-denied = Ensemblr no puede leer la carpeta.

# Why the one-time move from Ensemblr 0.2 was refused.
failures-cutover-wrong-channel = Solo una copia instalada de Ensemblr puede hacerlo.
failures-cutover-legacy-running = Cierra Ensemblr 0.2 y vuelve a comprobarlo.
failures-cutover-stale-plan = Los archivos de Ensemblr 0.2 cambiaron después de la revisión. Compruébalos de nuevo antes de aplicar el plan.
failures-cutover-unsafe-source = La ruta de la carpeta de Ensemblr 0.2 no es segura. Elige otra carpeta.
failures-cutover-scan = Ensemblr no pudo comprobar la instalación de la versión 0.2. Consulta el motivo en el registro del servicio en segundo plano.
failures-cutover-apply = Ensemblr no pudo terminar de añadir los elementos. Los archivos de 0.2 siguen en su sitio. El registro del demonio contiene más información.

# Toast: a request the daemon couldn't take.
failures-request-invalid = El servicio en segundo plano de Ensemblr no aceptó la solicitud. Actualiza la aplicación y el servicio juntos.
failures-internal = Ocurrió un error en el servicio en segundo plano. Consulta el registro para ver qué pasó.
failures-unknown-project = Ese proyecto ya no existe.
failures-unknown-workspace = Ese espacio de trabajo ya no existe.
failures-workspace-busy = Ese espacio de trabajo está ocupado con otra operación. Vuelve a intentarlo cuando termine.
failures-no-live-workspace = Ese espacio de trabajo no tiene árbol de trabajo.
failures-already-archived = Ese espacio de trabajo ya está archivado.
failures-not-archived = Ese espacio de trabajo no está archivado.
failures-not-merged = La pull request o solicitud de fusión de ese espacio de trabajo aún no se ha fusionado. No se puede continuar a partir de ella.
# Toast: $files names up to three files, then how many more.
failures-uncommitted-overwrite = Si continúas, se sobrescribirán cambios sin commit en { $files }. Crea un commit con ellos o descártalos y continúa de nuevo.
failures-capture-failed = No se pudieron conservar los cambios del espacio de trabajo. No se eliminó nada.
failures-project-has-locked-workspaces = El proyecto aún contiene espacios de trabajo archivados y bloqueados ({ $count }).
failures-workspace-locked = Este espacio de trabajo archivado está bloqueado.
failures-project-has-workspaces = { $count ->
    [one] El proyecto aún tiene { $count } espacio de trabajo activo.
   *[other] El proyecto aún tiene { $count } espacios de trabajo activos.
}

# Part of a sentence naming changed files, when none are known.
failures-files-none = algunos archivos
# Two or three files: $first is the comma-joined leading files, $last the final one.
failures-files-and = { $first } y { $last }
# More files than are named: $shown is the comma-joined files, $rest how many more.
failures-files-more = { $shown } y { $rest } más

# Toast: a place on disk that doesn't suit. $path is a path.
failures-not-a-repository = { $path } no es un repositorio de Git.
failures-not-repository-root = Abre la raíz de la copia de trabajo: { $root }.
failures-path-exists = { $path } ya existe.
failures-settings-unparseable = No se pudo interpretar { $path }.
failures-forbidden-place = { $path } pertenece a Ensemblr 0.2 o a Concierge.
failures-forge-cli-unavailable = { $forge ->
    [gitlab] glab, la CLI de GitLab, no está instalada o falta iniciar sesión.
   *[other] gh, la CLI de GitHub, no está instalada o falta iniciar sesión.
}
failures-forge-cli-failed = { $forge ->
    [gitlab] La CLI de GitLab falló. Ejecuta glab auth status para ver el motivo.
   *[other] La CLI de GitHub falló. Ejecuta gh auth status para ver el motivo.
}

failures-git-failed = git falló. Consulta su salida en el registro del servicio en segundo plano.
failures-branch-not-found = La rama { $branch } no existe.
failures-branch-checked-out-workspace = { $branch } está activa en otro espacio de trabajo.
failures-branch-checked-out-root = { $branch } está activa en la carpeta del proyecto. Cambia de rama allí o crea una rama a partir de esta.
failures-branch-checked-out-elsewhere = { $branch } está activa en { $path }. Cambia de rama allí, elimina el árbol de trabajo o crea una rama a partir de esta.
failures-branch-exists = Ya existe una rama llamada { $branch }.
failures-branch-pinned = { $branch } se creó fuera de este espacio de trabajo y conserva su nombre.
failures-invalid-branch-name = { $branch } no es un nombre de rama válido.
failures-base-branch-missing = El proyecto no tiene una rama base desde la que empezar.
failures-pull-request-not-found = La pull request o solicitud de fusión n.º { $number } no existe.
failures-fork-asks = Esta solicitud proviene de un repositorio que no es tuyo. Ensemblr pregunta antes de ejecutar su código.
failures-issue-not-found = La incidencia n.º { $number } no existe.
failures-issue-not-open = La incidencia n.º { $number } ya no está abierta y sin asignar en este repositorio.
failures-not-nameable = Como le pusiste nombre a ese espacio de trabajo, los agentes no lo cambian.

# Toast: why a name was refused.
failures-name-empty = El nombre no puede estar vacío.
failures-name-too-long = El nombre supera el límite de 64 caracteres.
failures-name-leading-dot = El nombre no puede empezar por un punto.
failures-name-disallowed = Usa letras, dígitos, espacios, puntos, guiones y guiones bajos en el nombre.

# Toast: agents and their chats.
failures-chat-closed = Ese chat está cerrado.
# $model is a model name.
failures-unknown-model = Ningún agente ejecuta el modelo { $model }.
# $harness is a Harness's name.
failures-harness-unavailable = { $harness } no está disponible.
failures-chat-not-running = Ese chat no está en ejecución.
failures-model-on-other-harness = { $model } se ejecuta en { $harness }.
failures-branch-unsupported = { $harness } no puede crear una rama de sesión.
failures-branch-point-missing = No hay ninguna instrucción en ese punto desde la que crear una rama.
failures-harness-timed-out = { $harness } no respondió a tiempo. Vuelve a intentarlo.
failures-no-reset-waiting = Se desconoce cuándo se renueva ese límite de solicitudes.
failures-update-in-progress = Ensemblr está instalando una actualización. Vuelve a enviar el mensaje en un momento.
failures-turn-running = Espera a que el agente termine su turno.
failures-unknown-prompt = Ya se respondió esa pregunta.
failures-invalid-reply = Las respuestas no corresponden a las preguntas.

# The composer's strip when a Harness refused a change to a Session setting, with the value asked for.
failures-change-refused-value = { $harness } no aceptó este valor para { $setting ->
    [model] el modelo
   *[thinking] el nivel de razonamiento
    }: { $value }.
# The same, when the value isn't known.
failures-change-refused = { $harness } no aceptó el cambio de { $setting ->
    [model] modelo
   *[thinking] nivel de razonamiento
    }.

failures-move-moving = Este Workspace se está moviendo.
failures-move-refused = No se pudo mover el Workspace.
failures-fleet-not-joined = Este equipo no pertenece a ninguna Fleet.
failures-fleet-keyring = El llavero de este equipo no puede guardar su clave de la Fleet.
failures-fleet-unknown-member = La Fleet no tiene ese miembro.
