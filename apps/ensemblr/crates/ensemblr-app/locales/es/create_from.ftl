## Create from…'s words, and the Project header menu's that open it and its neighbours.

# A tab's name. Case: pull-requests.
create_from-tab-pull-requests = { $forge ->
    [gitlab] Solicitudes de fusión
   *[other] Pull requests
}
# A tab's name. Case: branches.
create_from-tab-branches = Ramas
# A tab's name. Case: issues.
create_from-tab-issues = Incidencias
# What the search field says it searches, on `tab`. Case: pull-requests.
create_from-search-pull-requests = Buscar por título, número o autor
# What the search field says it searches, on `tab`. Case: branches.
create_from-search-branches = Buscar por nombre
# What the search field says it searches, on `tab`. Case: issues.
create_from-search-issues = Buscar por ID o título de la incidencia
# The list while the daemon is asked.
create_from-loading = Cargando…
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests = { $forge ->
    [gitlab] No hay solicitudes de fusión que coincidan con tu búsqueda.
   *[other] No hay pull requests que coincidan con tu búsqueda.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests-2 = { $forge ->
    [gitlab] No hay solicitudes de fusión abiertas.
   *[other] No hay pull requests abiertas.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches = No hay ramas que coincidan con tu búsqueda.
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches-2 = No hay ramas.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues = No hay incidencias pendientes de iniciar en este repositorio que coincidan.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues-2 = No hay incidencias pendientes de iniciar en este repositorio.
# The Pull requests tab of a Project with no GitHub or GitLab remote.
create_from-not-on-forge = Este proyecto no tiene un remoto de GitHub ni de GitLab, así que aquí no aparecen pull requests ni solicitudes de fusión.
# The default choice in the Issues tab's Linear and Kaneo project filter.
create_from-all-projects = Todos los proyectos de Linear y Kaneo
create_from-issues-loading = Cargando las incidencias de { $machine }…
# The Issues list with nothing in it because the repository's Machine can't be reached. $machine is its name.
create_from-issues-offline = No se puede conectar con { $machine }, así que no se pueden cargar sus incidencias. Se cargarán cuando vuelva a conectarse.
# The Issues list with nothing in it because $machine's issues couldn't be read.
create_from-issues-failed = No se pudieron cargar las incidencias de { $machine }.
# The button from an empty Issues list to the Issues view.
create_from-open-issues = Abrir Incidencias
# The destination Machine picker's tooltip; the picker shows the Machine's name.
create_from-machine-tip = Ordenador que crea el Workspace
# The destination Project button's tooltip.
create_from-workspace-destination = Destino del espacio de trabajo
# The button that cuts a new branch.
create_from-create = Crear
# The button that takes a branch over, its pull request with it.
create_from-continue = Continuar
# See [`CONTINUE`].
create_from-continue-tip = Trabaja directamente en esta rama. Su pull request o solicitud de fusión queda vinculada al espacio de trabajo.
# The button that opens the Workspace that has the branch.
create_from-open = Abrir
# The button that cuts a new branch from the row's tip.
create_from-new-branch = Nueva rama
# See [`NEW_BRANCH`].
create_from-new-branch-tip = Crea una rama desde el último commit de esta. Los cambios se fusionan en esta rama.
# Why a fork's pull request has no button.
create_from-from-a-fork = Desde un fork
# The chosen row's button while its Workspace is made.
create_from-creating = Creando…
# The chosen row's button after its Workspace couldn't be made.
create_from-try-again = Reintentar
# Why nothing was made: the Project makes one Workspace at a time.
create_from-one-at-a-time = Ya se está creando un espacio de trabajo en este proyecto. Vuelve a intentarlo en unos instantes.
# A draft pull request's tag: its author and that it is a draft. $author is the author's login.
create_from-author-draft = { $author } · Borrador
# A branch only the remote has.
create_from-remote = Remota
# The Project header menu's items, in Title Case as every menu is.
create_from-new-workspace = Nuevo espacio de trabajo
# See [`NEW_WORKSPACE`].
create_from-create-from = Crear espacio de trabajo desde…
# See [`NEW_WORKSPACE`].
create_from-workspace-archive = Espacios de trabajo archivados
# See [`NEW_WORKSPACE`].
create_from-repository-settings = Configuración del repositorio
# See [`NEW_WORKSPACE`].
create_from-delete-repository = Eliminar repositorio…
# The delete dialog's title.
create_from-delete-title = ¿Eliminar { $project }?
# What deleting a Project with no live Workspace does.
create_from-delete-body = { $archived ->
        [0] Ensemblr deja de seguir el repositorio. La carpeta { $path } y todo su contenido se conservan en el disco.
        [one] Ensemblr deja de seguir el repositorio y su espacio de trabajo archivado. La carpeta { $path } y todo su contenido se conservan en el disco.
       *[other] Ensemblr deja de seguir el repositorio y sus { $archived } espacios de trabajo archivados. La carpeta { $path } y todo su contenido se conservan en el disco.
    }
# The delete dialog's title while live Workspaces block it: it says what holds instead of asking what it can't do.
create_from-delete-blocked-title = Aún no se puede eliminar { $project }
# Why a Project with live Workspaces can't be deleted yet.
create_from-delete-blocked = { $live ->
        [one] Archiva primero su espacio de trabajo. Ensemblr solo elimina repositorios sin espacios de trabajo activos.
       *[other] Archiva primero sus { $live } espacios de trabajo. Ensemblr solo elimina repositorios sin espacios de trabajo activos.
    }
create_from-delete-locked = { $locked ->
        [one] Tiene { $locked } espacio de trabajo archivado y bloqueado. Desbloquéalo o elimínalo primero en el Historial.
       *[other] Tiene { $locked } espacios de trabajo archivados y bloqueados. Desbloquéalos o elimínalos primero en el Historial.
    }
# The delete dialog's red button.
create_from-delete = Eliminar repositorio
# The delete dialog's button when nothing can be done yet.
create_from-close = Cerrar
