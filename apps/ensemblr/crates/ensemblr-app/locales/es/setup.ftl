## Setup: each check's name, its pill and problem, its fix buttons, the footer's rollup, and the wizard's two project dialogs (Clone GitHub repo, Create Project).

# A setup check's name, in Setup, Diagnostics and the wizard.
# Same as English.
setup-name-config = config.json
setup-name-store = Almacenamiento de Ensemblr
setup-name-root = Carpeta raíz
setup-name-shell = Shell de inicio de sesión
setup-name-keyring = Llavero
# Same as English.
setup-name-git = Git
setup-name-forge-installed = { $forge ->
    [gitlab] CLI de GitLab
   *[other] CLI de GitHub
}
setup-name-forge-signed-in = { $forge ->
    [gitlab] Inicio de sesión en GitLab
   *[other] Inicio de sesión en GitHub
}
# Same as English.
setup-name-linear = Linear

# The name of Ensemblr's built-in test agent, shown where a Harness is named.
setup-harness-fake = Agente de prueba

# A check's state, as its pill says it. Keep each pill short.
setup-state-pending = Sin comprobar
setup-state-running = Comprobando
setup-state-passed = Listo
setup-state-failed = Requiere solución

# A check's problem in a pill's few words, the same in Setup, Diagnostics and the wizard. Keep each short.
setup-word-config-unparseable = No se puede leer
setup-word-root = No se puede usar
setup-word-root-shared = Carpeta en uso
setup-word-shell-fallback = PATH predeterminado
setup-word-low-disk = Poco espacio libre
setup-word-keyring-unavailable = Sin respuesta
setup-word-keyring-fallback = Guardado en un archivo
setup-word-not-installed = Sin instalar
setup-word-git-old = Demasiado antigua para árboles de trabajo
setup-word-too-old = Demasiado antigua
setup-word-not-signed-in = Sin sesión iniciada
setup-word-not-connected = No conectado
setup-word-linear-reconnect = Hay que volver a iniciar sesión
setup-word-timed-out = No respondió
setup-word-exited = Falló

# A Harness check's problem in a pill's few words. Keep each short.
setup-word-harness-not-executable = No se puede ejecutar
setup-word-harness-version-unreadable = Versión desconocida
setup-word-harness-no-models = Sin modelos

# A Harness that runs on a version older than any Ensemblr was tested with: muted, the same words in Setup, Diagnostics and Settings › Harnesses.
setup-untested = Funciona · versión sin probar

# The tooltip of the small mark beside a Harness whose version is newer than any Ensemblr was tested with. Reassuring: the Harness is Ready.
setup-newer = Esta versión es más reciente que las probadas con Ensemblr. Debería funcionar con normalidad, aunque es posible que Ensemblr no admita por completo algunas funciones nuevas.

# A Harness that answered but whose models couldn't be read, under its name in Setup and on the onboarding card.
setup-models-unreadable = Respondió, pero Ensemblr no pudo leer sus modelos.
# The pill of that Harness: quiet, as the footer says it. Keep it short.
setup-models-unreadable-state = No se pudieron leer los modelos
# What Check again does for it, the line after that sentence.
setup-models-unreadable-next = «Volver a comprobar» le vuelve a pedir sus modelos.

# The line over a sign-in command for a Workspace on another Environment, whose daemon this computer's Sign in can't reach. $environment is the Environment's name.
setup-run-on = Ejecuta esto en { $environment }:

# What a check that passed found, when it says nothing else.
setup-passed-config = Se leyó sin problemas.
setup-passed-store = Abierto.
setup-passed-root = Ensemblr puede guardar aquí sus clones y espacios de trabajo.
setup-passed-shell = Todos los agentes reciben el PATH de tu shell de inicio de sesión.
setup-passed-keyring = Los secretos se guardan en el llavero del sistema.
setup-passed-installed = Instalado.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-passed-forge-signed-in = { $forge ->
    [gitlab] Sesión iniciada en GitLab.
   *[other] Sesión iniciada en github.com.
}
setup-passed-harness = Instalado y con sesión iniciada.
setup-passed-linear = Conectado.

# What a pending check waits for.
setup-pending-later = Disponible en una versión posterior.
setup-pending-not-checked = Aún sin comprobar.

# What a check that warns or fails found. $line and $column say where config.json stopped reading.
setup-problem-config-unparseable = Hay un error de sintaxis en config.json en la línea { $line }, columna { $column }. Ensemblr usa la última copia válida hasta que lo corrijas.
# $dirs names the managed folders, such as "repos/ and workspaces/"; $count is how many there are.
setup-problem-root-shared = { $dirs } { $count ->
    [one] ya contiene
   *[other] ya contienen
} archivos. Es posible que otra copia de Ensemblr use esta carpeta.
setup-problem-shell-fallback = No se pudo leer el PATH de tu shell de inicio de sesión. Los agentes reciben el de Ensemblr.
# $free is a size such as "1.5 GB".
setup-problem-low-disk = Solo quedan { $free } libres donde Ensemblr almacena sus datos.
setup-problem-keyring-unavailable = El llavero del sistema no responde.
setup-problem-keyring-fallback = Los secretos se guardan en un archivo de Ensemblr, según tu elección.
# $version is the installed Git version; $major and $minor the oldest one that works.
setup-problem-git-old = Git { $version } es anterior a { $major }.{ $minor }. Los árboles de trabajo secundarios no se pueden fusionar con la raíz.
setup-problem-git-missing = Git no está instalado. Ensemblr lo necesita para los espacios de trabajo.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-missing = { $forge ->
    [gitlab] La CLI de GitLab, glab, no está instalada. Es necesaria para usar solicitudes de fusión.
   *[other] La CLI de GitHub, gh, no está instalada. Es necesaria para usar pull requests.
}
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-signed-out = { $forge ->
    [gitlab] La CLI de GitLab no tiene una sesión iniciada. Inicia sesión para usar solicitudes de fusión.
   *[other] La CLI de GitHub no tiene una sesión iniciada. Inicia sesión para usar pull requests.
}
# $hosts lists the GitLab hosts a Project needs glab to be signed in to, such as "gitlab.com, git.acme.dev".
setup-problem-glab-signed-out-hosts = La CLI de GitLab no tiene una sesión iniciada en { $hosts }. Las solicitudes de fusión de allí no funcionarán hasta que la tenga.
# $minimum is the oldest glab version that works, such as 1.122.0.
setup-problem-glab-old = glab es anterior a { $minimum }, la primera versión con la que Ensemblr puede leer quién tiene la sesión iniciada. Actualízala con Homebrew o desde la página de instalación de GitLab.
setup-problem-linear-not-connected = No hay ninguna cuenta de Linear conectada.
setup-problem-linear-reconnect = { $count ->
    [one] Hay que volver a conectar { $count } cuenta de Linear.
   *[other] Hay que volver a conectar { $count } cuentas de Linear.
}
setup-problem-timed-out = No respondió en 10 segundos.
# $status is the exit status of the check's command.
setup-problem-exited = El comando de comprobación falló con el estado { $status }.
setup-problem-exited-unknown = No se pudo ejecutar la comprobación.

# A Harness check's problem, as a sentence.
setup-harness-problem-not-installed = Sin instalar.
# $path is where Ensemblr looked for the program.
setup-harness-problem-not-executable = No se puede ejecutar { $path }.
setup-harness-problem-version-unreadable = Se ejecutó sin indicar su versión.
setup-harness-problem-not-signed-in = Sin sesión iniciada.
setup-harness-problem-no-models = No ofrece ningún modelo que Ensemblr pueda ejecutar.
setup-harness-problem-probe-timed-out = No respondió a tiempo.
setup-harness-problem-untested = La versión { $version } aún no se ha probado con Ensemblr.

# A Harness older than Ensemblr can run, under its name. version: the oldest that works.
setup-harness-problem-too-old = Ensemblr necesita la versión { $version } o una posterior.

# The managed folders, named, when there are none.
setup-managed-none = La carpeta
# The managed folders, named, when there are two or more. $rest is the earlier names joined by commas, $last the final name.
setup-managed-list = { $rest } y { $last }

# A fix's button: runs a command the user copies. Keep it short.
setup-fix-run-in-terminal = Ejecutar en una terminal
# Says where a sign-in's terminal opened. $workspace is the Workspace's name.
setup-fix-terminal-started = Abre el panel inferior de «{ $workspace }» para terminar de iniciar sesión.
# A fix's button: opens a page of instructions. Keep it short.
setup-fix-open-instructions = Abrir instrucciones
# A fix's button; $pane is a Settings pane's name. Keep it short.
setup-fix-open-pane = Abrir { $pane }
# A fix's button: opens config.json in the editor. Keep it short.
setup-fix-open-config = Abrir config.json
# A fix's button: picks a program from disk. Keep it short.
setup-fix-choose-program = Elegir programa
# A fix's button: picks another root folder. Keep it short.
setup-fix-choose-root = Elegir otra carpeta

# The toast after a fix's command was copied.
setup-copied = Se copió. Ejecútalo en una terminal y vuelve a comprobar.
# Runs one check again. Keep it short.
setup-retry = Volver a comprobar
# Diagnostics' one button that runs every check again. Keep it short.
setup-check-all = Volver a comprobar todo
# Under a command a fix offers.
setup-run-then-check = Ejecuta esto en una terminal y elige «Volver a comprobar»:

# A fact under a check: a version. $version is the version number.
setup-fact-version = Versión { $version }
# A fact under a check: the account a tool is signed in as.
setup-fact-account = Sesión iniciada como { $account }
# One GitLab account in a signed-in row. $user is the login, $host the host such as gitlab.com.
setup-fact-host-account = { $user } en { $host }
# A GitLab host glab is signed in to when it didn't say the user. $host is the host.
# Same as English.
setup-fact-host = { $host }
# A GitLab host whose token comes from the environment. $host is the host, $variable the variable's name, such as GITLAB_TOKEN.
setup-fact-host-environment = { $host }, de { $variable }
# The same with the login. $user is the login.
setup-fact-host-account-environment = { $user } en { $host }, de { $variable }

# A size in bytes; $value is a whole number.
# Same as English.
setup-bytes-plain = { $value } bytes
# A size in a larger unit; $value is a number such as 15 or 1.5, $unit is KB, MB, GB or TB.
# Same as English.
setup-bytes-unit = { $value } { $unit }

# The footer popover's setup line while checks run.
setup-summary-checking = Comprobando configuración…
# The footer popover's setup line when everything is fine.
setup-summary-ready = Configurado y listo
# The footer popover's setup line when something deserves a look.
setup-summary-looking = { $count ->
    [one] Listo, con { $count } detalle por revisar
   *[other] Listo, con { $count } detalles por revisar
}
# The footer popover's setup line when no agent works.
setup-summary-not-ready = Aún no hay ningún agente listo

# The popover's heading over the checks.
setup-heading = Configuración inicial
# Opens Settings → Diagnostics.
setup-open-diagnostics = Abrir diagnóstico
# Opens Settings.
setup-settings = Configuración

# The toast after the diagnostics bundle was copied. $path is where it was saved.
setup-bundle-copied = Se copió el paquete de diagnóstico. Está guardado en { $path }.
# Shows the saved bundle in its folder.
setup-show-in-folder = Mostrar en carpeta

## The wizard's project dialogs (phase 15 §1.6).

# Its Location row.
setup-location = Ubicación
# Where a clone or a new project goes when no folder was chosen and the root isn't known yet.
setup-default-folder = Carpeta repos de Ensemblr
# Picks another folder. Keep it short.
setup-browse = Explorar
# The clone dialog's confirm button. Keep it short.
setup-clone = Clonar repositorio
# Its confirm button while the clone runs. Keep it short.
setup-cloning = Clonando…
# The clone dialog closed while its clone runs.
setup-clone-goes-on = Clonación en curso. El primer espacio de trabajo se abrirá cuando termine.
# Create project closed while the Project is made.
setup-create-goes-on = Creación del proyecto en curso. El primer espacio de trabajo se abrirá cuando esté listo.
# Recent repos while the daemon is away.
setup-recent-offline = Tus repositorios aparecerán aquí cuando Ensemblr vuelva a conectarse.
# The row that clones what was typed. $repository is the text typed.
setup-clone-typed = Clonar { $repository }
# The pill of a private repository. Keep it short.
setup-private = Privado

# Quick start's title.
setup-quick-start-title = Crear proyecto
# Quick start's one line.
setup-quick-start-note = Crea una carpeta local e inicializa un repositorio Git nuevo.
# Its name field's label.
setup-name = Nombre del proyecto
# The name field's placeholder.
setup-name-placeholder = mi-proyecto-nuevo
# Its parent folder row.
setup-parent = Carpeta superior
# The Environment picker's tooltip in the flows that add a Project.
setup-environment-tip = Elige el equipo donde se guardará el proyecto
# Quick start's line when asking `gh` for the owners failed. $why is the reason `gh` gave.
setup-kept-local = Se queda en este equipo: { $why }
# Its confirm button. Keep it short.
setup-create = Crear
# The Create button while the repository is made. Keep it short.
setup-creating = Creando…
# Why an organization can't take a new repository: no access. Keep it short.
setup-blocked-no-access = Sin acceso
# Why an organization can't take a new repository: only owners may. Keep it short.
setup-blocked-owners-only = Solo propietarios
# A GitHub account the user owns, among the owners. $login is the account.
setup-owner-you = { $login } (tú)

# A fact under a forge CLI's check: its git protocol, https or ssh. $protocol is it in capitals.
setup-fact-git-protocol = Protocolo de Git { $protocol }

# Same as English.
setup-name-kaneo = Kaneo
setup-passed-kaneo = Conectado
setup-word-kaneo-reconnect = Debes volver a conectar
setup-word-kaneo-spec-refused = Especificación rechazada
setup-word-kaneo-unreachable = Inaccesible
setup-word-kaneo-key-ambiguous = Clave ambigua
setup-problem-kaneo-not-connected = Kaneo es opcional. Conecta una cuenta en Ajustes › Integraciones.
setup-problem-kaneo-reconnect = Vuelve a conectar Kaneo en Ajustes › Integraciones.
setup-problem-kaneo-spec-refused = Faltan operaciones API. Compatible desde v2.29.3.
setup-problem-kaneo-unreachable = No se pudo acceder a Kaneo. Comprueba la dirección.
setup-problem-kaneo-key-ambiguous = Varios proyectos de Kaneo tienen la clave { $key }. Elige el que quieras en Ajustes › { settings-rows-repository } › { settings-pane-issues }.
