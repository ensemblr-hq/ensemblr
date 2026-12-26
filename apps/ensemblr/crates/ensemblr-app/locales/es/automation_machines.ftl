## Every word about the one Machine that runs a Fleet's automations (ADR 0276): Repository → Scripts, Settings → Environments, the dialogs and the notices.

# The section of Repository → Scripts.
automation-machines-title = Dónde se ejecutan las automatizaciones

# Opens the Fleet section of Settings.
automation-machines-change = Cambiar

# Opens the Fleet section while no Machine is chosen.
automation-machines-choose = Elegir un equipo

# Over the rows. $machine is the selected Machine.
automation-machines-line-runs = Las automatizaciones se ejecutan en { $machine }, para todos los repositorios.

# Over the rows while the selected Machine waits. $machine is that one, $stopping the names it waits for, $count how many.
automation-machines-line-moving = { $count ->
    [one] Las automatizaciones pasarán a { $machine } cuando { $stopping } se haya detenido. El trabajo ya iniciado allí termina.
   *[other] Las automatizaciones pasarán a { $machine } cuando { $stopping } se hayan detenido. El trabajo ya iniciado allí termina.
}

# Over the rows while nothing is chosen.
automation-machines-line-none = No hay ningún equipo elegido, así que no se ejecuta ninguna automatización.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Necesita actualizarse

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = No accesible

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Conectando

# A row's pill: the selected Machine lacks the repository.
automation-machines-state-no-repository = Sin repositorio

# A row's pill: the Machine finishes its work before another takes over.
automation-machines-state-stopping = Deteniéndose

# A row's pill: the selected Machine waits for another to stop.
automation-machines-state-waiting = En espera

# A row's pill: the selected Machine hasn't asked its Fleet yet.
automation-machines-state-checking = Comprobando

# Under a row of another version.
automation-machines-note-older = Hasta que se actualice, puede seguir ejecutando lo que se activó allí.

# Under the selected Machine's row while it can't be reached.
automation-machines-note-nothing-runs = No se ejecuta nada hasta que vuelva.

# Under an unreachable Machine that hasn't stopped. $machine is the selected one.
automation-machines-note-waits = { $machine } lo está esperando.

# Under the selected Machine's row when it lacks the repository.
automation-machines-note-no-repository = Este repositorio no está en él. Crea allí un espacio de trabajo para clonarlo.

# Under a row that is stopping. $machine takes over.
automation-machines-note-stopping = No inicia nada nuevo. { $machine } toma el relevo cuando termine su trabajo.

# Under the selected Machine's row while it waits. $stopping are the names.
automation-machines-note-waiting = Esperando a que se detenga { $stopping }.

# Under the selected Machine's row just after it started or woke.
automation-machines-note-checking = Primero consulta a la flota y luego empieza.

# Under a Machine reached over SSH only.
automation-machines-outside = Fuera de tu flota: ejecuta lo que esté activado allí, elijas el equipo que elijas.

# Over the pane of a Machine outside the Fleet. $machine is it, $selected the selected Machine.
automation-machines-outside-selected = { $machine } no está en tu flota, así que puede ejecutar las mismas automatizaciones que { $selected }.

# The same while nothing is selected. $machine is it.
automation-machines-outside-alone = { $machine } no está en tu flota, así que ejecuta por su cuenta lo que actives aquí.

# A Machine lacks a tracker account. $tracker is Linear or Kaneo.
automation-machines-lacks-tracker = Allí no se ha iniciado sesión en { $tracker }. Conéctalo en Ajustes, Integraciones.

# A Machine lacks a forge sign-in. $forge is GitHub or GitLab; the command follows.
automation-machines-lacks-forge = Necesita iniciar sesión en { $forge } para recoger incidencias.

# The label of a Machine's limit picker.
automation-machines-limit-label = A la vez

# The limit picker's first choice.
automation-machines-limit-as-set = Según el repositorio

# What the first choice means.
automation-machines-limit-as-set-detail = Lo que indique cada repositorio

# Under the rows.
automation-machines-limit-hint = A la vez: en cuántas incidencias de un repositorio trabaja un equipo. Se aplica a todos los repositorios de ese equipo y no cambia ningún archivo.

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = No se puede acceder a { $machine }.
automation-machines-held-connecting = Conectando con { $machine }.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = Este repositorio no está en { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } necesita actualizarse.

# The notice shown once after the upgrade.
automation-machines-notice = Tus automatizaciones se han detenido: ahora una flota las ejecuta en un solo equipo.

# The notice's button.
automation-machines-notice-button = Elegir un equipo

# In "Copy settings to…".
automation-machines-copy-note = Qué automatizaciones están activadas y qué equipo las ejecuta no cambia.

# The Fleet's card.
runs-on-title = Las automatizaciones se ejecutan en

# Under it.
runs-on-body = Solo este equipo ejecuta automatizaciones y recoge incidencias, para todos los repositorios. Si está apagado, no se ejecuta nada.

# The picker while nothing is chosen.
runs-on-choose = Elegir un equipo

# An alert while automations were on and nothing is chosen.
runs-on-stopped = Tus automatizaciones se han detenido. Elige el equipo que las ejecuta.

# An alert while a reachable Machine hasn't stopped. $machine is it.
runs-on-waiting = Esperando a que se detenga { $machine }. El trabajo ya iniciado allí termina.

# The same when it can't be reached.
runs-on-waiting-unreachable = Esperando a que se detenga { $machine }. No se puede acceder a él.
runs-on-waiting-older = Esperando a que se detenga { $machine }. Necesita actualizarse.

# Stops waiting for an unreachable Machine.
runs-on-give-up = No va a volver

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } usa otra versión de Ensemblr y puede seguir ejecutando lo que se activó allí. La regla se aplica cuando se actualice.

# Opens the four limits.
runs-on-limits = Límites de esta elección

# A limit of the one-Machine rule.
runs-on-limit-removed = Un equipo que quitaste o diste por perdido sigue iniciando ejecuciones hasta que se entera. Lo que ya ha iniciado termina.

# A limit of the one-Machine rule.
runs-on-limit-apart = Los equipos que aún no se conocen funcionan por su cuenta y, al encontrarse, terminan lo que estaban ejecutando. Dos elecciones hechas en equipos que no se alcanzan pueden ejecutarse las dos hasta que se encuentren.

# A limit of the one-Machine rule.
runs-on-limit-again = Tras un cambio, una incidencia que vuelve a estar lista, o una sesión que reanudas en el equipo anterior, pueden provocar un segundo inicio.

# A limit of the one-Machine rule.
runs-on-limit-backup = Un equipo restaurado desde una copia antigua puede creer que sigue elegido hasta que alcanza la flota.

# The question's title. $machine is the one given up on.
give-up-title = ¿{ $machine } no va a volver?

# Its body. $selected stops waiting for $machine.
give-up-body = { $selected } deja de esperarlo. Si { $machine } sigue encendido en algún sitio, también puede iniciar automatizaciones hasta que vuelva a alcanzar tu flota. Lo que ya ha iniciado termina.
give-up-body-alone = Tu flota deja de esperarlo. Si { $machine } sigue encendido en algún sitio, también puede iniciar automatizaciones hasta que vuelva a alcanzar tu flota. Lo que ya ha iniciado termina.

# Its button.
give-up-ok = Dejar de esperarlo

# Members that can't be reached now. $machines are their names.
give-up-unreachable = Ahora no se puede acceder a { $machines }; lo sabrá más tarde. Mientras tanto, no elijas allí otro equipo.

# Added to the removal of the selected Machine. $machine is it.
give-up-remove-selected = Las automatizaciones se ejecutan en él y se detienen hasta que elijas otro equipo. Si { $machine } sigue encendido en algún sitio, puede iniciarlas hasta que vuelva a alcanzar tu flota. Lo que ya ha iniciado termina.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = ¿Ejecutar las automatizaciones en { $machine }?

# Its first sentence on a move. $machine runs them now.
choose-machine-move = Primero se detiene { $machine }. El trabajo ya iniciado allí termina.

# Its first sentence on a first choice.
choose-machine-first = A partir de entonces, ningún otro equipo de tu flota ejecuta automatizaciones.

# Over the list of automations.
choose-machine-turn-on = Activar allí

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Incidencias marcadas { $marker }

# Repositories the chosen Machine doesn't have. $machine is it, $repositories their names.
choose-machine-missing = No están en { $machine }: { $repositories }

# The button. $machine is the one chosen.
choose-machine-ok = Ejecutar en { $machine }

# The button while it works.
choose-machine-working = Activando…

# While the automations are read. $machine is the one chosen.
choose-machine-reading = Leyendo lo que puede ejecutar { $machine }…

# The Machine declares none. $machine is it.
choose-machine-empty = Ningún repositorio de { $machine } declara todavía una automatización.

# The automations couldn't be read. $machine is it.
choose-machine-failed = No se pudieron leer las automatizaciones de { $machine }.
choose-machine-selected-unread = No se pudo leer qué se ejecuta ahora en { $machine }.

# An automation changed while the dialog was open. $name is the automation.
choose-machine-changed = { $name } cambió mientras mirabas. Revísala de nuevo.
