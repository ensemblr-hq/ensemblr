## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Te damos la bienvenida a Ensemblr
onboarding-title-harness = Elegir un agente
onboarding-title-forge = Conectar un proveedor Git
onboarding-title-linear = Sistemas de seguimiento
onboarding-title-ready = Todo listo para empezar

# The sentence under a step's title.
onboarding-line-welcome = Cada agente trabaja en su propio espacio de trabajo. ¿Cómo quieres empezar?
onboarding-line-harness = Ensemblr usa los programas de agentes que ya utilizas. Basta con tener uno instalado y con la sesión iniciada.
onboarding-line-forge = Ensemblr usa git, además de gh para GitHub o glab para GitLab, para clonar tus repositorios y abrir pull requests o solicitudes de fusión desde un espacio de trabajo. Basta con un proveedor instalado y con la sesión iniciada.
onboarding-line-linear = Conecta Linear o Kaneo para trabajar en incidencias. Puedes hacerlo más tarde.
onboarding-line-ready = Esto es lo que está configurado. Puedes cambiar cualquier parte más adelante en Configuración.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Paso { $number } de { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved } de { $of } listos
# A start card's title.
onboarding-start-remote = Clonar un proyecto

onboarding-start-folder = Abrir proyecto
onboarding-start-new = Inicio rápido
# The line under a start card's title.
onboarding-start-line-remote = Desde GitHub, GitLab o cualquier URL de git.

onboarding-start-line-folder = Abre un repositorio que ya esté en este equipo desde su ubicación actual.
onboarding-start-line-new = Se creará un repositorio privado para ti.
# Ready's primary button for the start picked.
onboarding-perform-remote = Clonar un proyecto

onboarding-perform-folder = Abrir carpeta
onboarding-perform-new = Crear proyecto

# Ready's primary button when no start was picked: finishes the wizard.
onboarding-open-ensemblr = Abrir Ensemblr

# Footer button: goes back a step.
onboarding-back = Atrás
# Footer button: defers a step.
onboarding-later = Hacerlo más tarde
# Footer button: runs the checks again.
onboarding-check-again = Volver a comprobar
# Footer button: goes on.
onboarding-continue = Continuar
# Welcome's one way out: finishes the wizard at once, leaving every step. Settings opens it again.
onboarding-skip = Omitir por ahora

# Why Continue is off on the agent step. Sits beside "Do this later".
onboarding-blocked-harness = Primero prepara un agente.
# Why Continue is off on the forge step.
onboarding-blocked-forge = Primero instala git, luego gh o glab, e inicia sesión.

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Sin comprobar
onboarding-state-running = Comprobando…
onboarding-state-passed = Listo

# What an agent card says when its program isn't there.
onboarding-no-program = No se encontró en PATH

# A line on Muse Code's card. Settings and Harnesses are the names of the window and its pane.
onboarding-muse-training = Con una suscripción, Meta puede entrenar con lo que envíes. Puedes desactivarlo en Configuración, Ejecutores.

# A fix's button; keep it short. Copy puts a command on the clipboard.
onboarding-fix-copy = Copiar
onboarding-fix-open-guide = Abrir guía
onboarding-fix-open-settings = Abrir configuración
onboarding-fix-open-file = Abrir archivo

# Linear's row name on its step.
# Same as English.
onboarding-linear = Linear
# What a disconnected Linear row says.
onboarding-linear-later = Conéctalo ahora o más adelante en Configuración.
# Linear, connected.
onboarding-connected = Conectado
# Linear, not connected.
onboarding-not-connected = No conectado

# A gated step's name in Ready's summary.
onboarding-summary-harness = Un agente
onboarding-summary-forge = Un proveedor Git
# Same as English.
onboarding-summary-linear = Sistemas de seguimiento

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } está listo.
# Forge step resolved, in Ready's summary. $forge is the forge that is ready: github, gitlab, or other when both.
onboarding-done-forge = { $forge ->
    [github] GitHub está listo.
    [gitlab] GitLab está listo.
   *[other] GitHub y GitLab están listos.
}
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Conectado.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Configurado.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Casi listo

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = Ningún agente puede empezar hasta que haya uno instalado y con la sesión iniciada.
onboarding-consequence-pull-requests = Las pull requests y las solicitudes de fusión no funcionarán hasta que gh o glab estén instalados y con la sesión iniciada.
onboarding-consequence-issues = Los espacios de trabajo no se vincularán a incidencias de Linear o Kaneo.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Abrir

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Elige dónde guardar los secretos en Configuración antes de conectar Linear.

# The forge step's button that opens a forge the user doesn't use, to set it up on purpose. $forge is github, gitlab or other.
onboarding-forge-set-up-too = { $forge ->
    [github] Configurar también GitHub
    [gitlab] Configurar también GitLab
   *[other] Configurar también otro proveedor
}
