## Projects and Folders: the Project view, Folder rows and menus, Folder modes and where a Folder is on this Machine.

# The Folder menu's Read and write choice, under its name.
projects-mode-read-write-detail = L’agent peut lire et modifier les fichiers qu’il contient.
# The Folder menu's Read only choice, under its name.
projects-mode-read-only-detail = L’agent peut lire les fichiers qu’il contient, sans les modifier.
# Why a Task can't make one of its Project's Folders read and write.
projects-mode-project-keeps-read-only = Le projet garde ce dossier en lecture seule.
# The error shown when the daemon refused to make a Folder read and write.
projects-mode-switch-failed-read-write = Impossible de passer le dossier en lecture et écriture
# The error shown when the daemon refused to make a Folder read only.
projects-mode-switch-failed-read-only = Impossible de passer le dossier en lecture seule

# Under an unmapped Folder's name.
projects-folder-not-here = Absent de cette machine
# Under an unmapped Folder's name when it was attached on another Machine. $machine is that Machine's name.
projects-folder-not-here-attached-on = Absent de cette machine · Joint sur { $machine }
# The composer's warning about one Folder with no path here. $name is the Folder's name.
projects-folder-warning-one = { $name } n’est pas sur cette machine.
# The composer's warning about several Folders with no path here. $names is a comma-separated list, $last the final name.
projects-folder-warning-many = { $names } et { $last } ne sont pas sur cette machine.

# The confirmation before deleting a Project says what goes with it.
projects-delete-note = Les instructions et la mémoire du projet seront supprimées. Ses tâches resteront, hors de tout projet.
# The confirmation's question before deleting a Project. $name is the Project's name.
projects-delete-question = Supprimer le projet « { $name } » ?

## The Folder chips and buttons in a Task's context line.

# The context line's button that attaches a Folder, shown with its label when the line has no Folder to read beside it.
projects-folder-add = Ajouter un dossier
# The tooltip of the button that attaches a Folder.
projects-folder-attach = Joindre un dossier
# The tooltip and label of the button that opens the Task's Scratch. The Scratch isn't a Folder, so the words don't call it one.
projects-open-scratch = Ouvrir le brouillon
# The tooltip of the arrow beside it, which opens the Task's other places.
projects-open-place = Ouvrir un dossier de cette tâche
# A Folder chip's note when the Folder comes from the Task's Project. $project is the Project's name.
projects-folder-from-project = Du projet { $project }
# A line of a Folder chip's tooltip. $path is where the Folder was attached.
projects-folder-attached-as = Joint comme { $path }
# A line of a Folder chip's tooltip. $machine is the Machine it was attached on.
projects-folder-attached-on = Joint sur { $machine }
# The button on a Folder chip that forgets where the Folder is on this Machine; keep it short.
projects-folder-forget = Oublier le lien
# The tooltip of that button.
projects-folder-forget-tip = Oublier ce chemin sur cette machine
# The tooltip of the button that detaches a Folder from a Task.
projects-folder-detach-tip = Détacher ce dossier

# The tooltip of the button that opens an attached Folder's menu.
projects-mode-tooltip = Lecture et écriture, ou lecture seule

## The Project view: its tabs' sections.

# The placeholder of the box a Project is renamed in.
projects-name-placeholder = Nommer ce projet
# The button beside a list that couldn't be read; keep it short.
projects-try-again = Réessayer
# What the Instructions section says when it couldn't be read.
projects-read-failed-instructions = Impossible de lire les instructions.
# What the Memory section says when it couldn't be read.
projects-read-failed-memory = Impossible de lire la mémoire.
# What the Outputs section says when it couldn't be read.
projects-read-failed-outputs = Impossible de lire les résultats.
# The Project header's button that starts a Task; keep it short.
projects-new-task = Nouvelle tâche
# The tooltip of that button.
projects-new-task-tip = Démarre une tâche dans ce projet, avec ses dossiers et ses instructions
# The tooltip of the Project header's menu button.
projects-actions = Actions du projet

## The Instructions and Memory sections.

# What the Instructions section says while they are empty.
projects-instructions-empty = Pas encore d’instructions. Écrivez comment l’agent doit travailler dans ce projet : pour qui, ce qu’il faut garder en tête, ce qu’il faut éviter.
# The Instructions section's heading.
# Same as English.
projects-instructions-heading = Instructions
# The line under the Instructions heading. Keep CLAUDE.md as it is.
projects-instructions-line = Chaque agent les suit dans chaque tâche de ce projet : Claude Code, Codex et Pi. C’est le CLAUDE.md du projet.
# The button that opens the Instructions in the user's editor.
projects-edit-in-editor = Modifier dans l’éditeur
# The Memory section's heading.
projects-memory-heading = Mémoire
# The Connectors section's heading.
projects-connectors-heading = Connecteurs
# The note under a cut Instructions preview.
projects-instructions-truncated = Début affiché. « Modifier dans l’éditeur » montre tout.

## The Outputs section.

# What the Outputs section says while it is empty.
projects-outputs-empty = Pas encore de résultats. Les fichiers que les tâches de ce projet créent ou modifient apparaissent ici.
# The Outputs section's heading.
projects-outputs-heading = Résultats
# The line under the Outputs heading.
projects-outputs-line = Les fichiers que les tâches de ce projet ont créés ou modifiés, les plus récents d’abord. Clic droit sur l’un d’eux pour en savoir plus.

## The Tasks section.

# What the Tasks section says while it is empty.
projects-tasks-empty = Aucune tâche dans ce projet pour l’instant. « Nouvelle tâche » en démarre une.
# How many Tasks the Project's list shows. $count is the number.
projects-tasks-summary = { $count ->
    [one] 1 tâche
   *[other] { $count } tâches, les plus récemment actives d’abord
}
# The switch that lists the archived Tasks too. $count is how many are archived.
projects-show-archived = Afficher les archivées ({ $count })
# The tag on an archived Task; keep it short.
projects-archived = Archivée

## The Automations section.

# What the Automations section says while it is empty.
projects-automations-empty = Aucune automatisation ne s’exécute encore dans ce projet.
# The Automations section's heading.
projects-automations-heading = Automatisations
# The line under the Automations heading.
projects-automations-line = Les automatisations qui s’exécutent dans ce projet. Chaque exécution est une tâche de ce projet.
# What an Automation row says when it never ran.
projects-automation-no-runs = Pas encore d’exécution
# What an Automation row says about its last Run. $when is a relative time such as "2 hours ago".
projects-automation-last-run = Dernière exécution { $when }
# The tooltip of an Automation's switch while it is on.
projects-automation-pause-tip = Mettre le déclencheur en pause. « Exécuter maintenant » reste possible.
# The tooltip of an Automation's switch while it is off.
projects-automation-resume-tip = Laisser le déclencheur lancer de nouveau des exécutions
# The tooltip of the button that starts a new Automation in this Project.
projects-new-automation-tip = Crée une automatisation qui s’exécute dans ce projet

## The Folders section.

# What the Folders section says while it is empty.
projects-folders-empty = Pas encore de dossier. Joignez-en un pour donner ses fichiers à chaque tâche de ce projet.
# The Folders section's heading.
projects-folders-heading = Dossiers
# The line under the Folders heading.
projects-folders-line = Chaque tâche de ce projet reçoit ces dossiers, en plus des siens.
# The button that maps a Folder to a path on this Machine; keep it short.
projects-folder-map = Lier…
# The tooltip of that button.
projects-folder-map-tip = Choisir où se trouve ce dossier sur cette machine
# The button that takes a Folder away from the Project; keep it short.
projects-folder-detach = Détacher
# The tooltip of that button.
projects-folder-detach-project-tip = Retire ce dossier aux tâches du projet
# The tooltip of the button that attaches a Folder to every Task in the Project.
projects-folder-attach-project-tip = Donne un dossier à chaque tâche de ce projet

## The Ensemblr section.

# The heading over the Ensemblr setting for this Project's Tasks.
projects-ensemblr-heading = Pour les tâches de ce projet

## The Project view's tab bar and summary line.

# A Project tab's name in the bar; keep it short.
projects-tab-tasks = Tâches
# A Project tab's name in the bar; keep it short.
projects-tab-outputs = Résultats
# A Project tab's name in the bar; keep it short.
projects-tab-folders = Dossiers
# A Project tab's name in the bar; keep it short.
projects-tab-automations = Automatisations
# A Project tab's name in the bar; keep it short.
# Same as English.
projects-tab-instructions = Instructions
# A Project tab's name in the bar; keep it short.
projects-tab-memory = Mémoire
# A Project tab's name in the bar; keep it short.
projects-tab-connectors = Connecteurs
# A Project tab's name in the bar; keep it short.
# Same as English.
projects-tab-ensemblr = Ensemblr
# The line under a Project's name. $folders is how many Folders, $tasks how many Tasks (archived ones don't count), $automations how many Automations. A count of none starts with a capital only at the line's start in English.
projects-summary = { $folders ->
        [0] Aucun dossier
        [one] 1 dossier
       *[other] { $folders } dossiers
    }, { $tasks ->
        [0] aucune tâche
        [one] 1 tâche
       *[other] { $tasks } tâches
    }, { $automations ->
        [0] aucune automatisation
        [one] 1 automatisation
       *[other] { $automations } automatisations
    }

## The Memory section.

# What the Memory section says when nothing is remembered yet.
projects-memory-empty = Rien pour l’instant. Les tâches de ce projet y enregistrent ce qu’elles apprennent en travaillant, et chaque agent le lit.
# What the Memory section says under its title.
projects-memory-line = Ce dont se souviennent les tâches de ce projet, quel que soit l’agent qui les a exécutées. Claude Code, Codex et Pi le lisent tous et y ajoutent des éléments.
# The question before deleting a Memory file. $name is the file's name.
projects-memory-delete-question = Supprimer « { $name } » de la mémoire ?
# What deleting a Memory file takes with it.
projects-memory-delete-note = Les tâches de ce projet cessent de s’en souvenir, quel que soit l’agent utilisé, et sa ligne dans l’index disparaît avec lui. Cette action est irréversible.
# What the Memory section calls the index file.
# Same as English.
projects-memory-index = Index

## The question before detaching a Folder from a Project.

# The question's title. $folder is the Folder's name, $project the Project's.
projects-detach-question = Détacher « { $folder } » de « { $project } » ?
# What detaching does when no Task is in the Project.
projects-detach-losing-none = Aucune tâche du projet ne l’a encore, et les nouvelles ne l’auront pas.
# What detaching does to the Project's only Task.
projects-detach-losing-one = La tâche du projet n’y a plus accès.
# What detaching does when all the Project's Tasks lose the Folder. $count
# is how many Tasks.
projects-detach-losing-many = Les { $count } tâches du projet n’y ont plus accès.
# What detaching does when the Project has Tasks and none of them loses
# the Folder.
projects-detach-losing-nobody = Aucune tâche du projet n’y perd l’accès.
# What detaching does when one of several Tasks loses the Folder.
projects-detach-losing-some-one = L’une des tâches du projet n’y a plus accès.
# What detaching does when some Tasks lose the Folder. $count is how many.
projects-detach-losing-some-many = { $count } des tâches du projet n’y ont plus accès.
# What happens to the only Task that loses the Folder when it is working.
projects-detach-busy-only = Elle travaille en ce moment et s’arrête aussitôt.
# What happens when one of the Tasks that lose the Folder is working.
projects-detach-busy-one = L’une d’elles travaille en ce moment et s’arrête aussitôt.
# What happens when several of those Tasks are working. $busy is how many.
projects-detach-busy-many = { $busy } d’entre elles travaillent en ce moment et s’arrêtent aussitôt.
# What happens to the files.
projects-detach-nothing-deleted = Rien n’est supprimé : le dossier et ses fichiers restent où ils sont.

# The line under the Ensemblr setting's heading.
projects-ensemblr-line = Ce que reçoit chaque tâche de ce projet, sauf si la tâche le change. Une tâche a aussi besoin d’un projet Ensemblr lié ci-dessous.

