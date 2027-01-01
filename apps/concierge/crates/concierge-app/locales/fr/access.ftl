## Access levels, Grants, Approval modes and permission prompts. Access level and Grant names (Sandboxed, Folder access, Home access, Full access, Browser control, Computer use) are glossary terms and arrive as variables.

# The title of the question that comes first when a pick would start Never ask.
access-never-ask-title = Utiliser « Ne jamais demander » ?

# What the question before Never ask says.
access-never-ask-detail =
    Avec « Ne jamais demander », l’agent supprime définitivement des fichiers sans vous le demander, même dans une automatisation que personne ne surveille. Le niveau d’accès limite toujours ce qu’il atteint.

# The button that goes ahead with Never ask. The other button is Cancel.
access-never-ask-confirm = Utiliser « Ne jamais demander »

# The Access level picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-change-note = Un niveau inférieur arrête { $agent } dans cette tâche aussitôt ; un niveau supérieur attend la fin du tour. Votre prochain message le relance au nouveau niveau.

# The Grant picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-grant-change-note = Désactiver une autorisation arrête { $agent } dans cette tâche aussitôt ; en activer une attend la fin du tour. Votre prochain message le relance.

# Why something that widens a Task's reach can't be chosen while a Task uses the computer: its pointer could choose it.
access-held-back = Impossible pendant qu’une tâche utilise votre ordinateur.

# A Grant below its floor, when the floor is the top level. $level is an Access level name.
access-grant-needs-top = Nécessite « { $level } ».

# A Grant below its floor, when a higher level also works. $level is an Access level name.
access-grant-needs-higher = Nécessite « { $level } » ou plus.

# A Grant only Claude Code can use, in a Task on another agent.
access-grant-needs-claude-code = Nécessite Claude Code.
# What the Browser control Grant does. $agent is the agent's name.
access-grant-browser = { $agent } utilise votre navigateur avec votre session ouverte.

# What the Computer use Grant does. $agent is the agent's name.
access-grant-computer = { $agent } voit l’écran et pilote la souris et le clavier, après votre accord à chaque tour.

# What the Sandboxed Access level allows. "Scratch", "Project" and "Memory" are glossary terms.
access-level-sandboxed = Fichiers uniquement dans le brouillon de la tâche, ainsi que dans le répertoire et la mémoire de son projet.

# What the Folder access level allows.
access-level-folder = Un shell confiné et les dossiers joints.

# What the Home access level allows.
access-level-home = Votre dossier personnel, sauf les secrets, et un accès libre au réseau.

# What the Full access level allows.
access-level-full = Agit comme vous, sans confinement.

# An Access level's description followed by the Grant it would switch off. $note is the description, $grants the Grant names.
access-switches-off = { $note } Désactive { $grants }.

# An Access level's description followed by the reason it can't be chosen. $note is the description, $reason the reason.
access-level-held-back = { $note } { $reason }

# Two or more names joined into one list. $rest is the earlier names, $last the final one.
access-list-and = { $rest } et { $last }

# The Grants button's label with no Grant on.
access-grants-none = Aucune autorisation

# The Grants button's label with several Grants on. $count is how many.
access-grants-many = { $count } autorisations

# The history line when Grants changed but none is named.
access-grants-changed = Autorisations modifiées.

# The history line when Grants were switched on. $names is the Grant names.
access-grants-on = Activation : { $names }.

# The history line when Grants were switched off. $names is the Grant names.
access-grants-off = Désactivation : { $names }.

# The history line when some Grants were switched on and others off.
access-grants-on-off = Activation : { $on }. Désactivation : { $off }.

# The Task header's one button: Access level and Approval mode. Keep it short.
access-reach = { $level } · { $approval }

# The Task header's one button with at least one Grant on. Keep it short.
access-reach-grants = { $level } · { $approval } · { $grants }

# The reach menu's row that opens the Access levels. Keep it short.
access-row-level = Niveau d’accès : { $level }

# The reach menu's row that opens the Approval modes. Keep it short.
access-row-approval = Mode d’approbation : { $approval }

# The reach menu's row that opens the Grants, with none on. Keep it short.
access-row-grants-none = Autorisations : aucune

# The reach menu's row that opens the Grants, with one on. Keep it short.
access-row-grants-one = Autorisations : { $grant }

# The reach menu's row that opens the Grants, with several on. Keep it short.
access-row-grants-many = Autorisations : { $count } actives

# A permission prompt's sentence when the agent wants to run a command. $agent is the agent's name.
access-asked-bash = { $agent } veut exécuter une commande

# A permission prompt's sentence when the agent wants to read a file.
access-asked-read = { $agent } veut lire un fichier

# A permission prompt's sentence when the agent wants to write a file.
access-asked-write = { $agent } veut écrire un fichier

# A permission prompt's sentence when the agent wants to change a file.
access-asked-edit = { $agent } veut modifier un fichier

# A permission prompt's sentence when the agent wants to search the user's files.
access-asked-search-files = { $agent } veut chercher dans vos fichiers

# A permission prompt's sentence when the agent wants to open a web page.
access-asked-web-fetch = { $agent } veut ouvrir une page web

# A permission prompt's sentence when the agent wants to search the web.
access-asked-web-search = { $agent } veut faire une recherche sur le web

# A permission prompt's sentence for a tool with no everyday words. $shown is the tool's name.
access-asked-other = { $agent } veut utiliser { $shown }

# Over a permission prompt or Questions: the Subagent that asks, by its Harness, such as "Codex".
access-asker = Sous-agent sur { $harness }
# As above, with a few words on its work, such as "Check the totals".
access-asker-at-work = Sous-agent sur { $harness } : { $description }

# The third answer on a permanent-delete prompt in Auto, when the scope is too long for the button.
access-allow-for-task = Autoriser pour le reste de cette tâche

# The third answer's button when it names its scope. $what is the program or tool; keep it short.
access-allow-every = Autoriser tout « { $what } » dans cette tâche

# The third answer's tooltip. $deleter is the deleting program or tool.
access-allow-every-note = Autorise tous les « { $deleter } » suivants dans cette tâche sans demander.

# How a permission prompt ended: allowed once.
access-outcome-allowed = Autorisé

# How a permission prompt ended: allowed for the rest of the Task. $deleter is the program or tool.
access-outcome-allowed-for-task-named = « { $deleter } » autorisé pour le reste de cette tâche

# How a permission prompt ended: allowed for the rest of the Task, with no program named.
access-outcome-allowed-for-task = Autorisé pour le reste de cette tâche

# How a permission prompt ended: denied.
access-outcome-denied = Refusé

# How a permission prompt ended: withdrawn.
access-outcome-withdrawn = Retiré

# An Approval mode's name: Ask. Keep it short.
access-mode-ask = Demander

# An Approval mode's name: Auto. Keep it short.
# Same as English.
access-mode-auto = Auto

# An Approval mode's name: Never ask. Keep it short.
access-mode-never-ask = Ne jamais demander

# Why a permission prompt asks: the Task's Approval mode is Ask, so every write, shell command and outbound action needs the user's answer. Shown on the prompt and its line in the history.
access-ask-reason-approval-mode = Le mode d'approbation « Demander » vous consulte avant chaque écriture, commande shell et action sortante.
# Why a permission prompt asks: the action deletes files for good.
access-ask-reason-permanent-delete = Cette action supprime définitivement des fichiers.
# Why a permission prompt asks: the action goes outside the Task's Access level.
access-ask-reason-outside-access-level = Cela dépasse le niveau d'accès de la tâche.
# Why a permission prompt asks: the Connector the call uses is set to Ask first.
access-ask-reason-connector-asks-first = Ce connecteur est réglé sur « Demander d'abord ».
