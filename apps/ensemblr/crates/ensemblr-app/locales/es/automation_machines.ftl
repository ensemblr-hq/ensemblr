## Every word about the Machines that run a Fleet's automations (ADR 0276, 0316): the Default Machine card of You → Automations, Runs on of Repository → Automations and their dialogs.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = Necesita actualizarse

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = No accesible

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = Conectando

# The limit picker's first choice.
automation-machines-limit-as-set = Límite de cada recogida

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = No se puede acceder a { $machine }.
automation-machines-held-connecting = Conectando con { $machine }.

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = Este repositorio no está en { $machine }.

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } necesita actualizarse.

# In "Copy settings to…".
automation-machines-copy-note = Qué automatizaciones están activadas y qué equipo las ejecuta no cambia.

# The Fleet's card.
runs-on-title = Equipo predeterminado

# Under it.
runs-on-body = Ejecuta las automatizaciones de todos los repositorios que no tienen un equipo propio. Si está apagado, no se ejecutan.

# Over the repositories with a Machine of their own, under the default.
runs-on-except = Excepto

# One of them. $repository is its name, $machine the Machine that runs it.
runs-on-exception = { $repository } en { $machine }

# One of them whose own Machine left the Fleet, a button that opens its page. $repository is its name.
runs-on-exception-removed = { $repository }: elige un equipo

# What a sentence calls the repositories without a git remote.
automation-machines-no-remote-repository = un repositorio sin remoto de git

# While a Machine hasn't stopped work of another repository that takes the same issues. $machine is it.
runs-on-waiting-shared = Esperando a que { $machine } detenga su trabajo en incidencias que este repositorio comparte.

# The same when it can't be reached.
runs-on-waiting-shared-unreachable = Esperando a que { $machine } detenga su trabajo en incidencias que este repositorio comparte. No se puede conectar con él.

# The same when it runs another Ensemblr version.
runs-on-waiting-shared-older = Esperando a que { $machine } detenga su trabajo en incidencias que este repositorio comparte. Necesita actualizarse.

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
runs-on-give-up = Dejar de esperar

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } usa otra versión de Ensemblr. Hasta que se actualice, puede seguir ejecutando lo que se activó allí.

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
give-up-title = ¿Dejar de esperar a { $machine }?

# Its body. $selected stops waiting for it.
give-up-body = Hazlo si no va a volver. { $selected } ya no esperará a que se detenga.
give-up-body-alone = Hazlo si no va a volver. Tu flota ya no esperará a que se detenga.

# After it, a paragraph of its own: what a Machine that is still on does. $machine is it.
give-up-still-on = Si { $machine } sigue encendido en algún sitio, puede iniciar automatizaciones hasta que vuelva a alcanzar tu flota. Lo que ya ha iniciado termina.

# Its button.
give-up-ok = Dejar de esperar

# Members that can't be reached now. $machines are their names.
give-up-unreachable = Ahora no se puede acceder a { $machines }; lo sabrá más tarde. Mientras tanto, no elijas allí otro equipo.

# Added to the removal of the selected Machine.
give-up-remove-selected = Las automatizaciones se detienen hasta que elijas otro equipo.

# Added to the removal of a Machine that repositories chose for themselves. $repositories are their names.
give-up-remove-repositories = Las automatizaciones de { $repositories } se detienen hasta que elijas otro equipo para ellas.

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = ¿Ejecutar las automatizaciones en { $machine }?

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $count ->
        [one] { $machine } termina el trabajo que ya empezó para { $repositories }. Tus otros repositorios se quedan donde están.
       *[other] { $machine } terminan el trabajo que ya empezaron para { $repositories }. Tus otros repositorios se quedan donde están.
    }

# The title for repositories with a choice of their own. $repository is their names.
choose-machine-title-repository = ¿Ejecutar { $repository } en { $machine }?

# The title when they go by the default again. $machine runs the default.
choose-machine-title-follow = ¿Ejecutar { $repository } en { $machine }, el predeterminado?

# The first sentence when the repository keeps its Machine and stops following the default.
choose-machine-stays = { $repository } se queda en { $machine } cuando cambie el predeterminado.

# The first sentence when a repository follows the default on the Machine it has.
choose-machine-follows = { $repository } sigue al predeterminado a partir de entonces.

# The first sentence for a repository that no Machine ran yet.
choose-machine-first-repository = A partir de entonces, ningún otro equipo de tu flota ejecuta { $repository }.

# Under the default's choice: a repository that keeps its own Machine.
choose-machine-stays-own = { $repository } se queda en { $machine }, su propio equipo.

# The same for a repository whose own Machine left the Fleet.
choose-machine-stays-removed = { $repository } sigue detenido hasta que elijas otro equipo para él.

# The chosen Machine has no clone of the repository.
choose-machine-not-cloned = { $count ->
        [one] { $repository } no está en { $machine }, así que sus automatizaciones no se ejecutan hasta que crees allí un espacio de trabajo.
       *[other] { $repository } no están en { $machine }, así que sus automatizaciones no se ejecutan hasta que crees allí un espacio de trabajo para cada uno.
    }

# The chosen Machine has the repository, which declares nothing.
choose-machine-empty-repository = { $repository } aún no declara ninguna automatización en { $machine }.

# Why the choice is refused. $first and $second are repositories. $source is the kind of what they share and $name its name.
choose-machine-shared = { $source ->
        [linear-team] { $first } y { $second } toman incidencias del mismo equipo de Linear, { $name }. Tienen que ejecutarse en un solo equipo de tu flota.
        [linear-project] { $first } y { $second } toman incidencias del mismo proyecto de Linear, { $name }. Tienen que ejecutarse en un solo equipo de tu flota.
        [kaneo] { $first } y { $second } toman incidencias del mismo proyecto de Kaneo, { $name }. Tienen que ejecutarse en un solo equipo de tu flota.
       *[forge] { $first } y { $second } toman incidencias de { $name }. Tienen que ejecutarse en un solo equipo de tu flota.
    }

# The other ways out. Issues is the Repository page of that name.
choose-machine-shared-fix = Elige { $machine } también para { $second }, o cambia sus vínculos en Incidencias.

# The button that moves the repositories that share issues together. $count is how many they are.
choose-machine-run-together = { $count ->
        [2] Ejecutar ambos en { $machine }
       *[other] Ejecutar todos en { $machine }
    }

# The button that opens a repository's Issues page.
choose-machine-issues-of = Incidencias de { $repository }

# Its first sentence on a first choice.
choose-machine-first = A partir de entonces, ningún otro equipo de tu flota ejecuta automatizaciones.

# Over the list of automations.
choose-machine-turn-on = Activar allí

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = Incidencias marcadas { $marker }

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
# When the default or a repository's Machine changed under the dialog.
choose-machine-stale = El lugar donde se ejecutan las automatizaciones cambió después de que abrieras esto, así que no se cambió nada más. Cierra esto y vuelve a elegir.
# After a refusal, when some switches were turned before it. $names are automations.
choose-machine-switched = Estos interruptores de { $machine } ya se habían cambiado: { $names }.
choose-machine-move-default = { $count ->
        [one] { $machine } termina el trabajo que ya empezó.
       *[other] { $machine } terminan el trabajo que ya empezaron.
    }
choose-machine-moves = { $count ->
        [one] Se mueve { $repositories }.
       *[other] Se mueven estos repositorios: { $repositories }.
    }
