## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = Pasar desde Ensemblr 0.2

# Closes the review.
cutover-close = Ahora no

# Copies the review as a text report.
cutover-copy-report = Copiar informe

# Button that runs the reviewed plan.
cutover-run = Aplicar

# Leaves a review with nothing left to run.
cutover-done = Listo

# Shown while the old installation is scanned.
cutover-scanning = Comprobando la instalación existente…

# Shown while the plan runs.
cutover-applying = Añadiendo…

# Headline when the plan is ready.
cutover-ready = Listo para añadir

# Explains the ready plan.
cutover-ready-detail = Revisa el plan antes de aplicarlo. Si algo cambia, revisa el nuevo plan antes de continuar.

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 sigue abierto

# Explains the blocked state.
cutover-blocked-detail = Cierra Ensemblr 0.2 y vuelve a comprobarlo.

# Headline when there is nothing to move.
cutover-empty = No hay nada que añadir

# Explains the empty state.
cutover-empty-detail = Puedes aplicar este plan para finalizar la revisión de esta carpeta.

# Headline when the scan failed.
cutover-failed = Ensemblr no pudo completar la revisión

# Headline after the plan ran.
cutover-applied = Revisión completada

# Headline when everything was already moved.
cutover-repeated = No se adoptaron proyectos, espacios de trabajo ni sesiones nuevos.

# Button that scans again.
cutover-try-again = Volver a comprobar

# Why a ready plan can't run yet, beside its button.
cutover-only-release = Solo una copia instalada de Ensemblr puede hacerlo.

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = Esperando al servicio en segundo plano de Ensemblr.

# Summary row label.
cutover-projects = Proyectos

# Summary row label.
cutover-workspaces = Espacios de trabajo

# Summary row label.
cutover-sessions = Sesiones que se pueden reanudar

# Summary row label: items left behind.
cutover-skipped = Se conserva en Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = No se incorpora

# A row's verdict before a run: the item will be moved.
cutover-adopt = Se añadirá

# A row's verdict once cutover ran.
cutover-adopted = Añadido

# A row's verdict: the item is already here.
cutover-already-present = Ya presente

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = Se añadieron { $projects } { $projects ->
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

# Heading for confirming the suggested root folder.
cutover-root-title = Confirma la carpeta raíz

# Why the folder needs confirmation.
cutover-root-detail = Confirma la carpeta que usa Ensemblr 0.2. Si eliges otra, 0.2 seguirá usando la ubicación anterior.

# Explains why the folder picker is unavailable.
cutover-environment-root = Una variable de entorno define esta carpeta.

# What Apply changes and what to close before continuing.
cutover-before-apply = Los cambios empiezan al seleccionar Aplicar. Ensemblr deja intactos la base de datos de 0.2 y los archivos de tus espacios de trabajo. Cierra Ensemblr 0.2 antes de continuar.

# Explains which root Ensemblr uses after Apply.
cutover-root-after-apply = Después de aplicar el plan, Ensemblr usará esta carpeta como raíz, aunque no haya nada que importar.
cutover-fixed-root-recovery = Ensemblr no puede usar esta carpeta raíz. Cambia la variable de entorno que la define y reinicia Ensemblr y su servicio en segundo plano.

# Confirms the proposed folder and checks it.
cutover-confirm-root = Confirmar carpeta

# Opens the folder picker.
cutover-change-root = Elegir otra carpeta

# Returns to the root selection step.
cutover-review-root = Cambiar carpeta

# The proposed folder does not exist.
cutover-root-missing = Ensemblr no encontró esta carpeta. Restáurala antes de confirmarla.

# The confirmed folder was replaced during Apply.
cutover-root-changed = Esta carpeta se sustituyó durante la aplicación.

# Some evidence about the old installation could not be read.
cutover-evidence = Ensemblr no pudo comprobar parte de la instalación de 0.2. Confirma la carpeta para ver qué se puede adoptar.

# Recovery when some of the requested changes may already be in place.
cutover-review-again = Es posible que ya se hayan aplicado algunos cambios. Puedes volver a comprobarlo y revisar un nuevo plan con seguridad.
cutover-root-interrupted = Es posible que ya se hayan aplicado algunos cambios. Confirma la carpeta y revisa el nuevo plan. Cierra Ensemblr 0.2 antes de continuar. Su base de datos y los archivos de tus espacios de trabajo se conservan intactos.

# Opens the confirmation for turning off future offers.
cutover-decline = No volver a ofrecer

# Heading of the permanent decline confirmation.
cutover-decline-title = ¿Dejar de ofrecer esta revisión?

# Explains how to open the review manually after declining.
cutover-decline-detail = Puedes abrirla desde el menú de la aplicación o la paleta de comandos con «Pasar desde Ensemblr 0.2…».

# Turns off future offers.
cutover-decline-confirm = No volver a ofrecer

# Closes the permanent decline confirmation.
cutover-cancel = Cancelar

# Heading of the settings section.
cutover-settings = Configuración

# The same settings file is already in use.
cutover-settings-shared = Ambas versiones usan el mismo archivo de configuración. Tu configuración actual ya se aplica.
cutover-settings-source = Archivo de configuración de Ensemblr 0.2
cutover-settings-destination = Archivo de configuración de esta versión

# Explains why imported executable settings need review.
cutover-settings-run-later = Los scripts, comandos y rutas de ejecutables que importes se pueden ejecutar más adelante. Comprueba sus valores antes de aplicar el plan.

# Heading for settings that will be imported.
cutover-settings-imported = Configuración que se importará

# Heading for settings already set in the destination.
cutover-settings-kept = Configuración ya establecida

# Heading for settings the plan will skip.
cutover-settings-skipped = Configuración que se omitirá

# A managed setting needs separate setup.
cutover-settings-managed = Ajuste administrado. Configúralo por separado en esta versión.

# This version cannot use the value.
cutover-settings-invalid = Esta versión no admite este valor.

# An existing setting conflicts with the proposed value.
cutover-settings-conflict = Entra en conflicto con un ajuste en uso.

# Counts of Projects, Workspaces and resumable Sessions found.
cutover-found-summary = { $projects } { $projects ->
        [one] Proyecto
       *[other] Proyectos
    } · { $workspaces } { $workspaces ->
        [one] Espacio de trabajo
       *[other] Espacios de trabajo
    } · { $sessions } { $sessions ->
        [one] sesión que se puede reanudar
       *[other] sesiones que se pueden reanudar
    }

# Counts by outcome before or after Apply.
cutover-outcome-summary = { $adopt } { $tense ->
        [applied] { $adopt ->
            [one] añadido
           *[other] añadidos
        }
       *[review] por añadir
    } · { $present } ya presentes · { $skipped } en 0.2 · { $omitted } sin incorporar{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } tipo adicional sin incorporar, cantidad desconocida
       *[other] { " · " }{ $unknown } tipos adicionales sin incorporar, cantidades desconocidas
    }

# Heading for settings imported by Apply.
cutover-settings-imported-done = Configuración importada

# Heading for settings skipped by Apply.
cutover-settings-skipped-done = Configuración omitida
