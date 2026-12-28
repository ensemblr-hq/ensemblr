## Projects and Folders: the Project view, Folder rows and menus, Folder modes and where a Folder is on this Machine.

# The Folder menu's Read and write choice, under its name.
projects-mode-read-write-detail = El agente puede leer y modificar los archivos de la carpeta.
# The Folder menu's Read only choice, under its name.
projects-mode-read-only-detail = El agente solo puede leer los archivos de la carpeta.
# Why a Task can't make one of its Project's Folders read and write.
projects-mode-project-keeps-read-only = El proyecto mantiene esta carpeta en solo lectura.
# The error shown when the daemon refused to make a Folder read and write.
projects-mode-switch-failed-read-write = No se pudo habilitar la lectura y escritura de la carpeta
# The error shown when the daemon refused to make a Folder read only.
projects-mode-switch-failed-read-only = No se pudo dejar la carpeta en solo lectura

# Under an unmapped Folder's name.
projects-folder-not-here = No está en este equipo
# Under an unmapped Folder's name when it was attached on another Machine. $machine is that Machine's name.
projects-folder-not-here-attached-on = No está en este equipo · Se adjuntó en { $machine }
# The composer's warning about one Folder with no path here. $name is the Folder's name.
projects-folder-warning-one = { $name } no está en este equipo.
# The composer's warning about several Folders with no path here. $names is a comma-separated list, $last the final name.
projects-folder-warning-many = { $names } y { $last } no están en este equipo.

# The confirmation before deleting a Project says what goes with it.
projects-delete-note = Se eliminarán las instrucciones y la memoria del proyecto. Sus tareas quedarán fuera de cualquier proyecto.
# The confirmation's question before deleting a Project. $name is the Project's name.
projects-delete-question = ¿Eliminar el proyecto «{ $name }»?

## The Folder chips and buttons in a Task's context line.

# The context line's button that attaches a Folder, shown with its label when the line has no Folder to read beside it.
projects-folder-add = Agregar carpeta
# The tooltip of the button that attaches a Folder.
projects-folder-attach = Adjuntar una carpeta
# The tooltip and label of the button that opens the Task's Scratch. The Scratch isn't a Folder, so the words don't call it one.
projects-open-scratch = Abrir carpeta de trabajo privada
# The tooltip of the arrow beside it, which opens the Task's other places.
projects-open-place = Abrir una carpeta de esta tarea
# A Folder chip's note when the Folder comes from the Task's Project. $project is the Project's name.
projects-folder-from-project = Del proyecto { $project }
# A line of a Folder chip's tooltip. $path is where the Folder was attached.
projects-folder-attached-as = Se adjuntó como { $path }
# A line of a Folder chip's tooltip. $machine is the Machine it was attached on.
projects-folder-attached-on = Se adjuntó en { $machine }
# The button on a Folder chip that forgets where the Folder is on this Machine; keep it short.
projects-folder-forget = Olvidar ruta asignada
# The tooltip of that button.
projects-folder-forget-tip = Olvidar esta ruta en este equipo
# The tooltip of the button that detaches a Folder from a Task.
projects-folder-detach-tip = Quitar esta carpeta adjunta

# The tooltip of the button that opens an attached Folder's menu.
projects-mode-tooltip = Lectura y escritura o solo lectura

## The Project view: its tabs' sections.

# The placeholder of the box a Project is renamed in.
projects-name-placeholder = Dale un nombre a este proyecto
# The button beside a list that couldn't be read; keep it short.
projects-try-again = Reintentar
# What the Instructions section says when it couldn't be read.
projects-read-failed-instructions = No se pudieron leer las instrucciones.
# What the Memory section says when it couldn't be read.
projects-read-failed-memory = No se pudo leer la memoria.
# What the Outputs section says when it couldn't be read.
projects-read-failed-outputs = No se pudieron leer los archivos generados.
# The Project header's button that starts a Task; keep it short.
projects-new-task = Nueva tarea
# The tooltip of that button.
projects-new-task-tip = Inicia una tarea en este proyecto con sus carpetas e instrucciones
# The tooltip of the Project header's menu button.
projects-actions = Acciones del proyecto

## The Instructions and Memory sections.

# What the Instructions section says while they are empty.
projects-instructions-empty = Todavía no hay instrucciones. Escribe cómo debe trabajar el agente en este proyecto, para quién es, qué debe tener en cuenta y qué debe evitar.
# The Instructions section's heading.
projects-instructions-heading = Instrucciones
# The line under the Instructions heading. Keep CLAUDE.md as it is.
projects-instructions-line = Claude Code, Codex y Pi siguen estas instrucciones en todas las tareas del proyecto. Se guardan en el archivo CLAUDE.md del proyecto.
# The button that opens the Instructions in the user's editor.
projects-edit-in-editor = Editar en el editor
# The Memory section's heading.
projects-memory-heading = Memoria
# The Connectors section's heading.
projects-connectors-heading = Conectores
# The note under a cut Instructions preview.
projects-instructions-truncated = Aquí se muestra el inicio. Selecciona «Editar en el editor» para ver el resto.

## The Outputs section.

# What the Outputs section says while it is empty.
projects-outputs-empty = Todavía no hay archivos generados. Aquí aparecen los archivos que las tareas del proyecto crean o modifican.
# The Outputs section's heading.
projects-outputs-heading = Archivos generados
# The line under the Outputs heading.
projects-outputs-line = Archivos creados o modificados por las tareas de este proyecto, con los cambios más recientes primero. Haz clic derecho en un archivo para ver más opciones.

## The Tasks section.

# What the Tasks section says while it is empty.
projects-tasks-empty = Todavía no hay tareas en este proyecto. Selecciona «Nueva tarea» para empezar una.
# How many Tasks the Project's list shows. $count is the number.
projects-tasks-summary = { $count ->
    [one] 1 tarea
   *[other] { $count } tareas, con las últimas activas primero
}
# The switch that lists the archived Tasks too. $count is how many are archived.
projects-show-archived = Mostrar archivadas ({ $count })
# The tag on an archived Task; keep it short.
projects-archived = Archivadas

## The Automations section.

# What the Automations section says while it is empty.
projects-automations-empty = Todavía no hay automatizaciones en este proyecto.
# The Automations section's heading.
projects-automations-heading = Automatizaciones
# The line under the Automations heading.
projects-automations-line = Automatizaciones de este proyecto. Cada ejecución es una tarea del proyecto.
# What an Automation row says when it never ran.
projects-automation-no-runs = Todavía no hay ejecuciones
# What an Automation row says about its last Run. $when is a relative time such as "2 hours ago".
projects-automation-last-run = Última ejecución: { $when }
# The tooltip of an Automation's switch while it is on.
projects-automation-pause-tip = Pausar el activador. «Ejecutar ahora» sigue disponible.
# The tooltip of an Automation's switch while it is off.
projects-automation-resume-tip = Permitir que el activador vuelva a iniciar ejecuciones
# The tooltip of the button that starts a new Automation in this Project.
projects-new-automation-tip = Inicia una automatización que se ejecuta en este proyecto

## The Folders section.

# What the Folders section says while it is empty.
projects-folders-empty = Todavía no hay carpetas. Adjunta una para dar acceso a sus archivos a todas las tareas de este proyecto.
# The Folders section's heading.
projects-folders-heading = Carpetas
# The line under the Folders heading.
projects-folders-line = Cada tarea de este proyecto recibe estas carpetas además de las suyas.
# The button that maps a Folder to a path on this Machine; keep it short.
projects-folder-map = Asignar ruta…
# The tooltip of that button.
projects-folder-map-tip = Elegir dónde está esta carpeta en este equipo
# The button that takes a Folder away from the Project; keep it short.
projects-folder-detach = Quitar
# The tooltip of that button.
projects-folder-detach-project-tip = Quita esta carpeta de las tareas del proyecto
# The tooltip of the button that attaches a Folder to every Task in the Project.
projects-folder-attach-project-tip = Da acceso a una carpeta a todas las tareas de este proyecto

## The Ensemblr section.

# The heading over the Ensemblr setting for this Project's Tasks.
projects-ensemblr-heading = Para las tareas de este proyecto

## The Project view's tab bar and summary line.

# A Project tab's name in the bar; keep it short.
projects-tab-tasks = Tareas
# A Project tab's name in the bar; keep it short.
projects-tab-outputs = Archivos generados
# A Project tab's name in the bar; keep it short.
projects-tab-folders = Carpetas
# A Project tab's name in the bar; keep it short.
projects-tab-automations = Automatizaciones
# A Project tab's name in the bar; keep it short.
projects-tab-instructions = Instrucciones
# A Project tab's name in the bar; keep it short.
projects-tab-memory = Memoria
# A Project tab's name in the bar; keep it short.
projects-tab-connectors = Conectores
# A Project tab's name in the bar; keep it short.
# Same as English.
projects-tab-ensemblr = Ensemblr
# The line under a Project's name. $folders is how many Folders, $tasks how many Tasks (archived ones don't count), $automations how many Automations. A count of none starts with a capital only at the line's start in English.
projects-summary = { $folders ->
        [0] Sin carpetas
        [one] 1 carpeta
       *[other] { $folders } carpetas
    }, { $tasks ->
        [0] sin tareas
        [one] 1 tarea
       *[other] { $tasks } tareas
    }, { $automations ->
        [0] sin automatizaciones
        [one] 1 automatización
       *[other] { $automations } automatizaciones
    }

## The Memory section.

# What the Memory section says when nothing is remembered yet.
projects-memory-empty = Todavía no hay nada. Las tareas guardan aquí lo que aprenden al trabajar en este proyecto. Todos los agentes lo leen.
# What the Memory section says under its title.
projects-memory-line = Lo que recuerdan las tareas de este proyecto, sea cual sea el agente que las ejecutó. Claude Code, Codex y Pi pueden leerlo y ampliarlo.
# The question before deleting a Memory file. $name is the file's name.
projects-memory-delete-question = ¿Eliminar «{ $name }» de la memoria?
# What deleting a Memory file takes with it.
projects-memory-delete-note = Las tareas de este proyecto dejarán de recordarlo, sea cual sea su agente. También se eliminará su entrada del índice. Esta acción es irreversible.
# What the Memory section calls the index file.
projects-memory-index = Índice

## The question before detaching a Folder from a Project.

# The question's title. $folder is the Folder's name, $project the Project's.
projects-detach-question = ¿Quitar «{ $folder }» de «{ $project }»?
# What detaching does when no Task is in the Project.
projects-detach-losing-none = Todavía no está adjunta a ninguna tarea del proyecto y no se adjuntará a las nuevas.
# What detaching does to the Project's only Task.
projects-detach-losing-one = La tarea del proyecto pierde el acceso.
# What detaching does when all the Project's Tasks lose the Folder. $count
# is how many Tasks.
projects-detach-losing-many = Las { $count } tareas del proyecto pierden el acceso.
# What detaching does when the Project has Tasks and none of them loses
# the Folder.
projects-detach-losing-nobody = Ninguna tarea del proyecto pierde el acceso.
# What detaching does when one of several Tasks loses the Folder.
projects-detach-losing-some-one = Una de las tareas del proyecto pierde el acceso.
# What detaching does when some Tasks lose the Folder. $count is how many.
projects-detach-losing-some-many = { $count } de las tareas del proyecto pierden el acceso.
# What happens to the only Task that loses the Folder when it is working.
projects-detach-busy-only = Está en curso y se detiene de inmediato.
# What happens when one of the Tasks that lose the Folder is working.
projects-detach-busy-one = Una está en curso y se detiene de inmediato.
# What happens when several of those Tasks are working. $busy is how many.
projects-detach-busy-many = Hay { $busy } en curso que se detienen de inmediato.
# What happens to the files.
projects-detach-nothing-deleted = No se elimina nada: la carpeta y sus archivos se quedan donde están.

# The line under the Ensemblr setting's heading.
projects-ensemblr-line = Configuración que recibe cada tarea de este proyecto, salvo que la propia tarea la cambie. Además, la tarea necesita un proyecto de Ensemblr vinculado abajo.
