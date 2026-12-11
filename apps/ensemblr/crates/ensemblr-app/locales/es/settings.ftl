## Phase 15's command labels, Settings pane names, theme names, and what a
## settings refusal or notice says.

# Menu and palette label: opens the Settings window.
settings-command-open-settings = Configuración…
# Menu and palette label: closes the Settings window.
settings-command-close-settings = Cerrar configuración
# Menu and palette label: opens Repository Settings.
settings-command-open-repo-settings = Configuración del repositorio…
# Menu and palette label: opens the command palette.
settings-command-show-palette = Paleta de comandos…
# Menu and palette label: runs the setup wizard.
settings-command-run-setup-wizard = Asistente de configuración…
# Menu and palette label: checks the setup again.
settings-command-recheck-setup = Volver a comprobar la configuración
# Menu and palette label: copies the diagnostics bundle to the clipboard.
settings-command-copy-diagnostics = Copiar paquete de diagnóstico
# Menu and palette label: opens the file config.json; keep config.json as it is.
settings-command-open-config-file = Abrir config.json
# Menu and palette label: opens the Workspace in the user's primary editor.
settings-command-open-in-primary = Abrir en editor
# Menu and palette label: opens the Open in menu.
settings-command-open-in-menu = Abrir en…
# Palette label for opening in a specific app.
settings-command-open-in-target = Abrir en
# Menu and palette label: copies the Workspace's path.
settings-command-copy-path = Copiar ruta
# Menu and palette label: opens a GitHub Project.
settings-command-open-github-project = Abrir proyecto de GitHub…
# Menu and palette label: opens a GitLab Project.
settings-command-open-gitlab-project = Abrir proyecto de GitLab…
# Menu and palette label: starts a Quick Start Project.
settings-command-quick-start = Inicio rápido…

# View's submenu of Settings panes.
settings-submenu-settings = Configuración
# View's submenu of themes.
settings-submenu-appearance = Apariencia

# A Settings pane's name, in the nav and after "Settings:" in the palette.
settings-pane-about = Acerca de
# Same as English.
settings-pane-general = General
settings-pane-models = Modelos
settings-pane-harnesses = Ejecutores
# The panes of environment variables. Not "Environments", so they don't read as the Environments pane of Machines.
# Same as English.
settings-pane-variables = Variables
# Same as English.
settings-pane-git = Git
settings-pane-appearance = Apariencia
settings-pane-integrations = Integraciones
# The pane of Machines (Environments).
settings-pane-environments = Entornos
settings-pane-diagnostics = Diagnóstico
settings-pane-shortcuts = Atajos
# Same as English.
settings-pane-experimental = Experimental
settings-pane-secrets = Secretos
# Same as English.
settings-pane-scripts = Scripts
settings-pane-settings-file = Archivo de configuración
settings-pane-actions = Acciones
settings-pane-security = Seguridad

# A theme's name. "Match System" follows the operating system's light or dark setting.
settings-theme-system = Según el sistema
settings-theme-light = Claro
settings-theme-dark = Oscuro

# A refusal, shown in a toast or under the row it is about.
settings-failure-locked = Esta opción está administrada y no se puede cambiar aquí.
settings-failure-invalid = El valor no es válido para esta opción. Se conservó el anterior.
settings-failure-not-writable = Los agentes no pueden cambiar esta opción. Puedes cambiarla en Configuración.
settings-failure-config-changed = config.json siguió cambiando mientras Ensemblr intentaba guardar. No se guardó nada. Vuelve a intentarlo.
# $variable is the name of an environment variable.
settings-failure-root-from-environment = { $variable } define la carpeta raíz, así que no se puede cambiar aquí.
settings-failure-unknown-open-target = Esa aplicación ya no está disponible. Actualiza la lista y elige otra.
settings-failure-launch-failed = La aplicación no se inició.
# $status is the exit status number.
settings-failure-launch-exited = La aplicación no se inició. Terminó con el estado { $status }.
settings-failure-preview-stale = La configuración cambió después de la vista previa. Vuelve a previsualizar la fusión.
# $count is the number of conflicts.
settings-failure-merge-conflicted = { $count ->
    [one] La fusión tiene { $count } conflicto. Ningún archivo cambió. Resuélvelo a mano.
   *[other] La fusión tiene { $count } conflictos. Ningún archivo cambió. Resuélvelos a mano.
}
settings-failure-root-settings-staged = El settings.toml del proyecto tiene cambios preparados o en conflicto. No se restauró.
settings-failure-publish-failed = GitHub no creó el repositorio. No se creó nada.

# Why a file wasn't written. $path is the file's path.
settings-write-permission-denied = Ensemblr no tiene permiso para escribir en { $path }.
settings-write-no-space = El disco está lleno y no se pudo escribir en { $path }.
settings-write-read-only = { $path } está en un disco de solo lectura.
settings-write-other = Ensemblr no pudo escribir en { $path }. Consulta su registro.

# Why a folder can't be the root.
settings-root-relative = Elige la carpeta mediante su ruta completa.
settings-root-not-a-directory = La ruta corresponde a un archivo. Elige una carpeta.
settings-root-not-writable = Ensemblr no puede escribir en esa carpeta.
# $entries is the number of other items in the folder.
settings-root-unmanaged-content = { $entries ->
    [one] Esa carpeta ya contiene { $entries } elemento. Elige una carpeta vacía o una que Ensemblr ya haya usado.
   *[other] Esa carpeta ya contiene { $entries } elementos. Elige una carpeta vacía o una que Ensemblr ya haya usado.
}
settings-root-forbidden = Esa carpeta pertenece a Ensemblr 0.2 o a Concierge. Elige otra.

# A notice: why a new Project wasn't published to GitHub.
settings-notice-publish-gh-missing = El proyecto se queda en este equipo por ahora porque gh no está instalado.
settings-notice-publish-gh-signed-out = El proyecto se queda en este equipo por ahora porque gh no tiene una sesión iniciada.
# A notice: why a new Project wasn't published to GitLab.
settings-notice-publish-glab-missing = El proyecto se queda en este ordenador por ahora: glab no está instalado.
settings-notice-publish-glab-signed-out = El proyecto se queda en este ordenador por ahora: glab no tiene una sesión iniciada.
settings-notice-publish-owner-refused = El proyecto se queda en este equipo por ahora porque ese propietario no admite repositorios nuevos.
settings-notice-publish-failed = El proyecto se queda en este equipo por ahora porque GitHub rechazó su creación.
# A notice after the root moved. $count is the number of repositories in the new root's repos folder that aren't Projects yet.
settings-notice-unregistered-clones = { $count ->
    [one] Hay un repositorio en la carpeta repos de la nueva raíz que aún no es un proyecto. Usa Abrir proyecto… para agregarlo.
   *[other] Hay { $count } repositorios en la carpeta repos de la nueva raíz que aún no son proyectos. Usa Abrir proyecto… para agregarlos.
}
# Open GitLab project's title.
settings-gitlab-title = Clonar repositorio de GitLab
# The label above its address field.
settings-gitlab-address = Dirección del repositorio
# Its address field's placeholder. Say that a host, a group path or a URL all work.
settings-gitlab-filter = Busca repositorios o pega grupo/proyecto o una URL
# The label above its host select. Shown when the user is signed in to more than one GitLab host.
settings-gitlab-host = Host de GitLab
# The label above its list.
settings-gitlab-recent = Repositorios recientes
# What the list says when nothing matches the address.
settings-gitlab-no-projects = Ningún repositorio coincide. Pega host/grupo/proyecto o una URL para clonarlo.
# The pill of a project only the host's signed-in users see. Keep it short.
settings-gitlab-internal = Interno
# What the list says when the user isn't signed in to any GitLab host.
settings-gitlab-signed-out = Inicia sesión con glab para ver tus repositorios de GitLab. Aun así puedes pegar una dirección para clonarlo.
# Quick start: the label above the forge choice.
settings-quick-start-forge = Publicar en
# Quick start: a forge and the host it is on, in the forge menu. $forge is `github`, `gitlab` or `other`; $host is the host.
# Same as English.
settings-forge-choice = { $forge ->
    [github] GitHub
    [gitlab] GitLab · { $host }
   *[other] { $host }
}
# Quick start's owner label when the forge is GitLab.
settings-quick-start-gitlab-owner = Grupo de GitLab
# The owner select while `glab` is asked for the groups.
settings-quick-start-gitlab-loading = Consultando a GitLab tus grupos…
# Quick start's note when GitLab has no namespace to publish under.
settings-quick-start-gitlab-local-only = Se queda en este ordenador: GitLab no tiene una sesión iniciada.
# A GitLab namespace the user owns, among the owners. $path is the namespace.
settings-quick-start-gitlab-you = { $path } (tú)
