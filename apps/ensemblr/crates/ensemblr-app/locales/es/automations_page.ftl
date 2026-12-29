automations-page-add = Añadir
automations-page-add-pickup = Recogida de incidencias…
automations-page-add-command = Comando programado…
automations-page-add-pickup-button = Añadir recogida de incidencias
automations-page-add-command-button = Añadir comando programado
automations-page-add-own = O añade lo tuyo
automations-page-factory = Configurar la factoría
automations-page-add-factory = Configurar la factoría
automations-page-factory-button = Configurar
automations-page-factory-body = Los agentes clasifican tus incidencias y abren un pull request por cada una que esté lista. Al configurarlo se abre un chat en un espacio de trabajo nuevo con el mensaje ya escrito: envíalo, fusiona la rama y activa aquí las recogidas.
automations-page-creating = Creando el espacio de trabajo…
automations-page-runs-on = Se ejecuta en
automations-page-use-default = Usar el predeterminado ({ $machine })
automations-page-not-cloned-there = No está clonado allí
automations-page-change-default = Cambiar el predeterminado…
automations-page-line-follows = Usa tu equipo predeterminado. Puedes elegir otro solo para este repositorio.
automations-page-line-own = Elegido solo para este repositorio. Tu predeterminado es { $machine }.
automations-page-line-own-alone = Elegido solo para este repositorio.
automations-page-line-no-remote = Sin un remoto de git, este repositorio usa siempre el predeterminado.
automations-page-line-no-remote-elsewhere = Sin un remoto de git, este repositorio usa siempre el predeterminado. { $machine } no lo tiene, así que no se ejecuta nada.
automations-page-line-same-issues = { $first } y { $second } toman las mismas incidencias, pero { $second } se ejecuta en { $machine }. No empieza nada nuevo hasta que ambos se ejecuten en el mismo equipo.
automations-page-line-stopping-shared = { $count ->
        [one] Empieza en { $to } cuando { $from } haya terminado su trabajo en incidencias que este repositorio comparte.
       *[other] Empieza en { $to } cuando { $from } hayan terminado su trabajo en incidencias que este repositorio comparte.
    }
automations-page-line-no-fleet = Se ejecuta en este equipo.
automations-page-line-outside = { $machine } no está en tu flota. Ejecuta lo que actives aquí, elijas lo que elijas para los demás.
automations-page-line-none = No hay equipo elegido, así que no se ejecuta nada.

# Under Runs on: the Machine the user chose for this repository alone was removed from the Fleet.
automations-page-line-removed = El equipo elegido para este repositorio ya no está en tu flota. Elige otro.
automations-page-line-unreachable = No se puede conectar con { $machine }. Puede que siga ejecutando automatizaciones.
automations-page-line-outdated = { $machine } necesita actualizar Ensemblr para poder ejecutar esto.
automations-page-line-stopping = { $count ->
        [one] Empieza en { $to } cuando { $from } termine su trabajo aquí.
       *[other] Empieza en { $to } cuando { $from } terminen su trabajo aquí.
    }
automations-page-line-asking = { $machine } pregunta primero a la flota y luego empieza.
automations-page-line-not-cloned = Este repositorio no está en { $machine }. Crea allí un espacio de trabajo para clonarlo.
automations-page-new-workspace = Nuevo espacio de trabajo
automations-page-issues-from = Incidencias de
automations-page-edit-in-issues = Editar en Incidencias
# Same as English.
automations-page-source = { $names } · { $tracker }
automations-page-pickups = Recogidas de incidencias
automations-page-commands = Comandos programados
automations-page-marked = Incidencias marcadas como { $marker }
automations-page-not-merged = Sin fusionar. Haz commit y fusiona { $workspace } y actívala.
automations-page-open = Abrir { $workspace }
automations-page-off = Desactivada. Actívala para ejecutarla.
automations-page-off-no-machine = Desactivada. Elige antes un equipo.
automations-page-off-connecting = Desactivada. Conectando con { $machine }.
automations-page-off-unreachable = Desactivada.
automations-page-off-outdated = Desactivada. { $machine } necesita una actualización.
automations-page-off-not-cloned = Desactivada. Este repositorio no está en { $machine }.
automations-page-command-changed = El comando cambió. Revísalo y actívala.
automations-page-prompt-changed = Cambió el estado o el prompt. Revísalo y actívala.
automations-page-links-changed = Cambiaron los vínculos de incidencias. Revísalos arriba y actívala.
automations-page-repository-changed = El repositorio cambió. Revísalo y actívala.
automations-page-no-machine = No hay equipo elegido.
automations-page-connecting = Conectando con { $machine }.
automations-page-unreachable = No se puede conectar con { $machine }.
automations-page-outdated = { $machine } necesita una actualización.
automations-page-waiting = Esperando la parada de { $machines }.
automations-page-held = En espera: consulta «Se ejecuta en».
automations-page-not-cloned = Este repositorio no está en { $machine }.
automations-page-signed-out = { $machine } no ha iniciado sesión en { $tracker }.
automations-page-signed-out-command = { $machine } no ha iniciado sesión en { $tracker }. Ejecuta esto en { $machine }:
automations-page-connect = Conectar { $tracker }
automations-page-cli-missing = { $cli } no está instalado en { $machine }.
automations-page-install-cli = Instalar { $cli }
automations-page-no-source = No hay incidencias que tomar: no hay nada vinculado.
automations-page-link-issues = Vincular incidencias
automations-page-unknown-marker = Ningún estado ni etiqueta se llama { $marker }.
automations-page-failed = Falló hace { $ago }.
automations-page-failed-exit = Falló hace { $ago }: salida { $code }.
automations-page-failed-reason = Falló hace { $ago }: { $reason }
automations-page-running = En ejecución desde hace { $span }.
automations-page-started = Hace { $ago }: { $count ->
    [one] { $count } iniciada
   *[other] { $count } iniciadas
}
automations-page-none-ready = Hace { $ago }: ninguna incidencia lista
automations-page-checked = Hace { $ago }: revisado para archivar
automations-page-next = Siguiente en { $span }
automations-page-edit = Editar…
automations-page-show-run = Ver ejecución
automations-page-runs = Ejecuciones…
automations-page-took = Duró { $span }
automations-page-remove-body = Esto la quita del settings.toml de { $workspace }. Sigue ejecutándose hasta que se fusione esa rama.
automations-page-remove-body-new = Esto la quita del settings.toml en un espacio de trabajo nuevo. Sigue ejecutándose hasta que se fusione esa rama.
automations-page-form-command-title = Añadir un comando programado
automations-page-form-command = Comando
automations-page-form-timeout = Se detiene tras
automations-page-form-save-in = Guardar en
automations-page-form-new-workspace = Nuevo espacio de trabajo
automations-page-form-next = Siguiente: haz commit y fusiona esa rama; después, actívala aquí.
automations-page-form-next-in = Siguiente: haz commit y fusiona { $workspace }; después, actívala aquí.
automations-page-form-again = Siguiente: haz commit y fusiona esa rama; después, vuelve a activarla aquí. Hasta entonces sigue desactivada.
automations-page-form-again-in = Siguiente: haz commit y fusiona { $workspace }; después, vuelve a activarla aquí. Hasta entonces sigue desactivada.
automations-page-problem-command = Escribe un comando.
automations-page-problem-timeout = Escribe un número entero y s, m o h, como 1h.
automations-page-busy = Se está creando un espacio de trabajo de este repositorio. Prueba de nuevo en un momento.
# In Edit, when the merged block changed under the dialog.
automations-page-form-base-changed = { $name } cambió en la rama base después de que abrieras esto. No se ha guardado nada. Guarda otra vez para reemplazar ese cambio por tu versión.
# In Edit, when the Workspace saved in holds neither the merged block nor the one shown.
automations-page-form-other-block = { $workspace } tiene otra versión de { $name }. No se ha guardado nada. Guarda en Nuevo espacio de trabajo.
# After Remove or Keep, when its Workspace went meanwhile.
automations-page-target-gone = { $workspace } se archivó o se eliminó, así que no se cambió nada.
automations-page-at-once = Incidencias a la vez
automations-page-at-once-line = Cuántas incidencias de un repositorio atiende un equipo.
automations-page-repositories = Repositorios
automations-page-cant-run = No se puede ejecutar. { $cause }
automations-page-failing = Fallando
automations-page-at-work = { $count } en curso
automations-page-turned-off = Desactivadas
automations-page-idle = Inactivas
automations-page-missing = No se puede conectar con { $machines }. Faltan los repositorios que solo están ahí.
automations-page-none = Ningún repositorio tiene automatizaciones todavía.
automations-page-none-hint = Añade una en la página Automatizaciones de un repositorio.
automations-page-runs-title = Ejecuciones de { $name }
automations-page-runs-reading = Leyendo las ejecuciones…
automations-page-runs-kept = Se conservan las últimas 50 ejecuciones.
automations-page-runs-log = Ver registro
automations-page-today = Hoy
automations-page-yesterday = Ayer
automations-page-runs-span = De { $from } a { $to }
automations-page-runs-empty =
    { $count ->
        [one] { $count } ejecución, ninguna incidencia lista
       *[other] { $count } ejecuciones, ninguna incidencia lista
    }
automations-page-runs-started = Iniciadas: { $count }
automations-page-runs-left-out = { $count ->
        [one] { $count } incidencia omitida
       *[other] { $count } incidencias omitidas
    }
automations-page-runs-ended = { $outcome }: { $reason }
automations-page-source-file = { $names } · { $tracker } · de `settings.toml`
automations-page-source-own = { $names } · { $tracker } · tu propia lista
automations-page-stopped = Detenida: consulta «Se ejecuta en».
automations-page-cant-run-see = No se puede ejecutar: ábrelo para ver por qué
automations-page-signed-out-skipped = { $machine } no ha iniciado sesión en { $tracker }, así que se omiten sus incidencias.
automations-page-signed-out-skipped-command = { $machine } no ha iniciado sesión en { $tracker }, así que se omiten sus incidencias. Ejecuta esto en { $machine }:
automations-page-cli-missing-skipped = { $cli } no está instalado en { $machine }, así que se omiten las incidencias de { $tracker }.
automations-page-repositories-line = Abre uno para cambiar dónde se ejecutan sus automatizaciones.
automations-page-open-automations-of = Abrir las automatizaciones de { $repository }
automations-page-show-all = Mostrar todo
automations-page-show-less = Mostrar menos
automations-page-started-of = Hace { $ago }: { $started } de { $count } iniciadas
automations-page-runs-started-of = Iniciadas: { $started } de { $count }
automations-page-shares-issues = Toma las mismas incidencias que { $repository }, que se ejecuta en { $machine }.
automations-page-form-issues-from = Incidencias de { $sources }
automations-page-form-no-source = Aún no hay incidencias vinculadas.
