## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Te damos la bienvenida a Ensemblr
onboarding-title-harness = Elegir un agente
onboarding-title-github = Configurar GitHub
onboarding-title-linear = Conectar Linear
onboarding-title-ready = Todo listo para empezar

# The sentence under a step's title.
onboarding-line-welcome = Cada agente trabaja en su propio espacio de trabajo. ¿Cómo quieres empezar?
onboarding-line-harness = Ensemblr usa los programas de agentes que ya utilizas. Basta con tener uno instalado y con la sesión iniciada.
onboarding-line-github = Ensemblr usa git y gh para clonar repositorios y abrir pull requests desde un espacio de trabajo. Ambos deben estar instalados y gh debe tener la sesión iniciada.
onboarding-line-linear = Opcional. Los agentes pueden leer la incidencia en la que trabajan y actualizar su estado.
onboarding-line-ready = Esto es lo que está configurado. Puedes cambiar cualquier parte más adelante en Configuración.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Paso { $number } de { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved } de { $of } listos

# A start card's title.
onboarding-start-github = Abrir proyecto de GitHub
onboarding-start-folder = Abrir proyecto
onboarding-start-new = Inicio rápido

# The line under a start card's title.
onboarding-start-line-github = Clona uno de tus repositorios o introduce la URL de otro.
onboarding-start-line-folder = Abre un repositorio que ya esté en este equipo desde su ubicación actual.
onboarding-start-line-new = Se creará un repositorio privado para ti.

# Ready's primary button for the start picked.
onboarding-perform-github = Abrir proyecto de GitHub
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
# Why Continue is off on the GitHub step.
onboarding-blocked-github = Primero instala git y gh e inicia sesión en GitHub.

# An agent card's pill: what its check says; keep it short.
onboarding-state-pending = Sin comprobar
onboarding-state-running = Comprobando…
onboarding-state-passed = Listo

# What an agent card says when its program isn't there.
onboarding-no-program = No se encontró en PATH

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
# Same as English.
onboarding-summary-github = GitHub
# Same as English.
onboarding-summary-linear = Linear

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } está listo.
# GitHub step resolved, in Ready's summary.
onboarding-done-github = Sesión iniciada.
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Conectado.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Configurado.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Casi listo

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = Ningún agente puede empezar hasta que haya uno instalado y con la sesión iniciada.
onboarding-consequence-pull-requests = Las pull requests no funcionarán hasta que inicies sesión en GitHub.
onboarding-consequence-issues = Los espacios de trabajo no se vincularán con incidencias de Linear.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Abrir

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Elige dónde guardar los secretos en Configuración antes de conectar Linear.
