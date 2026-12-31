## The sidebar's words: the nav, the rows' accessible names, the footer's health phrases, and the dialogs its rows open (phase 7, Builder B).

# The raised button at the top, and its menu's other two ways to add a Project (Open project… is [`OPEN_PROJECT`]).
sidebar-new-project = Nuevo proyecto
# Open repository: clones from GitHub, GitLab or any git address.
sidebar-open-hosted-project = Abrir repositorio…
# Quick start.
sidebar-quick-start = Inicio rápido…
# The search button's tooltip.
sidebar-search = Buscar proyectos y espacios de trabajo
# The filter field's placeholder.
sidebar-filter-placeholder = Filtrar proyectos y espacios
# The nav's rows.
sidebar-board = Tablero
# History.
sidebar-history = Historial
# The Issues view, while a tracker account is connected.
# Same as English.
sidebar-issues = Incidencias
# Needs you.
sidebar-needs-you = Requiere tu atención
# The pinned group's header.
sidebar-pinned = Fijados
# The Projects' header, below the pinned group.
sidebar-projects = Proyectos
# A Project header's + button's tooltip, naming the Project it adds to.
sidebar-new-in = Nuevo espacio de trabajo en { $project }
# A row's menu button.
sidebar-row-menu = Más
# The empty sidebar.
sidebar-no-projects = Aún no hay proyectos.
# Its action.
sidebar-open-project = Abrir proyecto
# New project's menu item that opens a folder.
sidebar-open-project-item = Abrir proyecto…
# The folder picker's button.
sidebar-open-project-prompt = Abrir
# A filter that matches nothing.
sidebar-no-matches = No hay proyectos ni espacios de trabajo que coincidan.
# The footer's help button.
sidebar-shortcuts = Atajos de teclado
# The rename dialog.
sidebar-rename-title = Renombrar espacio de trabajo
# Its button.
sidebar-rename = Renombrar
# Its note: what follows the name.
sidebar-rename-note = Si el espacio de trabajo creó una rama, esta también cambia de nombre.
# The archive dialog's title.
sidebar-archive-title = ¿Archivar { $name }?
# Its body.
sidebar-archive-body = Se quita su árbol de trabajo. El historial conserva su trabajo para que puedas restaurarlo. Los archivos que git ignora se eliminan, salvo .context y los que cubre «Archivos para copiar».
# Its button.
sidebar-archive = Archivar
# The delete dialog's title.
sidebar-delete-title = ¿Eliminar { $name }?
# Its body.
sidebar-delete-body = Se eliminarán de forma permanente su trabajo archivado, su árbol de trabajo y la rama que creó.
# Its button.
sidebar-delete = Eliminar
# A Harness's name. Case: claude-code.
# Same as English.
sidebar-harness-claude-code = Claude Code
# A Harness's name. Case: codex.
# Same as English.
sidebar-harness-codex = Codex
# A Harness's name. Case: pi.
# Same as English.
sidebar-harness-pi = Pi
# Muse Code's name.
# Same as English.
sidebar-harness-muse = Muse Code
# A Harness's name. Case: fake.
sidebar-harness-fake = El agente de prueba
# What a mark says to a screen reader and in its tooltip. Case: idle.
sidebar-mark-name-idle = Inactivo
# What a mark says to a screen reader and in its tooltip. Case: working.
sidebar-mark-name-working = Trabajando
# What a mark says to a screen reader and in its tooltip. Case: needs-approval.
sidebar-mark-name-needs-approval = Requiere tu aprobación
# What a mark says to a screen reader and in its tooltip. Case: needs-answer.
sidebar-mark-name-needs-answer = Tiene una pregunta para ti
# What a mark says to a screen reader and in its tooltip. Case: needs-password.
sidebar-mark-name-needs-password = Requiere una contraseña
# What a mark says to a screen reader and in its tooltip. Case: needs-review.
sidebar-mark-name-needs-review = Tiene un plan para que lo revises
# What a mark says to a screen reader and in its tooltip. Case: needs-notification.
sidebar-mark-name-needs-notification = Tiene un mensaje de un agente para ti
# What a mark says to a screen reader and in its tooltip. Case: finished.
sidebar-mark-name-finished = Finalizado, sin leer
# A Workspace mark's tooltip for a failed Session: its `session`'s name ahead of what `said` says.
# Same as English.
sidebar-session-failed = { $session }: { $said }
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-number = { $forge ->
    [gitlab] Solicitud de fusión !{ $number }
   *[other] Pull request #{ $number }
}
# What a Workspace's pull request is called before its number is known.
sidebar-git-name-pull-request = { $forge ->
    [gitlab] Solicitud de fusión
   *[other] Pull request
}
# Where a Workspace's branch and pull request stand, in words. Case: branch.
sidebar-git-name-branch = { $forge ->
    [gitlab] Aún sin solicitud de fusión
   *[other] Aún sin pull request
}
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-draft = { $pr } · borrador
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-open = { $pr } abierta
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-checking = { $pr } abierta · comprobaciones en curso
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-failing = { $pr } abierta · comprobaciones fallidas
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-conflicting = { $pr } abierta · conflictos con la base
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-ready = { $pr } abierta · lista para fusionar
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-merged = { $pr } fusionada
# Where a Workspace's branch and pull request stand, in words.
sidebar-git-name-closed = { $pr } cerrada
# Where a Workspace's branch and pull request stand, in words. Case: done.
sidebar-git-name-done = Archivado
# The footer's phrase and each popover line's. Case: ready.
sidebar-health-ready = Listo
# The footer's phrase and each popover line's. Case: checking.
sidebar-health-checking = Comprobando agentes
# The footer's phrase and each popover line's. Case: connecting.
sidebar-health-connecting = Conectando
# The footer's phrase and each popover line's. Case: unreachable.
sidebar-health-unreachable = Servicio detenido
# The footer's phrase and each popover line's. Case: incompatible.
sidebar-health-incompatible = Hay que reiniciar el servicio en segundo plano
# The footer's phrase and each popover line's. Case: no-agent.
sidebar-health-no-agent = Ningún agente instalado
# The footer's phrase and each popover line's.
sidebar-health-setup = { $setup } requiere solución
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-installed = { $harness } no está instalado
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-executable = { $harness } no se puede ejecutar
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-version-unreadable = { $harness } no indicó su versión
# The footer's phrase: the Harness is older than Ensemblr can run. harness: its name.
sidebar-health-harness-too-old = { $harness } es demasiado antiguo
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-not-signed-in = { $harness } no tiene una sesión iniciada
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-no-models = { $harness } no ofrece ningún modelo
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-timed-out = { $harness } no respondió
# The footer's phrase for a Harness with a problem: its name and what is wrong.
sidebar-health-harness-models-unreadable = No se pudieron leer los modelos de { $harness }
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-installed = Sin instalar
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-executable = No se puede ejecutar
# A popover line's state for a Harness with a problem.
sidebar-line-state-version-unreadable = No indicó su versión
# A Harness's state beside its name: older than Ensemblr can run.
sidebar-line-state-too-old = Demasiado antiguo
# A popover line's state for a Harness with a problem.
sidebar-line-state-not-signed-in = Sin sesión iniciada
# A popover line's state for a Harness with a problem.
sidebar-line-state-no-models = No ofrece ningún modelo
# A popover line's state for a Harness with a problem.
sidebar-line-state-timed-out = No respondió
# A popover line's state for a Harness with a problem.
sidebar-line-state-models-unreadable = No se pudieron leer los modelos
# What a popover line is about. Case: daemon.
sidebar-line-daemon = Servicio en segundo plano
# A popover line's state, after its subject. Case: ready.
sidebar-line-state-ready = Listo
# A popover line's state, after its subject. Case: checking.
sidebar-line-state-checking = Comprobando
# A popover line's state, after its subject. Case: connecting.
sidebar-line-state-connecting = Conectando
# A popover line's state, after its subject. Case: unreachable.
sidebar-line-state-unreachable = Detenido
# A popover line's state, after its subject. Case: incompatible.
sidebar-line-state-incompatible = Otra versión
# A popover line's state, after its subject. Case: no-agent.
sidebar-line-state-no-agent = Ninguno instalado
# A popover line's state, after its subject. Case: setup.
sidebar-line-state-setup = Requiere solución
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script-port = { $script } se ejecuta en :{ $port }
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-script = { $script } en ejecución
# What runs in a Workspace's dock, one line each, for the glyph on its row: "dev runs on :3000", "bun runs in Terminal 2".
sidebar-running-shell = { $command } se ejecuta en { $shell }
