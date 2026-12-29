## Every word of a Project's automations (ADR 0250): the section's rows, their refusals and the lines that name an automation elsewhere.

# The Automations section's title.
automations-title = Automatizaciones

# What the section is for, under its title.

# The Project declares no automation.

# The automations are on their way.
automations-loading = Leyendo las automatizaciones…

# An automation that has no run to show yet.
automations-never-ran = Aún no se ha ejecutado

# An automation's command changed while the section was open. $name is the automation.
automations-notice-changed = { $name } cambió mientras mirabas. Se muestra lo que ejecuta ahora; revísalo antes de activarla.

# The Project's automation checkout couldn't be updated. $reason is the daemon's reason.
automations-fetch-error = No se pudo obtener la configuración más reciente del remoto de git: { $reason }. Hasta que funcione, no empieza nada nuevo. Las filas muestran la última versión leída.

# How often an automation fires. $every is a span such as 15m.
automations-every = Cada { $every }

# How long a run may take before it is stopped. $timeout is a span such as 1h.
automations-timeout = Se detiene tras { $timeout }

# State chip: the automation is off.

# State chip: the automation is on.

# State chip: the declared command is not the one that was turned on.

# State chip: the latest run failed.

# Why a changed automation does not run.

# When the next run is due. $span is the time from now, such as 12m.

# A run's outcome: waiting in the Compute queue.
automations-outcome-queued = En cola

# A run's outcome: running now.
automations-outcome-running = En ejecución

# A run's outcome: it succeeded.
automations-outcome-succeeded = Correcta

# A run's outcome: it failed.
automations-outcome-failed = Fallida

# A run's outcome: it ran out of time.
automations-outcome-timed-out = Tiempo agotado

# A run's outcome: it was cancelled.
automations-outcome-cancelled = Cancelada

# A run's outcome: the checkout couldn't be fetched, so nothing ran.
automations-outcome-fetch-failed = Falló la descarga

# The latest run. $outcome is its outcome, $span how long ago, such as 3h.
automations-last-run = { $outcome } hace { $span }

# The latest run, with the code its command exited with. $outcome, $span, $code.
automations-last-run-exit = { $outcome } hace { $span } · salida { $code }

# The switch's label and tooltip. $name is the automation.
automations-switch = Ejecutar { $name } en su intervalo

# Opens the latest run's log.

# Runs an automation now.
automations-run-now = Ejecutar ahora

# Run now's tooltip while it can run.

# Run now's tooltip while the automation is off.

# Run now's tooltip while the command changed.

# Run now's tooltip while a run holds the Project.
automations-run-now-busy = Hay una ejecución en este proyecto. Espera a que termine.

# The log is on its way.
automations-log-loading = Leyendo el registro…

# The run wrote nothing.
automations-log-empty = La ejecución no escribió nada.

# Only the end of the log is shown.
automations-log-truncated = El registro está cortado: solo se muestra su final.

# Closes the log panel.
automations-log-close = Cerrar

# What a Session an automation's run started says of its start. $name is the automation.
automations-started-by = Iniciada por la automatización { $name }

# What a compute-queue job of an automation is for, in place of a Workspace's name.
automations-job-place = automatización { $project }/{ $automation }

# The title of a compute-queue job of an automation, in place of the label a Workspace job carries.
automations-job-title = automatización { $automation }

# The daemon refused: no such automation. $name.
automations-failure-unknown = No hay ninguna automatización { $name } declarada.

# The daemon refused: the automation checkout isn't ready. $reason.
automations-failure-no-checkout = La copia de automatizaciones del proyecto no está lista: { $reason }

# The daemon refused: the command changed since it was shown. $name.
automations-failure-command-changed = { $name } cambió desde que se mostró.
automations-failure-repository-unknown = No se activó { $name } porque no se puede identificar el repositorio que leería. { $reason }

# The daemon refused: the automation is off. $name.
automations-failure-off = { $name } está desactivada. Actívala primero.

# The daemon refused: the command changed since it was turned on. $name.
automations-failure-changed = Lo que ejecuta { $name } cambió desde que la activaste. Actívala de nuevo.

# The daemon refused: a run holds the Project. $running is the automation that runs.
automations-failure-busy = Una ejecución de { $running } ocupa este proyecto. Espera a que termine.

# The daemon refused: no such run.
automations-failure-unknown-run = Esa ejecución ya no existe.

# The daemon refused: its store of automations failed.
automations-failure-store-failed = Ensemblr no pudo leer ni escribir el estado de las automatizaciones.

# Run now's tooltip and refusal: another Machine runs automations. $machine is it.
automations-held-elsewhere = Solo se ejecuta en { $machine }.
automations-held-repository-unreadable = { $machine } no puede leer el remoto de git de este repositorio. Revisa allí el clon.
automations-held-unknown-work = En { $machine } sigue abierto el espacio de trabajo { $workspace } de una recogida, y allí no se puede leer qué incidencias tiene. Archiva ese espacio de trabajo o vuelve a clonar su repositorio si falta.

# The same, and a switch's tooltip: no Machine is chosen.
automations-held-none = Elige antes qué equipo ejecuta las automatizaciones.

# Run now's tooltip and refusal: the selected Machine waits. $stopping are the names.
automations-held-waiting = Esperando a que se detenga { $stopping }.

# Run now's tooltip and refusal: the Machine hasn't asked its Fleet yet.
automations-held-asking = Primero consulta a la flota. Inténtalo de nuevo en un momento.

# Run now's tooltip and refusal: the Machine is leaving its Fleet.
automations-held-leaving = Este equipo está saliendo de su flota.

# Run now's tooltip and refusal, the selected Machine's row and the Fleet's card: members don't admit it. $machine is the selected one, $machines the members.
automations-held-turned-away = { $machine } no es admitido por { $machines }, así que no inicia ninguna automatización. Comprueba en { $machines } si { $machine } se quitó de la flota. Un equipo que no vaya a volver se puede quitar de la flota.

# The daemon refused: the selection changed while the question was open.
automations-failure-selection-changed = La elección cambió entretanto, así que no se hizo nada.

# The daemon refused: the key names no member.
automations-failure-not-a-member = Ese equipo ya no está en tu flota.

# Why nothing starts: $repository, on $machine, takes the same issues. $source is the kind of what they share and $name its name.
automations-held-shared = { $source ->
        [linear-team] { $repository } en { $machine } toma incidencias del mismo equipo de Linear, { $name }. Ambos tienen que ejecutarse en un solo equipo de tu flota.
        [linear-project] { $repository } en { $machine } toma incidencias del mismo proyecto de Linear, { $name }. Ambos tienen que ejecutarse en un solo equipo de tu flota.
        [kaneo] { $repository } en { $machine } toma incidencias del mismo proyecto de Kaneo, { $name }. Ambos tienen que ejecutarse en un solo equipo de tu flota.
       *[forge] { $repository } en { $machine } también toma incidencias de { $name }. Ambos tienen que ejecutarse en un solo equipo de tu flota.
    }
