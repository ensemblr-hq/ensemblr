## Projects and Folders: the Project view, Folder rows and menus, Folder modes and where a Folder is on this Machine.

# The Folder menu's Read and write choice, under its name.
projects-mode-read-write-detail = Der Agent kann die Dateien darin lesen und ändern.
# The Folder menu's Read only choice, under its name.
projects-mode-read-only-detail = Der Agent kann die Dateien darin lesen, aber nicht ändern.
# Why a Task can't make one of its Project's Folders read and write.
projects-mode-project-keeps-read-only = Das Projekt hält diesen Ordner schreibgeschützt.
# The error shown when the daemon refused to make a Folder read and write.
projects-mode-switch-failed-read-write = Der Ordner konnte nicht auf Lesen und Schreiben gestellt werden
# The error shown when the daemon refused to make a Folder read only.
projects-mode-switch-failed-read-only = Der Ordner konnte nicht auf Nur lesen gestellt werden

# Under an unmapped Folder's name.
projects-folder-not-here = Nicht auf diesem Rechner
# Under an unmapped Folder's name when it was attached on another Machine. $machine is that Machine's name.
projects-folder-not-here-attached-on = Nicht auf diesem Rechner · Angehängt auf { $machine }
# The composer's warning about one Folder with no path here. $name is the Folder's name.
projects-folder-warning-one = { $name } ist nicht auf diesem Rechner.
# The composer's warning about several Folders with no path here. $names is a comma-separated list, $last the final name.
projects-folder-warning-many = { $names } und { $last } sind nicht auf diesem Rechner.

# The confirmation before deleting a Project says what goes with it.
projects-delete-note = Die Anweisungen und das Gedächtnis des Projekts werden gelöscht. Seine Aufgaben bleiben ohne Projekt erhalten.
# The confirmation's question before deleting a Project. $name is the Project's name.
projects-delete-question = Projekt „{ $name }“ löschen?

## The Folder chips and buttons in a Task's context line.

# The context line's button that attaches a Folder, shown with its label when the line has no Folder to read beside it.
projects-folder-add = Ordner hinzufügen
# The tooltip of the button that attaches a Folder.
projects-folder-attach = Ordner anhängen
# The tooltip and label of the button that opens the Task's Scratch. The Scratch isn't a Folder, so the words don't call it one.
projects-open-scratch = Scratch öffnen
# The tooltip of the arrow beside it, which opens the Task's other places.
projects-open-place = Einen Ordner dieser Aufgabe öffnen
# A Folder chip's note when the Folder comes from the Task's Project. $project is the Project's name.
projects-folder-from-project = Aus dem Projekt { $project }
# A line of a Folder chip's tooltip. $path is where the Folder was attached.
projects-folder-attached-as = Angehängt als { $path }
# A line of a Folder chip's tooltip. $machine is the Machine it was attached on.
projects-folder-attached-on = Angehängt auf { $machine }
# The button on a Folder chip that forgets where the Folder is on this Machine; keep it short.
projects-folder-forget = Zuordnung löschen
# The tooltip of that button.
projects-folder-forget-tip = Diesen Pfad auf diesem Rechner vergessen
# The tooltip of the button that detaches a Folder from a Task.
projects-folder-detach-tip = Diesen Ordner lösen

# The tooltip of the button that opens an attached Folder's menu.
projects-mode-tooltip = Lesen und Schreiben oder nur lesen

## The Project view: its tabs' sections.

# The placeholder of the box a Project is renamed in.
projects-name-placeholder = Projekt benennen
# The button beside a list that couldn't be read; keep it short.
projects-try-again = Erneut versuchen
# What the Instructions section says when it couldn't be read.
projects-read-failed-instructions = Die Anweisungen konnten nicht gelesen werden.
# What the Memory section says when it couldn't be read.
projects-read-failed-memory = Das Gedächtnis konnte nicht gelesen werden.
# What the Outputs section says when it couldn't be read.
projects-read-failed-outputs = Die Ausgaben konnten nicht gelesen werden.
# The Project header's button that starts a Task; keep it short.
projects-new-task = Neue Aufgabe
# The tooltip of that button.
projects-new-task-tip = Startet eine Aufgabe in diesem Projekt, mit seinen Ordnern und Anweisungen
# The tooltip of the Project header's menu button.
projects-actions = Projektaktionen

## The Instructions and Memory sections.

# What the Instructions section says while they are empty.
projects-instructions-empty = Noch keine Anweisungen. Halten Sie fest, wie der Agent in diesem Projekt arbeiten soll: für wen, was zu beachten ist, was zu vermeiden ist.
# The Instructions section's heading.
projects-instructions-heading = Anweisungen
# The line under the Instructions heading. Keep CLAUDE.md as it is.
projects-instructions-line = Jeder Agent befolgt sie in jeder Aufgabe dieses Projekts: Claude Code, Codex und Pi. Sie sind die CLAUDE.md des Projekts.
# The button that opens the Instructions in the user's editor.
projects-edit-in-editor = Im Editor bearbeiten
# The Memory section's heading.
projects-memory-heading = Gedächtnis
# The Connectors section's heading.
# Same as English.
projects-connectors-heading = Connectors
# The note under a cut Instructions preview.
projects-instructions-truncated = Zeigt den Anfang. „Im Editor bearbeiten“ zeigt alles.

## The Outputs section.

# What the Outputs section says while it is empty.
projects-outputs-empty = Noch keine Ausgaben. Die Dateien, die Aufgaben dieses Projekts erstellen oder ändern, erscheinen hier.
# The Outputs section's heading.
projects-outputs-heading = Ausgaben
# The line under the Outputs heading.
projects-outputs-line = Die Dateien, die Aufgaben dieses Projekts erstellt oder geändert haben, die zuletzt geänderten zuerst. Rechtsklick für mehr.

## The Tasks section.

# What the Tasks section says while it is empty.
projects-tasks-empty = Noch keine Aufgaben in diesem Projekt. „Neue Aufgabe“ startet eine.
# How many Tasks the Project's list shows. $count is the number.
projects-tasks-summary = { $count ->
    [one] 1 Aufgabe
   *[other] { $count } Aufgaben, zuletzt aktive zuerst
}
# The switch that lists the archived Tasks too. $count is how many are archived.
projects-show-archived = Archivierte anzeigen ({ $count })
# The tag on an archived Task; keep it short.
projects-archived = Archiviert

## The Automations section.

# What the Automations section says while it is empty.
projects-automations-empty = In diesem Projekt laufen noch keine Automationen.
# The Automations section's heading.
projects-automations-heading = Automationen
# The line under the Automations heading.
projects-automations-line = Automationen, die in diesem Projekt laufen. Jeder Lauf ist eine Aufgabe darin.
# What an Automation row says when it never ran.
projects-automation-no-runs = Noch keine Läufe
# What an Automation row says about its last Run. $when is a relative time such as "2 hours ago".
projects-automation-last-run = Letzter Lauf { $when }
# The tooltip of an Automation's switch while it is on.
projects-automation-pause-tip = Auslöser pausieren. „Jetzt ausführen“ geht weiterhin.
# The tooltip of an Automation's switch while it is off.
projects-automation-resume-tip = Auslöser wieder aktivieren
# The tooltip of the button that starts a new Automation in this Project.
projects-new-automation-tip = Startet eine Automation, die in diesem Projekt läuft

## The Folders section.

# What the Folders section says while it is empty.
projects-folders-empty = Noch keine Ordner. Hängen Sie einen an, damit jede Aufgabe dieses Projekts seine Dateien bekommt.
# The Folders section's heading.
projects-folders-heading = Ordner
# The line under the Folders heading.
projects-folders-line = Jede Aufgabe dieses Projekts bekommt diese Ordner, zusätzlich zu ihren eigenen.
# The button that maps a Folder to a path on this Machine; keep it short.
projects-folder-map = Zuordnen…
# The tooltip of that button.
projects-folder-map-tip = Wählen, wo dieser Ordner auf diesem Rechner liegt
# The button that takes a Folder away from the Project; keep it short.
projects-folder-detach = Lösen
# The tooltip of that button.
projects-folder-detach-project-tip = Entzieht den Projektaufgaben den Zugriff auf diesen Ordner
# The tooltip of the button that attaches a Folder to every Task in the Project.
projects-folder-attach-project-tip = Gibt jeder Aufgabe dieses Projekts einen Ordner

## The Ensemblr section.

# The heading over the Ensemblr setting for this Project's Tasks.
projects-ensemblr-heading = Für die Aufgaben dieses Projekts

## The Project view's tab bar and summary line.

# A Project tab's name in the bar; keep it short.
projects-tab-tasks = Aufgaben
# A Project tab's name in the bar; keep it short.
projects-tab-outputs = Ausgaben
# A Project tab's name in the bar; keep it short.
projects-tab-folders = Ordner
# A Project tab's name in the bar; keep it short.
projects-tab-automations = Automationen
# A Project tab's name in the bar; keep it short.
projects-tab-instructions = Anweisungen
# A Project tab's name in the bar; keep it short.
projects-tab-memory = Gedächtnis
# A Project tab's name in the bar; keep it short.
# Same as English.
projects-tab-connectors = Connectors
# A Project tab's name in the bar; keep it short.
# Same as English.
projects-tab-ensemblr = Ensemblr
# The line under a Project's name. $folders is how many Folders, $tasks how many Tasks (archived ones don't count), $automations how many Automations. A count of none starts with a capital only at the line's start in English.
projects-summary = { $folders ->
        [0] Keine Ordner
        [one] 1 Ordner
       *[other] { $folders } Ordner
    }, { $tasks ->
        [0] keine Aufgaben
        [one] 1 Aufgabe
       *[other] { $tasks } Aufgaben
    }, { $automations ->
        [0] keine Automationen
        [one] 1 Automation
       *[other] { $automations } Automationen
    }

## The Memory section.

# What the Memory section says when nothing is remembered yet.
projects-memory-empty = Noch nichts. Aufgaben in diesem Projekt speichern hier, was sie beim Arbeiten lernen, und jeder Agent liest es.
# What the Memory section says under its title.
projects-memory-line = Was sich Aufgaben in diesem Projekt merken, egal welcher Agent sie ausgeführt hat. Claude Code, Codex und Pi lesen es und ergänzen es.
# The question before deleting a Memory file. $name is the file's name.
projects-memory-delete-question = „{ $name }“ aus dem Gedächtnis löschen?
# What deleting a Memory file takes with it.
projects-memory-delete-note = Aufgaben in diesem Projekt merken es sich nicht mehr, egal auf welchem Agenten sie laufen, und die Zeile im Index verschwindet mit. Das lässt sich nicht rückgängig machen.
# What the Memory section calls the index file.
# Same as English.
projects-memory-index = Index

## The question before detaching a Folder from a Project.

# The question's title. $folder is the Folder's name, $project the Project's.
projects-detach-question = „{ $folder }“ vom Projekt „{ $project }“ lösen?
# What detaching does when no Task is in the Project.
projects-detach-losing-none = Noch keine Aufgabe im Projekt hat ihn, und neue bekommen ihn nicht.
# What detaching does to the Project's only Task.
projects-detach-losing-one = Die Aufgabe des Projekts verliert den Zugriff darauf.
# What detaching does when all the Project's Tasks lose the Folder. $count
# is how many Tasks.
projects-detach-losing-many = Die { $count } Aufgaben des Projekts verlieren den Zugriff darauf.
# What detaching does when the Project has Tasks and none of them loses
# the Folder.
projects-detach-losing-nobody = Keine Aufgabe im Projekt verliert den Zugriff darauf.
# What detaching does when one of several Tasks loses the Folder.
projects-detach-losing-some-one = Eine der Aufgaben des Projekts verliert den Zugriff darauf.
# What detaching does when some Tasks lose the Folder. $count is how many.
projects-detach-losing-some-many = { $count } der Aufgaben des Projekts verlieren den Zugriff darauf.
# What happens to the only Task that loses the Folder when it is working.
projects-detach-busy-only = Sie arbeitet gerade und wird sofort angehalten.
# What happens when one of the Tasks that lose the Folder is working.
projects-detach-busy-one = Eine davon arbeitet gerade und wird sofort angehalten.
# What happens when several of those Tasks are working. $busy is how many.
projects-detach-busy-many = { $busy } davon arbeiten gerade und werden sofort angehalten.
# What happens to the files.
projects-detach-nothing-deleted = Nichts wird gelöscht: Der Ordner und seine Dateien bleiben, wo sie sind.

# The line under the Ensemblr setting's heading.
projects-ensemblr-line = Was jede Aufgabe dieses Projekts bekommt, sofern die Aufgabe es nicht ändert. Eine Aufgabe braucht außerdem unten ein verknüpftes Ensemblr-Projekt.

