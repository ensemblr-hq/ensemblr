## Projects and Folders: the Project view, Folder rows and menus, Folder modes and where a Folder is on this Machine.

# The Folder menu's Read and write choice, under its name.
projects-mode-read-write-detail = L’agente può leggere e modificare i file nella cartella.
# The Folder menu's Read only choice, under its name.
projects-mode-read-only-detail = L’agente può solo leggere i file nella cartella.
# Why a Task can't make one of its Project's Folders read and write.
projects-mode-project-keeps-read-only = Il progetto mantiene la cartella in sola lettura.
# The error shown when the daemon refused to make a Folder read and write.
projects-mode-switch-failed-read-write = Impossibile consentire lettura e scrittura nella cartella
# The error shown when the daemon refused to make a Folder read only.
projects-mode-switch-failed-read-only = Impossibile impostare la cartella in sola lettura

# Under an unmapped Folder's name.
projects-folder-not-here = Non su questa macchina
# Under an unmapped Folder's name when it was attached on another Machine. $machine is that Machine's name.
projects-folder-not-here-attached-on = Non su questa macchina · Allegata su { $machine }
# The composer's warning about one Folder with no path here. $name is the Folder's name.
projects-folder-warning-one = { $name } non è su questa macchina.
# The composer's warning about several Folders with no path here. $names is a comma-separated list, $last the final name.
projects-folder-warning-many = { $names } e { $last } non sono su questa macchina.

# The confirmation before deleting a Project says what goes with it.
projects-delete-note = Le istruzioni e la memoria del progetto verranno eliminate. Le attività rimarranno fuori da ogni progetto.
# The confirmation's question before deleting a Project. $name is the Project's name.
projects-delete-question = Eliminare il progetto «{ $name }»?

## The Folder chips and buttons in a Task's context line.

# The context line's button that attaches a Folder, shown with its label when the line has no Folder to read beside it.
projects-folder-add = Aggiungi cartella
# The tooltip of the button that attaches a Folder.
projects-folder-attach = Allega cartella
# The tooltip and label of the button that opens the Task's Scratch. The Scratch isn't a Folder, so the words don't call it one.
projects-open-scratch = Apri bozze
# The tooltip of the arrow beside it, which opens the Task's other places.
projects-open-place = Apri una cartella dell’attività
# A Folder chip's note when the Folder comes from the Task's Project. $project is the Project's name.
projects-folder-from-project = Dal progetto { $project }
# A line of a Folder chip's tooltip. $path is where the Folder was attached.
projects-folder-attached-as = Allegata come { $path }
# A line of a Folder chip's tooltip. $machine is the Machine it was attached on.
projects-folder-attached-on = Allegata su { $machine }
# The button on a Folder chip that forgets where the Folder is on this Machine; keep it short.
projects-folder-forget = Dimentica percorso
# The tooltip of that button.
projects-folder-forget-tip = Dimentica il percorso su questa macchina
# The tooltip of the button that detaches a Folder from a Task.
projects-folder-detach-tip = Scollega la cartella

# The tooltip of the button that opens an attached Folder's menu.
projects-mode-tooltip = Lettura e scrittura o sola lettura

## The Project view: its tabs' sections.

# The placeholder of the box a Project is renamed in.
projects-name-placeholder = Dai un nome al progetto
# The button beside a list that couldn't be read; keep it short.
projects-try-again = Riprova
# What the Instructions section says when it couldn't be read.
projects-read-failed-instructions = Impossibile leggere le istruzioni.
# What the Memory section says when it couldn't be read.
projects-read-failed-memory = Impossibile leggere la memoria.
# What the Outputs section says when it couldn't be read.
projects-read-failed-outputs = Impossibile leggere gli output.
# The Project header's button that starts a Task; keep it short.
projects-new-task = Nuova attività
# The tooltip of that button.
projects-new-task-tip = Avvia un’attività con le cartelle e le istruzioni del progetto
# The tooltip of the Project header's menu button.
projects-actions = Azioni del progetto

## The Instructions and Memory sections.

# What the Instructions section says while they are empty.
projects-instructions-empty = Nessuna istruzione. Scrivi come deve lavorare l’agente in questo progetto: a chi si rivolge, cosa tenere a mente, cosa evitare.
# The Instructions section's heading.
projects-instructions-heading = Istruzioni
# The line under the Instructions heading. Keep CLAUDE.md as it is.
projects-instructions-line = Claude Code, Codex e Pi seguono queste istruzioni in tutte le attività del progetto. Sono contenute nel file CLAUDE.md del progetto.
# The button that opens the Instructions in the user's editor.
projects-edit-in-editor = Modifica nell’editor
# The Memory section's heading.
projects-memory-heading = Memoria
# The Connectors section's heading.
projects-connectors-heading = Connettori
# The note under a cut Instructions preview.
projects-instructions-truncated = Qui vedi l’inizio. «Modifica nell’editor» mostra tutto.

## The Outputs section.

# What the Outputs section says while it is empty.
projects-outputs-empty = Nessun output. Qui compariranno i file creati o modificati dalle attività del progetto.
# The Outputs section's heading.
# Same as English.
projects-outputs-heading = Output
# The line under the Outputs heading.
projects-outputs-line = File creati o modificati dalle attività del progetto, dal più recente. Fai clic destro per altre opzioni.

## The Tasks section.

# What the Tasks section says while it is empty.
projects-tasks-empty = Nessuna attività nel progetto. Seleziona «Nuova attività» per avviarne una.
# How many Tasks the Project's list shows. $count is the number.
projects-tasks-summary = { $count ->
    [one] 1 attività
   *[other] { $count } attività, dalla più recente
}
# The switch that lists the archived Tasks too. $count is how many are archived.
projects-show-archived = Mostra archiviate ({ $count })
# The tag on an archived Task; keep it short.
projects-archived = Archiviate

## The Automations section.

# What the Automations section says while it is empty.
projects-automations-empty = Nessuna automazione eseguita nel progetto.
# The Automations section's heading.
projects-automations-heading = Automazioni
# The line under the Automations heading.
projects-automations-line = Automazioni eseguite nel progetto. Ogni esecuzione è un’attività del progetto.
# What an Automation row says when it never ran.
projects-automation-no-runs = Nessuna esecuzione
# What an Automation row says about its last Run. $when is a relative time such as "2 hours ago".
projects-automation-last-run = Ultima esecuzione { $when }
# The tooltip of an Automation's switch while it is on.
projects-automation-pause-tip = Sospendi l’evento di avvio. «Esegui ora» resta disponibile.
# The tooltip of an Automation's switch while it is off.
projects-automation-resume-tip = Consenti all’evento di avvio di avviare di nuovo le esecuzioni
# The tooltip of the button that starts a new Automation in this Project.
projects-new-automation-tip = Crea un’automazione per il progetto

## The Folders section.

# What the Folders section says while it is empty.
projects-folders-empty = Nessuna cartella. Allegane una per renderne disponibili i file a tutte le attività del progetto.
# The Folders section's heading.
projects-folders-heading = Cartelle
# The line under the Folders heading.
projects-folders-line = Tutte le attività del progetto ricevono queste cartelle oltre alle proprie.
# The button that maps a Folder to a path on this Machine; keep it short.
projects-folder-map = Associa percorso…
# The tooltip of that button.
projects-folder-map-tip = Scegli dove si trova la cartella su questa macchina
# The button that takes a Folder away from the Project; keep it short.
projects-folder-detach = Scollega
# The tooltip of that button.
projects-folder-detach-project-tip = Rimuove la cartella dalle attività del progetto
# The tooltip of the button that attaches a Folder to every Task in the Project.
projects-folder-attach-project-tip = Aggiunge una cartella a tutte le attività del progetto

## The Ensemblr section.

# The heading over the Ensemblr setting for this Project's Tasks.
projects-ensemblr-heading = Per le attività del progetto

## The Project view's tab bar and summary line.

# A Project tab's name in the bar; keep it short.
projects-tab-tasks = Attività
# A Project tab's name in the bar; keep it short.
# Same as English.
projects-tab-outputs = Output
# A Project tab's name in the bar; keep it short.
projects-tab-folders = Cartelle
# A Project tab's name in the bar; keep it short.
projects-tab-automations = Automazioni
# A Project tab's name in the bar; keep it short.
projects-tab-instructions = Istruzioni
# A Project tab's name in the bar; keep it short.
projects-tab-memory = Memoria
# A Project tab's name in the bar; keep it short.
projects-tab-connectors = Connettori
# A Project tab's name in the bar; keep it short.
# Same as English.
projects-tab-ensemblr = Ensemblr
# The line under a Project's name. $folders is how many Folders, $tasks how many Tasks (archived ones don't count), $automations how many Automations. A count of none starts with a capital only at the line's start in English.
projects-summary = { $folders ->
        [0] Nessuna cartella
        [one] 1 cartella
       *[other] { $folders } cartelle
    }, { $tasks ->
        [0] nessuna attività
        [one] 1 attività
       *[other] { $tasks } attività
    }, { $automations ->
        [0] nessuna automazione
        [one] 1 automazione
       *[other] { $automations } automazioni
    }

## The Memory section.

# What the Memory section says when nothing is remembered yet.
projects-memory-empty = Memoria vuota. Le attività del progetto salvano qui ciò che apprendono e ogni agente può leggerlo.
# What the Memory section says under its title.
projects-memory-line = Ciò che ricordano le attività del progetto, indipendentemente dall’agente. Claude Code, Codex e Pi possono leggere e aggiornare questa memoria.
# The question before deleting a Memory file. $name is the file's name.
projects-memory-delete-question = Eliminare «{ $name }» dalla memoria?
# What deleting a Memory file takes with it.
projects-memory-delete-note = L’elemento verrà rimosso dalla memoria di tutte le attività del progetto e dall’indice. L’operazione è irreversibile.
# What the Memory section calls the index file.
projects-memory-index = Indice

## The question before detaching a Folder from a Project.

# The question's title. $folder is the Folder's name, $project the Project's.
projects-detach-question = Scollegare «{ $folder }» da «{ $project }»?
# What detaching does when no Task is in the Project.
projects-detach-losing-none = Nessuna attività attuale o futura del progetto avrà accesso alla cartella.
# What detaching does to the Project's only Task.
projects-detach-losing-one = L’attività del progetto perderà l’accesso alla cartella.
# What detaching does when all the Project's Tasks lose the Folder. $count
# is how many Tasks.
projects-detach-losing-many = Le { $count } attività del progetto perderanno l’accesso alla cartella.
# What detaching does when the Project has Tasks and none of them loses
# the Folder.
projects-detach-losing-nobody = Nessuna attività del progetto perderà l’accesso alla cartella.
# What detaching does when one of several Tasks loses the Folder.
projects-detach-losing-some-one = Una delle attività del progetto perderà l’accesso alla cartella.
# What detaching does when some Tasks lose the Folder. $count is how many.
projects-detach-losing-some-many = { $count } delle attività del progetto perderanno l’accesso alla cartella.
# What happens to the only Task that loses the Folder when it is working.
projects-detach-busy-only = L’attività è in corso e viene interrotta subito.
# What happens when one of the Tasks that lose the Folder is working.
projects-detach-busy-one = Un’attività è in corso e viene interrotta subito.
# What happens when several of those Tasks are working. $busy is how many.
projects-detach-busy-many = { $busy } attività sono in corso e vengono interrotte subito.
# What happens to the files.
projects-detach-nothing-deleted = Non viene eliminato nulla: la cartella e i suoi file restano al loro posto.

# The line under the Ensemblr setting's heading.
projects-ensemblr-line = Si applica a tutte le attività del progetto, salvo modifiche nella singola attività. Per usare il connettore, l’attività richiede anche un progetto Ensemblr collegato qui sotto.
