## Projects and Folders: the Project view, Folder rows and menus, Folder modes and where a Folder is on this Machine.

# The Folder menu's Read and write choice, under its name.
projects-mode-read-write-detail = The agent can read and change the files in it.
# The Folder menu's Read only choice, under its name.
projects-mode-read-only-detail = The agent can read the files in it but not change them.
# Why a Task can't make one of its Project's Folders read and write.
projects-mode-project-keeps-read-only = The Project keeps this Folder read only.
# The error shown when the daemon refused to make a Folder read and write.
projects-mode-switch-failed-read-write = Couldn't make the Folder read and write
# The error shown when the daemon refused to make a Folder read only.
projects-mode-switch-failed-read-only = Couldn't make the Folder read only

# Under an unmapped Folder's name.
projects-folder-not-here = Not on this Machine
# Under an unmapped Folder's name when it was attached on another Machine. $machine is that Machine's name.
projects-folder-not-here-attached-on = Not on this Machine · Attached on { $machine }
# The composer's warning about one Folder with no path here. $name is the Folder's name.
projects-folder-warning-one = { $name } isn't on this Machine.
# The composer's warning about several Folders with no path here. $names is a comma-separated list, $last the final name.
projects-folder-warning-many = { $names } and { $last } aren't on this Machine.

# The confirmation before deleting a Project says what goes with it.
projects-delete-note = The Project's Instructions and Memory will be deleted. Its Tasks will remain outside any Project.
# The confirmation's question before deleting a Project. $name is the Project's name.
projects-delete-question = Delete the Project “{ $name }”?

## The Folder chips and buttons in a Task's context line.

# The context line's button that attaches a Folder, shown with its label when the line has no Folder to read beside it.
projects-folder-add = Add Folder
# The tooltip of the button that attaches a Folder.
projects-folder-attach = Attach a Folder
# The tooltip and label of the button that opens the Task's Scratch. The Scratch isn't a Folder, so the words don't call it one.
projects-open-scratch = Open Scratch
# The tooltip of the arrow beside it, which opens the Task's other places.
projects-open-place = Open a Folder of this Task
# A Folder chip's note when the Folder comes from the Task's Project. $project is the Project's name.
projects-folder-from-project = From the Project { $project }
# A line of a Folder chip's tooltip. $path is where the Folder was attached.
projects-folder-attached-as = Attached as { $path }
# A line of a Folder chip's tooltip. $machine is the Machine it was attached on.
projects-folder-attached-on = Attached on { $machine }
# The button on a Folder chip that forgets where the Folder is on this Machine; keep it short.
projects-folder-forget = Forget mapping
# The tooltip of that button.
projects-folder-forget-tip = Forget this path on this Machine
# The tooltip of the button that detaches a Folder from a Task.
projects-folder-detach-tip = Detach this Folder

# The tooltip of the button that opens an attached Folder's menu.
projects-mode-tooltip = Read and write or read only

## The Project view: its tabs' sections.

# The placeholder of the box a Project is renamed in.
projects-name-placeholder = Name this Project
# The button beside a list that couldn't be read; keep it short.
projects-try-again = Try again
# What the Instructions section says when it couldn't be read.
projects-read-failed-instructions = Couldn't read the Instructions.
# What the Memory section says when it couldn't be read.
projects-read-failed-memory = Couldn't read the Memory.
# What the Outputs section says when it couldn't be read.
projects-read-failed-outputs = Couldn't read the Outputs.
# The Project header's button that starts a Task; keep it short.
projects-new-task = New Task
# The tooltip of that button.
projects-new-task-tip = Starts a Task in this Project, with its Folders and Instructions
# The tooltip of the Project header's menu button.
projects-actions = Project actions

## The Instructions and Memory sections.

# What the Instructions section says while they are empty.
projects-instructions-empty = No Instructions yet. Write down how the agent should work in this Project: who it's for, what to keep in mind, what to avoid.
# The Instructions section's heading.
projects-instructions-heading = Instructions
# The line under the Instructions heading. Keep CLAUDE.md as it is.
projects-instructions-line = Every agent follows these in every Task of this Project: Claude Code, Codex and Pi. They're the Project's CLAUDE.md.
# The button that opens the Instructions in the user's editor.
projects-edit-in-editor = Edit in editor
# The Memory section's heading.
projects-memory-heading = Memory
# The Connectors section's heading.
projects-connectors-heading = Connectors
# The note under a cut Instructions preview.
projects-instructions-truncated = Showing the start. Edit in editor shows all of it.

## The Outputs section.

# What the Outputs section says while it is empty.
projects-outputs-empty = No Outputs yet. The files this Project's Tasks make or change show up here.
# The Outputs section's heading.
projects-outputs-heading = Outputs
# The line under the Outputs heading.
projects-outputs-line = The files this Project's Tasks made or changed, the most recently changed first. Right-click one for more.

## The Tasks section.

# What the Tasks section says while it is empty.
projects-tasks-empty = No Tasks in this Project yet. New Task starts one.
# How many Tasks the Project's list shows. $count is the number.
projects-tasks-summary = { $count ->
    [one] 1 Task
   *[other] { $count } Tasks, most recently active first
}
# The switch that lists the archived Tasks too. $count is how many are archived.
projects-show-archived = Show archived ({ $count })
# The tag on an archived Task; keep it short.
projects-archived = Archived

## The Automations section.

# What the Automations section says while it is empty.
projects-automations-empty = No Automations run in this Project yet.
# The Automations section's heading.
projects-automations-heading = Automations
# The line under the Automations heading.
projects-automations-line = Automations that run in this Project. Each Run is a Task in it.
# What an Automation row says when it never ran.
projects-automation-no-runs = No Runs yet
# What an Automation row says about its last Run. $when is a relative time such as "2 hours ago".
projects-automation-last-run = Last Run { $when }
# The tooltip of an Automation's switch while it is on.
projects-automation-pause-tip = Pause the Trigger. Run now still works.
# The tooltip of an Automation's switch while it is off.
projects-automation-resume-tip = Let the Trigger start Runs again
# The tooltip of the button that starts a new Automation in this Project.
projects-new-automation-tip = Starts an Automation that runs in this Project

## The Folders section.

# What the Folders section says while it is empty.
projects-folders-empty = No Folders yet. Attach one to give every Task in this Project the files in it.
# The Folders section's heading.
projects-folders-heading = Folders
# The line under the Folders heading.
projects-folders-line = Every Task in this Project gets these Folders, on top of any of its own.
# The button that maps a Folder to a path on this Machine; keep it short.
projects-folder-map = Map…
# The tooltip of that button.
projects-folder-map-tip = Choose where this Folder is on this Machine
# The button that takes a Folder away from the Project; keep it short.
projects-folder-detach = Detach
# The tooltip of that button.
projects-folder-detach-project-tip = Takes this Folder away from the Project's Tasks
# The tooltip of the button that attaches a Folder to every Task in the Project.
projects-folder-attach-project-tip = Gives a Folder to every Task in this Project

## The Ensemblr section.

# The heading over the Ensemblr setting for this Project's Tasks.
projects-ensemblr-heading = For this Project's Tasks

## The Project view's tab bar and summary line.

# A Project tab's name in the bar; keep it short.
projects-tab-tasks = Tasks
# A Project tab's name in the bar; keep it short.
projects-tab-outputs = Outputs
# A Project tab's name in the bar; keep it short.
projects-tab-folders = Folders
# A Project tab's name in the bar; keep it short.
projects-tab-automations = Automations
# A Project tab's name in the bar; keep it short.
projects-tab-instructions = Instructions
# A Project tab's name in the bar; keep it short.
projects-tab-memory = Memory
# A Project tab's name in the bar; keep it short.
projects-tab-connectors = Connectors
# A Project tab's name in the bar; keep it short.
projects-tab-ensemblr = Ensemblr
# The line under a Project's name. $folders is how many Folders, $tasks how many Tasks (archived ones don't count), $automations how many Automations. A count of none starts with a capital only at the line's start in English.
projects-summary = { $folders ->
        [0] No Folders
        [one] 1 Folder
       *[other] { $folders } Folders
    }, { $tasks ->
        [0] no Tasks
        [one] 1 Task
       *[other] { $tasks } Tasks
    }, { $automations ->
        [0] no Automations
        [one] 1 Automation
       *[other] { $automations } Automations
    }

## The Memory section.

# What the Memory section says when nothing is remembered yet.
projects-memory-empty = Nothing yet. Tasks in this Project save what they learn here as they work, and every agent reads it.
# What the Memory section says under its title.
projects-memory-line = What Tasks in this Project remember, whichever agent ran them. Claude Code, Codex and Pi all read it and add to it.
# The question before deleting a Memory file. $name is the file's name.
projects-memory-delete-question = Delete “{ $name }” from the Memory?
# What deleting a Memory file takes with it.
projects-memory-delete-note = Tasks in this Project stop remembering it, whichever agent they run on, and its line in the index goes with it. This can't be undone.
# What the Memory section calls the index file.
projects-memory-index = Index

## The question before detaching a Folder from a Project.

# The question's title. $folder is the Folder's name, $project the Project's.
projects-detach-question = Detach “{ $folder }” from “{ $project }”?
# What detaching does when no Task is in the Project.
projects-detach-losing-none = No Task in the Project has it yet, and new ones won't get it.
# What detaching does to the Project's only Task.
projects-detach-losing-one = The Project's Task loses access to it.
# What detaching does when all the Project's Tasks lose the Folder. $count
# is how many Tasks.
projects-detach-losing-many = The Project's { $count } Tasks lose access to it.
# What detaching does when the Project has Tasks and none of them loses
# the Folder.
projects-detach-losing-nobody = No Task in the Project loses access to it.
# What detaching does when one of several Tasks loses the Folder.
projects-detach-losing-some-one = One of the Project's Tasks loses access to it.
# What detaching does when some Tasks lose the Folder. $count is how many.
projects-detach-losing-some-many = { $count } of the Project's Tasks lose access to it.
# What happens to the only Task that loses the Folder when it is working.
projects-detach-busy-only = It's working now and stops at once.
# What happens when one of the Tasks that lose the Folder is working.
projects-detach-busy-one = One of them is working now and stops at once.
# What happens when several of those Tasks are working. $busy is how many.
projects-detach-busy-many = { $busy } of them are working now and stop at once.
# What happens to the files.
projects-detach-nothing-deleted = Nothing is deleted: the folder and its files stay where they are.

# The line under the Ensemblr setting's heading.
projects-ensemblr-line = What every Task in this Project gets, unless the Task changes it. A Task also needs a linked Ensemblr Project below.

