## Access levels, Grants, Approval modes and permission prompts. Access level and Grant names (Sandboxed, Folder access, Home access, Full access, Browser control, Computer use) are glossary terms and arrive as variables.

# The title of the question that comes first when a pick would start Never ask.
access-never-ask-title = Usare «Non chiedere mai»?

# What the question before Never ask says.
access-never-ask-detail =
    Con «Non chiedere mai», l’agente elimina i file definitivamente senza chiedere conferma, anche nelle automazioni senza supervisione. Il livello di accesso continua a limitare ciò che può raggiungere.

# The button that goes ahead with Never ask. The other button is Cancel.
access-never-ask-confirm = Usa «Non chiedere mai»

# The Access level picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-change-note = Un livello più basso arresta subito { $agent } in questa attività; uno più alto aspetta la fine del turno. Il prossimo messaggio lo riavvia al nuovo livello.

# The Grant picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-grant-change-note = Disattivare un’autorizzazione arresta subito { $agent } in questa attività; attivarne una aspetta la fine del turno. Il prossimo messaggio lo riavvia.

# Why something that widens a Task's reach can't be chosen while a Task uses the computer: its pointer could choose it.
access-held-back = Non disponibile mentre un’attività usa il computer.

# A Grant below its floor, when the floor is the top level. $level is an Access level name.
access-grant-needs-top = Richiede { $level }.

# A Grant below its floor, when a higher level also works. $level is an Access level name.
access-grant-needs-higher = Richiede { $level } o superiore.

# A Grant only Claude Code can use, in a Task on another agent.
access-grant-needs-claude-code = Richiede Claude Code.
# What the Browser control Grant does. $agent is the agent's name.
access-grant-browser = { $agent } usa il tuo browser con le sessioni già aperte.

# What the Computer use Grant does. $agent is the agent's name.
access-grant-computer = { $agent } vede lo schermo e controlla mouse e tastiera, se glielo consenti a ogni turno.

# What the Sandboxed Access level allows. "Scratch", "Project" and "Memory" are glossary terms.
access-level-sandboxed = Accesso ai soli file nelle bozze dell’attività e nella directory e nella memoria del suo progetto.

# What the Folder access level allows.
access-level-folder = Shell isolata e accesso alle cartelle allegate.

# What the Home access level allows.
access-level-home = Accesso alla cartella personale, esclusi i segreti, e alla rete senza restrizioni.

# What the Full access level allows.
access-level-full = Agisce per tuo conto, senza isolamento.

# An Access level's description followed by the Grant it would switch off. $note is the description, $grants the Grant names.
access-switches-off = { $note } Disattiva { $grants }.

# An Access level's description followed by the reason it can't be chosen. $note is the description, $reason the reason.
# Same as English.
access-level-held-back = { $note } { $reason }

# Two or more names joined into one list. $rest is the earlier names, $last the final one.
access-list-and = { $rest } e { $last }

# The Grants button's label with no Grant on.
access-grants-none = Nessuna autorizzazione

# The Grants button's label with several Grants on. $count is how many.
access-grants-many = { $count } autorizzazioni

# The history line when Grants changed but none is named.
access-grants-changed = Autorizzazioni aggiornate.

# The history line when Grants were switched on. $names is the Grant names.
access-grants-on = Attivate: { $names }.

# The history line when Grants were switched off. $names is the Grant names.
access-grants-off = Disattivate: { $names }.

# The history line when some Grants were switched on and others off.
access-grants-on-off = Attivate: { $on }. Disattivate: { $off }.

# The Task header's one button: Access level and Approval mode. Keep it short.
# Same as English.
access-reach = { $level } · { $approval }

# The Task header's one button with at least one Grant on. Keep it short.
# Same as English.
access-reach-grants = { $level } · { $approval } · { $grants }

# The reach menu's row that opens the Access levels. Keep it short.
access-row-level = Livello di accesso: { $level }

# The reach menu's row that opens the Approval modes. Keep it short.
access-row-approval = Modalità di approvazione: { $approval }

# The reach menu's row that opens the Grants, with none on. Keep it short.
access-row-grants-none = Autorizzazioni: nessuna

# The reach menu's row that opens the Grants, with one on. Keep it short.
access-row-grants-one = Autorizzazioni: { $grant }

# The reach menu's row that opens the Grants, with several on. Keep it short.
access-row-grants-many = Autorizzazioni: { $count } attive

# A permission prompt's sentence when the agent wants to run a command. $agent is the agent's name.
access-asked-bash = { $agent } vuole eseguire un comando

# A permission prompt's sentence when the agent wants to read a file.
access-asked-read = { $agent } vuole leggere un file

# A permission prompt's sentence when the agent wants to write a file.
access-asked-write = { $agent } vuole scrivere un file

# A permission prompt's sentence when the agent wants to change a file.
access-asked-edit = { $agent } vuole modificare un file

# A permission prompt's sentence when the agent wants to search the user's files.
access-asked-search-files = { $agent } vuole cercare nei tuoi file

# A permission prompt's sentence when the agent wants to open a web page.
access-asked-web-fetch = { $agent } vuole aprire una pagina web

# A permission prompt's sentence when the agent wants to search the web.
access-asked-web-search = { $agent } vuole cercare sul web

# A permission prompt's sentence for a tool with no everyday words. $shown is the tool's name.
access-asked-other = { $agent } vuole usare { $shown }

# Over a permission prompt or Questions: the Subagent that asks, by its Harness, such as "Codex".
access-asker = Sottoagente su { $harness }
# As above, with a few words on its work, such as "Check the totals".
access-asker-at-work = Sottoagente su { $harness }: { $description }

# The third answer on a permanent-delete prompt in Auto, when the scope is too long for the button.
access-allow-for-task = Consenti per il resto dell’attività

# The third answer's button when it names its scope. $what is the program or tool; keep it short.
access-allow-every = Consenti ogni operazione «{ $what }» in questa attività

# The third answer's tooltip. $deleter is the deleting program or tool.
access-allow-every-note = Consente tutte le operazioni «{ $deleter }» successive in questa attività senza chiedere conferma.

# How a permission prompt ended: allowed once.
access-outcome-allowed = Consentito

# How a permission prompt ended: allowed for the rest of the Task. $deleter is the program or tool.
access-outcome-allowed-for-task-named = Operazione «{ $deleter }» consentita per il resto dell’attività

# How a permission prompt ended: allowed for the rest of the Task, with no program named.
access-outcome-allowed-for-task = Consentito per il resto dell’attività

# How a permission prompt ended: denied.
access-outcome-denied = Negato

# How a permission prompt ended: withdrawn.
access-outcome-withdrawn = Ritirato

# An Approval mode's name: Ask. Keep it short.
access-mode-ask = Chiedi

# An Approval mode's name: Auto. Keep it short.
access-mode-auto = Automatico

# An Approval mode's name: Never ask. Keep it short.
access-mode-never-ask = Non chiedere mai

# Why a permission prompt asks: the Task's Approval mode is Ask, so every write, shell command and outbound action needs the user's answer. Shown on the prompt and its line in the history.
access-ask-reason-approval-mode = La modalità di approvazione «Chiedi» ti consulta prima di ogni scrittura, comando shell e azione in uscita.
# Why a permission prompt asks: the action deletes files for good.
access-ask-reason-permanent-delete = Questo elimina definitivamente dei file.
# Why a permission prompt asks: the action goes outside the Task's Access level.
access-ask-reason-outside-access-level = Questo va oltre il livello di accesso dell’attività.
# Why a permission prompt asks: the Connector the call uses is set to Ask first.
access-ask-reason-connector-asks-first = Questo connettore è impostato su «Chiedi prima».
