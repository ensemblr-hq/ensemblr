## Words for moving a Workspace to another Environment (phase 19, part C4): the dialog, the progress on a row or card, History's moved-away row, the banner of a Move that waits, and what each refusal says.

# The menu's and palette's label.
moving-move-to = Trasladar a…
# The dialog's title.
moving-title = Trasladar { $workspace }
# What a Move does, under the title.
moving-body = Se trasladan los archivos, los commits sin enviar y las sesiones. Cuando lleguen al destino, se archivará esta copia.
# Above the list of Environments.
moving-move-target = Trasladar a
# A greyed row's second line.
moving-unreachable = Sin conexión por ahora
# While the check runs.
moving-checking = Comprobando qué se puede trasladar entre este equipo y { $machine }…
# The check itself failed.
moving-check-failed = No se pudo comprobar este espacio de trabajo.
# What stays behind.
moving-stays = Las terminales abiertas se cierran. Los archivos que git ignora no se trasladan y se eliminan de este equipo, salvo .context, que se traslada, y los que cubre «Archivos para copiar», que se conservan aquí con el espacio de trabajo archivado.
# The confirm button.
moving-confirm = Trasladar a { $machine }
# The confirm button before a target is checked.
moving-confirm-plain = Trasladar
# Over a list of what is running.
moving-busy-title = Espera a que termine lo siguiente:
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-turn = Hay un turno en curso en { $session }.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-queued = { $count ->
        [one] Hay { $count } mensaje en espera en { $session }.
       *[other] Hay { $count } mensajes en espera en { $session }.
    }
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-run-script = El script { $name } está en ejecución.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it. Case: setup.
moving-busy-setup = El script de configuración está en ejecución.
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-job = { $label } está en la cola de ejecución.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-signed-in = { $name } no tiene una sesión iniciada en { $machine }. Sus sesiones aún no pueden continuar allí.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-installed = { $name } no está instalado en { $machine }. Sus sesiones aún no pueden continuar allí.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-no-models = { $name } no tiene ningún modelo disponible en { $machine }. Sus sesiones aún no pueden continuar allí.
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-unsupported = { $name } no funciona en { $machine }. Sus sesiones aún no pueden continuar allí.
# How much moves.
moving-size = Se trasladarán unos { $size }.
# The Move is over what one carries, and what is largest.
# Same as English.
moving-too-large-part = { $name } ({ $size })
# The Move is over what one carries, and what is largest.
moving-too-large = Este espacio de trabajo ocupa { $size } y supera el límite de { $limit } por traslado.
# The Move is over what one carries, and what is largest.
moving-too-large-parts = Este espacio de trabajo ocupa { $size } y supera el límite de { $limit } por traslado. Lo que más ocupa: { $parts }. Libera espacio y vuelve a intentarlo.
# The Project has no remote.
moving-no-remote = Este proyecto no tiene repositorio remoto, así que no se puede clonar en { $machine }.
# A Move's step, on a row or card, after "Moving to {machine}".
moving-checking-step = Comprobando
# Cloning the Project there.
moving-cloning-step = Clonando el proyecto
# Writing the package.
moving-packing-step = Empaquetando
# Unpacking on the target.
moving-unpacking-step = Desempaquetando
# The commit point.
moving-finishing-step = Archivando aquí
# The last step.
moving-committing-step = Activando
# Sending, with a percentage.
moving-sending-step = Enviando { $percent } %
# A row's and card's progress line.
moving-moving-to = Trasladando a { $machine } · { $step }
# A sidebar row's shorter line: the step is in its tooltip.
moving-moving-short = Trasladando a { $machine }…
# The Cancel icon's tooltip.
moving-cancel-tip = Cancelar el traslado
# History's line on the copy a Move left.
moving-moved-to = Trasladado a { $machine }
# What Restore asks of a moved-away copy.
moving-restore-ask = { $workspace } ahora está en { $machine }. ¿Quieres restaurar también esta copia?
# The question's confirm button.
moving-restore-anyway = Restaurar esta copia
# A Move that archived here and waits for the target.
moving-waiting = Esperando a que { $machine } termine el traslado
# The banner's button.
moving-retry = Reintentar
# History's short line for a Move that waits on its target; the machine is in its tip.
moving-waiting-short = Traslado en espera
# A finished arrival's toast.
moving-finished = Terminó el traslado de { $workspace } a { $machine }
# A Move that came through.
moving-moved = Se trasladó { $workspace } a { $machine }
# A Move the user cancelled.
moving-cancelled = Se detuvo el traslado de { $workspace }. Sigue aquí tal como estaba.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-moving = Ya se está trasladando { $workspace }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-not-live = { $workspace } está inactivo y no se puede trasladar.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-same-environment = { $workspace } ya está en { $machine }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-disk-full = { $machine } necesita { $needed } libres para el traslado y tiene { $free }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-already-here = { $workspace } ya está activo en { $machine }.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-diverged = La rama { $branch } en { $machine } tiene commits que faltan en este espacio de trabajo. No se trasladó nada.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-checked-out = La rama { $branch } está activa en { $display } en { $machine }. No se trasladó nada.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-base-missing = { $machine } no pudo obtener un commit del que depende este espacio de trabajo. No se trasladó nada. Comprueba que { $machine } tenga acceso al repositorio remoto del proyecto y que el commit siga allí. Después, vuelve a intentarlo.
# What a refusal says, for the dialog's alert and the failure toast. Case: expired.
moving-refused-expired = El traslado tardó demasiado y se interrumpió. No se trasladó nada.
# What a refusal says, for the dialog's alert and the failure toast. Case: hash-mismatch.
moving-refused-hash-mismatch = Los archivos cambiaron durante el traslado. No se trasladó nada. Vuelve a intentarlo.
# What a refusal says, for the dialog's alert and the failure toast. Case: out-of-order-unknown-committed.
moving-refused-out-of-order-unknown-committed = Los equipos no coincidieron en el estado del traslado. No se trasladó nada. Vuelve a intentarlo.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-names-collide = { $machine } no puede distinguir { $first } de { $second }. No se trasladó nada. Cambia el nombre de uno de los archivos y vuelve a intentarlo.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-has-child-worktrees = { $workspace } tiene árboles de trabajo secundarios. Fusiónalos con la raíz o descártalos antes de trasladarlo.
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-failed = Falló el traslado: { $reason }. No se trasladó nada.

# What a busy Workspace names when the Session has no name: used in the lines that say where a turn runs or messages wait.
moving-busy-a-session = una sesión

# What a Move's check says for a destination whose name isn't known yet, inside a sentence.
moving-the-target = este destino
