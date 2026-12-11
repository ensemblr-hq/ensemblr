## The first-run wizard: step titles, lines, start cards, footer buttons and Ready's summary.

# A step's title.
onboarding-title-welcome = Te damos la bienvenida a Ensemblr
onboarding-title-harness = Elegir un agente
onboarding-title-forge = { $forge ->
    [github] Configurar GitHub
    [gitlab] Configurar GitLab
   *[other] Configurar GitHub y GitLab
}
onboarding-title-linear = Conectar Linear
onboarding-title-ready = Todo listo para empezar

# The sentence under a step's title.
onboarding-line-welcome = Cada agente trabaja en su propio espacio de trabajo. ¿Cómo quieres empezar?
onboarding-line-harness = Ensemblr usa los programas de agentes que ya utilizas. Basta con tener uno instalado y con la sesión iniciada.
onboarding-line-forge = { $forge ->
    [github] Ensemblr usa git y gh para clonar repositorios y abrir pull requests desde un espacio de trabajo. Ambos deben estar instalados y gh debe tener la sesión iniciada.
    [gitlab] Ensemblr usa git y glab para clonar repositorios y abrir solicitudes de fusión desde un espacio de trabajo. Ambos deben estar instalados y glab debe tener la sesión iniciada.
   *[other] Ensemblr usa git, gh y glab para clonar repositorios y abrir pull requests y solicitudes de fusión desde un espacio de trabajo. Deben estar instalados y con la sesión iniciada.
}
# The forge step's question, over its choice.
onboarding-forge-label = ¿Dónde están tus repositorios?
# The forge step's choices: the forge to set up. "Both" sets up GitHub and GitLab.
# Same as English.
onboarding-forge-github = GitHub
# Same as English.
onboarding-forge-gitlab = GitLab
onboarding-forge-both = Ambos
onboarding-line-linear = Opcional. Los agentes pueden leer la incidencia en la que trabajan y actualizar su estado.
onboarding-line-ready = Esto es lo que está configurado. Puedes cambiar cualquier parte más adelante en Configuración.

# The progress line on a gated step, for example "Step 2 of 3".
onboarding-progress = Paso { $number } de { $of }

# Ready's tally, over its summary: how many gated steps are ready, for example "2 of 3 ready".
onboarding-ready-tally = { $resolved } de { $of } listos
# A start card's title. $forge is the forge picked on the forge step: github, gitlab, or other when none or both.
onboarding-start-forge = { $forge ->
    [github] Abrir proyecto de GitHub
    [gitlab] Abrir proyecto de GitLab
   *[other] Abrir un proyecto alojado
}

onboarding-start-folder = Abrir proyecto
onboarding-start-new = Inicio rápido

# The line under a start card's title.
onboarding-start-line-github = Clona uno de tus repositorios o introduce la URL de otro.
onboarding-start-line-folder = Abre un repositorio que ya esté en este equipo desde su ubicación actual.
onboarding-start-line-new = Se creará un repositorio privado para ti.
# Ready's primary button for the start picked. $forge is the forge picked on the forge step: github, gitlab, or other when both.
onboarding-perform-forge = { $forge ->
    [github] Abrir proyecto de GitHub
    [gitlab] Abrir proyecto de GitLab
   *[other] Clonar un proyecto
}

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
# Why Continue is off on the forge step. $forge is the forge picked: github, gitlab, or other when both.
onboarding-blocked-forge = { $forge ->
    [github] Primero instala git y gh e inicia sesión en GitHub.
    [gitlab] Primero instala git y glab e inicia sesión en GitLab.
   *[other] Primero instala git, gh y glab e inicia sesión en GitHub y GitLab.
}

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
onboarding-summary-forge = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] GitHub y GitLab
}
# Same as English.
onboarding-summary-linear = Linear

# A resolved step in Ready's summary; $harness names the agent that is ready.
onboarding-done-harness = { $harness } está listo.
# Forge step resolved, in Ready's summary.
onboarding-done-forge = Sesión iniciada.
# Linear step resolved, in Ready's summary.
onboarding-done-linear = Conectado.
# Any other step resolved, in Ready's summary.
onboarding-done-other = Configurado.

# Ready's title while no agent can start yet.
onboarding-almost-ready = Casi listo

# What a missing step costs, in Ready's summary.
onboarding-consequence-agents = Ningún agente puede empezar hasta que haya uno instalado y con la sesión iniciada.
onboarding-consequence-pull-requests = { $forge ->
    [github] Las pull requests no funcionarán hasta que inicies sesión en GitHub.
    [gitlab] Las solicitudes de fusión no funcionarán hasta que inicies sesión en GitLab.
   *[other] Las pull requests y las solicitudes de fusión no funcionarán hasta que inicies sesión en GitHub y GitLab.
}
onboarding-consequence-issues = Los espacios de trabajo no se vincularán con incidencias de Linear.

# The folder prompt's button for "Open a folder".
onboarding-open-folder-prompt = Abrir

# Why onboarding can't connect Linear yet.
onboarding-linear-store-first = Elige dónde guardar los secretos en Configuración antes de conectar Linear.
