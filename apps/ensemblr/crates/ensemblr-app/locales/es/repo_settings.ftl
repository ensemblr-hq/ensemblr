## The Repository Settings panes: Git, Scripts, Actions, Security and the layers behind each value.

# Shown when no Project is picked in the Repository Settings list.
repo-settings-no-project = Elige un proyecto en la lista de la izquierda para ver su configuración.
# Shown while the Project's settings load.
repo-settings-loading = Leyendo la configuración del proyecto…
# Over a pane, when the values come from a Workspace's branch. $branch is the branch name. Keep the `backticks` and the file name.
repo-settings-reading-branch = Los valores vienen de `.ensemblr/settings.toml` en `{ $branch }`, de tu configuración para este proyecto y de config.json.
# Over a pane, when the values come from the Project's checkout. Keep the `backticks` and the file name.
repo-settings-reading-checkout = Los valores vienen de `.ensemblr/settings.toml` en el árbol de trabajo del proyecto, de tu configuración para este proyecto y de config.json.
# Shown when the Project has no committed settings file. Keep the `backticks` and the file name.
repo-settings-no-file = El proyecto no tiene `.ensemblr/settings.toml` en sus commits. Los valores vienen de tu configuración para este proyecto y de config.json.
# Shown when settings.toml doesn't parse. $line and $column say where. Keep the `backticks` and the file name.
repo-settings-unparseable = Hay un error de sintaxis en `.ensemblr/settings.toml` (línea { $line }, columna { $column }). Hasta que lo corrijas, sus valores se ignoran y no se escribe en el archivo.

# A layer's name, as a row says where its value comes from. Keep file names as they are.
# Same as English.
repo-settings-source-worktreeinclude = .worktreeinclude
# Same as English.
repo-settings-source-committed = settings.toml
repo-settings-source-personal = tu propio valor
repo-settings-source-user-rule = una regla de config.json
# Same as English.
repo-settings-source-user-default = config.json
repo-settings-source-built-in = el valor predeterminado

# Where a layered row's effective value comes from, in "In effect: value · from".
repo-settings-in-effect-default = predeterminado
repo-settings-in-effect-override = tu valor personalizado
# What a layered row leads with. $value is the value in effect, $from where it comes from.
repo-settings-in-effect = En uso: { $value } · { $from }

# The small label over the user's own field on a layered row.
repo-settings-your-override = Tu valor personalizado
# Over a Setup or Archive field: it edits the file the repository shares.
repo-settings-script-shared = Compartido en settings.toml
# The disclosure that hides the list of layers of a key.
repo-settings-layers-hide = Ocultar origen
# The disclosure that lists every layer of a key. $count is the number of layers.
repo-settings-layers-show = { $count ->
    [one] Definido en { $count } lugar
   *[other] Definido en { $count } lugares
}
# A layer's own name in the list of layers.
repo-settings-layer-yours = Tu valor
# One layer in that list. $source is the layer's name, $value its value.
# Same as English.
repo-settings-layer-line = { $source }: { $value }
# The layer whose value is in effect, in that list.
repo-settings-layer-line-winning = { $source }: { $value }, en uso

# A setting's value shown as a word.
repo-settings-value-on = Activado
repo-settings-value-off = Desactivado
# An empty list of values.
repo-settings-value-nothing = ninguno
# How many variables a setting holds. $count is the number.
# Same as English.
repo-settings-variables = { $count ->
    [one] { $count } variable
   *[other] { $count } variables
}

# Section titles of the Git pane.
repo-settings-branches = Ramas
repo-settings-archive-and-merge = Archivar y fusionar
repo-settings-upstream = Envíos e incidencias
repo-settings-new-workspaces = Nuevos espacios de trabajo

# Git pane rows: each setting's label, then the line under it.
repo-settings-git-branch-from = Crear rama desde
repo-settings-git-branch-from-hint = Los nuevos espacios de trabajo parten de esta rama.
repo-settings-git-branch-prefix = Prefijo de rama
repo-settings-git-branch-prefix-hint = Se coloca al principio del nombre de cada rama creada por un espacio de trabajo.
repo-settings-git-remote = Remoto
repo-settings-git-remote-hint = Remoto del que se descargan cambios y al que se envían desde los espacios de trabajo.
repo-settings-git-delete-branch = Eliminar la rama al archivar
repo-settings-git-delete-branch-hint = Al archivar un espacio de trabajo se elimina la rama local que creó. La rama remota se conserva.
repo-settings-git-archive-after-merge = Archivar al fusionar
repo-settings-git-archive-after-merge-hint = Se archiva el espacio de trabajo al fusionar su pull request o solicitud de fusión.
# The Git pane's forge row: its label, then the line under it. Say that the host decides when it is left on automatic.
repo-settings-git-forge = Plataforma
repo-settings-git-forge-hint = La plataforma en la que está este repositorio, cuando su host no lo indica. GitLab autogestionado necesita aquí GitLab o un inicio de sesión de glab.
# The forge row's choices: the name, then the line under it. Keep each short.
repo-settings-git-forge-auto = Automática
repo-settings-git-forge-auto-line = Se decide según el host
# Same as English.
repo-settings-git-forge-github = GitHub
repo-settings-git-forge-github-line = Pull requests, mediante gh
# Same as English.
repo-settings-git-forge-gitlab = GitLab
repo-settings-git-forge-gitlab-line = Solicitudes de fusión, mediante glab
repo-settings-git-forge-none = Ninguna
repo-settings-git-forge-none-line = Sin pull requests ni solicitudes de fusión
# The forge section's title in the Git pane.
repo-settings-forge = Plataforma
repo-settings-git-update-base = Actualizar la base al fusionar
repo-settings-git-update-base-hint = La fusión adelanta la rama base local sin crear un commit. Si la rama tiene commits propios, se conserva tal cual.
repo-settings-git-set-upstream = Configurar la rama de seguimiento al enviar
repo-settings-git-set-upstream-hint = Al ejecutar git push sin opciones desde un espacio de trabajo nuevo, se configura la rama de seguimiento.
repo-settings-git-upstream-issues = Incidencias del repositorio original
repo-settings-git-upstream-issues-hint = En un fork se usan las incidencias del repositorio del que proviene.
repo-settings-git-files-to-copy = Archivos para copiar
repo-settings-git-files-to-copy-hint = Archivos ignorados que un espacio de trabajo nuevo recibe del árbol de trabajo. Separa los patrones con comas.

# What a text field shows while it is empty and has nothing to fall back to.
repo-settings-not-set = Sin definir
# Branch from's first choice. $branch is the branch the layers below set.
repo-settings-branch-from-default = Predeterminada ({ $branch })
repo-settings-branch-from-default-hint = Toma la rama de settings.toml o config.json.
repo-settings-branch-from-project-default = Rama predeterminada del proyecto
repo-settings-branch-from-project-default-hint = La rama que el remoto define como predeterminada.
# The first choice of a switch a layer below may decide.
repo-settings-follow-on = Predeterminado (activado)
repo-settings-follow-off = Predeterminado (desactivado)
repo-settings-follow = Predeterminado
repo-settings-follow-hint = Toma el valor de settings.toml, config.json o el valor predeterminado.
# A switch's own choices.
repo-settings-switch-on = Activado
repo-settings-switch-off = Desactivado
repo-settings-switch-hint = Para este proyecto, sin importar lo que indique config.json.
repo-settings-committed-switch-hint = Se escribe en el settings.toml del espacio de trabajo.

# The Scripts pane: the row that names the Workspace written to, then its line.
repo-settings-writes-to = Guardar en
repo-settings-writes-to-hint = El settings.toml de este espacio de trabajo recibe los cambios. Llegarán al proyecto al fusionar la rama.

# A Workspace picker with none chosen.
repo-settings-choose-workspace = Elegir un espacio de trabajo
# The default run script picker with none set.
repo-settings-no-default-script = Ninguno
# A Workspace in that picker. $branch is its branch name; a long one is cut to 30 characters, so keep this short.
repo-settings-on-branch = En la rama { $branch }
# Title shown when there is no live Workspace to write scripts onto.
repo-settings-no-workspace-title = No hay un espacio de trabajo donde guardar
# Why there is no Workspace to write to. Keep the `backticks` and the file name.
repo-settings-no-workspace = Los scripts se guardan en el archivo `.ensemblr/settings.toml` de un espacio de trabajo y llegan al proyecto al fusionar esa rama. Ensemblr nunca escribe en el árbol de trabajo del proyecto.
# Button: make a Workspace and stay here to write to it.
repo-settings-new-workspace = Crear un espacio de trabajo para los scripts
# The same button while the Workspace is being made.
repo-settings-creating-workspace = Creando…
# Section title for the lifecycle scripts.
repo-settings-lifecycle = Ciclo de vida
# The setup script's row: label, then the line under it.
repo-settings-setup = Configuración
repo-settings-setup-hint = Se ejecuta al abrir un espacio de trabajo si han cambiado sus dependencias.
# The archive script's row: label, then the line under it.
repo-settings-archive = Archivado
repo-settings-archive-hint = Se ejecuta antes de archivar un espacio de trabajo.
# A command field's empty text.
repo-settings-no-command = Sin comando
# The run mode row: label, then the line under it.
repo-settings-run-mode = Ejecutar scripts en
repo-settings-run-mode-hint = Determina si un script de ejecución puede ejecutarse a la vez en varios espacios de trabajo.
# A run mode's name, then the line under it.
repo-settings-run-mode-concurrent = Varios espacios de trabajo a la vez
repo-settings-run-mode-concurrent-hint = Iniciar un script no lo detiene en los demás espacios de trabajo.
repo-settings-run-mode-nonconcurrent = Un espacio de trabajo a la vez
repo-settings-run-mode-nonconcurrent-hint = Iniciar un script detiene los scripts de ejecución en los demás espacios de trabajo del proyecto.
# The "run after setup" row: label, then the line under it.
repo-settings-auto-run = Ejecutar después de configurar
repo-settings-auto-run-hint = Inicia el script de ejecución predeterminado cuando termina la configuración.

# Section title of the Run scripts list.
repo-settings-run-scripts = Scripts de ejecución
# The line under that title. "Run tab" is the Dock's tab of that name.
repo-settings-run-scripts-line = Comandos que inicia la pestaña Ejecutar del panel inferior.
# Shown when the Project has no run script yet.
repo-settings-no-run-scripts = Aún no hay scripts de ejecución.
# A run script's line when it is the default and has places. $places is a comma-separated list of places.
repo-settings-run-script-default-available = Script predeterminado. Disponible en { $places }.
# A run script's line when it is the default.
repo-settings-run-script-default = El script predeterminado.
# A run script's line. $places is a comma-separated list of places.
repo-settings-run-script-available = Disponible en { $places }.
# The default script's row: label, then the line under it.
repo-settings-default-script = Script predeterminado
repo-settings-default-script-hint = El primero que inicia el panel inferior y el que se ejecuta después de configurar.
# The icon picker's tooltip. $icon is the icon's name, such as "Shield check".
repo-settings-icon-tip = Icono: { $icon }
# Remove a run script (a button's accessible label). $name is the script's name.
repo-settings-remove = Quitar { $name }
# The question before removing a run script. $name is the script's name.
repo-settings-remove-question = ¿Quitar { $name }?
# The remove button.
repo-settings-remove-button = Quitar
# Shown when a new script has no name.
repo-settings-needs-name = Dale un nombre al script.
# Shown when a new script has no command.
repo-settings-needs-command = Indica qué comando ejecuta el script.
# Shown when a new script's name is already used.
repo-settings-name-taken = Ya hay un script de ejecución con ese nombre.
# Shown when a request is made while the computer that holds the Project isn't connected.
repo-settings-not-connected = El equipo que aloja el proyecto está desconectado. No se leyó ni se guardó nada.
# Shown when the settings file changed since it was read.
repo-settings-scripts-changed = El archivo cambió desde la última lectura. No se guardó nada. Vuelve a hacer el cambio.
# The line under the question before removing a run script. Keep the file name.
repo-settings-remove-script-line = Se quita del settings.toml de este proyecto. Vuelve a agregarlo para recuperarlo.
# The new script's name field label.
repo-settings-new-name = Nombre
# The new script's command field label.
repo-settings-new-command = Comando
# The button that adds the new script.
repo-settings-add = Agregar
# The new script's row: label, then the line under it. "dev" is an example script name.
repo-settings-add-script = Agregar un script de ejecución
repo-settings-add-script-hint = Un nombre, por ejemplo dev, y el comando que ejecuta.

# Settings file pane: the section about edits made in the checkout.
repo-settings-stranded-section = Cambios en el árbol de trabajo
# The checkout's file has edits that are on no branch. Keep the `backticks` and the file name.
repo-settings-stranded = El archivo `.ensemblr/settings.toml` del árbol de trabajo tiene cambios que no están en ninguna rama. Publícalos en un espacio de trabajo para que lleguen al proyecto al fusionar su rama.
# Nothing is stranded in the checkout. Keep the `backticks` and the file name.
repo-settings-not-stranded = El archivo `.ensemblr/settings.toml` del árbol de trabajo coincide con el último commit. No hay nada que publicar.
# The Workspace picker's row here: label, then the line under it.
repo-settings-publish-to = Publicar en
repo-settings-publish-to-hint = El archivo settings.toml de este espacio de trabajo recibe los cambios del árbol de trabajo.
# Button: preview the merge.
repo-settings-preview = Previsualizar fusión

# Button: publish the checkout's edits onto a Workspace. $workspace is its name.
repo-settings-publish = Publicar en { $workspace }
# What the preview's diff is. $workspace is the Workspace's name. Keep the file name.
repo-settings-preview-heading = Estas líneas cambian en el settings.toml de { $workspace }:
# The merge changes nothing. $workspace is the Workspace's name.
repo-settings-nothing-to-merge = No hay nada que fusionar. { $workspace } ya tiene esta configuración.
# The merge conflicts. $count is the number of conflicts, $workspace the Workspace's name.
repo-settings-conflicted = { $count ->
    [one] La fusión tiene { $count } conflicto. Ningún archivo cambió. Edita a mano el archivo de { $workspace }.
   *[other] La fusión tiene { $count } conflictos. Ningún archivo cambió. Edita a mano el archivo de { $workspace }.
}
# Published, with where the old file is. $workspace is the Workspace's name, $path where its file from before is kept. Keep the `backticks`.
repo-settings-published = Se publicó en { $workspace }. El archivo anterior está en `{ $path }`.
# The restore row: label, then the line under it.
repo-settings-restore = Restaurar la copia del árbol de trabajo
repo-settings-restore-hint = Devuelve el archivo del árbol de trabajo a su último commit una vez guardados los cambios en una rama.
# The restore button.
repo-settings-restore-button = Restaurar
# The question before restoring. Keep the `backticks` and the file name.
repo-settings-restore-question = ¿Restaurar el archivo `.ensemblr/settings.toml` del árbol de trabajo al último commit? Primero se guardará una copia del archivo editado.
# The restore dialog's confirm button.
repo-settings-restore-confirm = Restaurar
# The restore dialog's cancel button.
repo-settings-cancel = Cancelar
# Restored, with where the edited copy is. $path is that copy's path. Keep the `backticks`.
repo-settings-restored = Se restauró el archivo. La copia editada del árbol de trabajo está en `{ $path }`.

# Actions pane: the line over the prompts. Keep the file name.
repo-settings-actions-line = Tu texto guía cada acción solo para ti. Tus compañeros usan el texto compartido de settings.toml.
# Actions pane: the prompts' section title.
repo-settings-prompts = Instrucciones de las acciones
# A prompt's label, then the line under it.
repo-settings-prompt-code-review = Revisión de código
repo-settings-prompt-code-review-hint = Guía la acción del botón Revisar.
repo-settings-prompt-create-pr = Crear pull request o solicitud de fusión
repo-settings-prompt-create-pr-hint = Guía la acción Crear pull request o solicitud de fusión.
repo-settings-prompt-fix-errors = Corregir errores
repo-settings-prompt-fix-errors-hint = Guía la acción Corregir errores.
repo-settings-prompt-resolve-conflicts = Resolver conflictos
repo-settings-prompt-resolve-conflicts-hint = Guía la acción Resolver conflictos.
repo-settings-prompt-branch-rename = Nombres de ramas
repo-settings-prompt-branch-rename-hint = Guía los nombres que los agentes dan a las ramas.
repo-settings-prompt-general = Cada chat nuevo
repo-settings-prompt-general-hint = Precede al primer mensaje de cada chat nuevo de este proyecto.
# The committed text's label. Keep the file name.
repo-settings-shared = Compartido en settings.toml
# The chip of a prompt whose committed text applies. Keep the file name.
repo-settings-from-settings-toml = De settings.toml
# Where the shared text comes from instead, when it isn't committed. $source is a layer's name.
repo-settings-shared-from = De { $source }
# Shown when a prompt has no shared text.
repo-settings-no-shared = No hay texto compartido.

# The user's own text's label.
repo-settings-yours-label = Tu texto
# The user's own text's empty field.
repo-settings-yours-placeholder = Tu propio texto para esta acción
# Says that the user's own text wins over the shared text.
repo-settings-yours-wins = Tu texto sustituye al compartido solo para ti.

# Security pane: the section title.
repo-settings-permission-mode = Modo de permisos
# The line under it.
repo-settings-permission-line = Define qué pueden hacer sin preguntar los agentes de este proyecto en este equipo. Tiene prioridad el modo del espacio de trabajo.
# The choice that follows the lower layers. Keep the file name.
repo-settings-follow-config = Seguir config.json
# The same choice naming the mode it gives now. $mode is a Permission mode's name.
repo-settings-follow-config-mode = Seguir config.json: { $mode }
repo-settings-follow-config-hint = Modo definido para este proyecto en config.json.
# A Permission mode's name, then the line under it.
repo-settings-mode-workspace-trusted = Espacio de trabajo de confianza
repo-settings-mode-workspace-trusted-hint = Los agentes actúan libremente dentro del espacio de trabajo y piden permiso para actuar fuera.
repo-settings-mode-approval-required = Requiere aprobación
repo-settings-mode-approval-required-hint = Se pide permiso antes de cada escritura.
repo-settings-mode-read-only = Solo lectura
repo-settings-mode-read-only-hint = Los agentes no modifican nada.

# Environment pane: the variables in effect.
repo-settings-variables-in-effect = En uso
# The line under them.
repo-settings-variables-in-effect-line = Variables que reciben los agentes, scripts de ejecución y terminales de este proyecto, con su origen.
# Shown when the Project has no variables.
repo-settings-no-variables = Este proyecto no tiene variables.
# A variable that is the user's own.
repo-settings-variable-yours = Tu valor
# A variable's source. $source is a layer's name.
repo-settings-variable-from = De { $source }
# A variable's source when a higher layer hides the user's own. $from is the text of the source above.
repo-settings-variable-shadowed = { $from }, tiene prioridad sobre tu valor
# The user's own variables, as a section title.
repo-settings-yours = Tus variables
# The line under them. Keep NAME=value and the file names as they are.
repo-settings-yours-line = Una entrada NOMBRE=valor por línea, para este proyecto en este equipo. Para cada nombre, settings.toml tiene prioridad sobre tus variables y estas sobre config.json.
# A line that isn't NAME=value. $line is its number. Keep NAME=value as it is.
repo-settings-bad-variable = La línea { $line } debe tener el formato NOMBRE=valor, con un nombre compuesto de letras, dígitos y _. No se guardó nada.
