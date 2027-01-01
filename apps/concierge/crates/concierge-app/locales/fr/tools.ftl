## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## A tool call's line. Each pair is the present tense while it runs, then the past once it is done. $target is what the call acted on; its place in the line is the language's own.

# A tool call's whole line while a file is being read. $target is the file's name.
tools-reading = Lecture de { $target }
# A tool call's whole line once a file was read. $target is the file's name.
tools-read = Fichier lu : { $target }
# A tool call's whole line while a file is being created. $target is the file's name.
tools-creating = Création de { $target }
# A tool call's whole line once a file was created. $target is the file's name.
tools-created = Fichier créé : { $target }
# A tool call's whole line while a file is being changed. $target is the file's name.
tools-changing = Modification de { $target }
# A tool call's whole line once a file was changed. $target is the file's name.
tools-changed = Fichier modifié : { $target }
# A tool call's whole line while file names are being matched. $target is the pattern.
tools-looking-for = Recherche de noms de fichiers : { $target }
# A tool call's whole line once file names were matched. $target is the pattern.
tools-looked-for = Noms de fichiers recherchés : { $target }
# A tool call's whole line while text is being searched for. $target is the pattern.
tools-searching-for = Recherche de { $target }
# A tool call's whole line once text was searched for. $target is the pattern.
tools-searched-for = Texte recherché : { $target }
# A tool call's whole line while the web is being searched. $target is the query.
tools-searching-web-for = Recherche sur le web : { $target }
# A tool call's whole line once the web was searched. $target is the query.
tools-searched-web-for = Recherche web terminée : { $target }
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = Mise à jour de la liste de tâches
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = Liste de tâches mise à jour
# A tool call's whole line while a skill is in use; $target is the skill's name.
tools-using-skill = Utilisation de la compétence { $target }
# A tool call's whole line once a skill was used; $target is the skill's name.
tools-used-skill = Compétence utilisée : { $target }
# A tool call's whole line while the agent asks a helper; $target is the helper's task.
tools-asking-helper = Demande à un assistant : { $target }
# A tool call's whole line once the agent asked a helper; $target is the helper's task.
tools-asked-helper = Demande faite à un assistant : { $target }
# Claude waits for the Subagents it started; the line has no target.
tools-waiting-for-subagents = Attente des sous-agents
tools-waited-for-subagents = Sous-agents attendus
# Claude stops a Subagent it started.
tools-stopping-subagent = Arrêt d’un sous-agent
tools-stopped-subagent = Sous-agent arrêté
# Claude lists the agents, such as Codex, that it can start as Subagents.
tools-listing-agents = Vérification des agents disponibles
tools-listed-agents = Agents disponibles vérifiés
# The working row, while a Subagent is being started.
tools-under-way-subagent = Démarrage d’un sous-agent
# A search pattern shown in quotes. $text is the pattern.
tools-quoted = « { $text } »

## What the working row says a tool is doing.

# The working row while a shell command runs.
tools-under-way-command = Exécution d’une commande
# The working row while a file is read.
tools-under-way-read = Lecture d’un fichier
# The working row while a file is created.
tools-under-way-write = Création d’un fichier
# The working row while a file is changed.
tools-under-way-edit = Modification d’un fichier
# The working row while files are searched.
tools-under-way-search-files = Recherche dans vos fichiers
# The working row while the web is searched.
tools-under-way-search-web = Recherche sur le web
# The working row while a web page is read.
tools-under-way-fetch = Lecture d’une page web
# The working row while the task list is updated.
tools-under-way-task-list = Mise à jour de la liste de tâches
# The working row while a connected app's tool runs. $server is the app's name, such as Gmail.
tools-under-way-server = Utilisation de { $server }
# The working row while a tool with no special words runs. $tool is its name.
tools-under-way-tool = Exécution de { $tool }

## An MCP tool's line. $target is the query, or the tool's name.

# A connected app's search, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-searching = Recherche dans { $server } : { $target }
# A connected app's search, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-searched = Recherche terminée dans { $server } : { $target }
# A connected app's tool, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-using = Utilisation de { $server } : { $target }
# A connected app's tool, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-used = { $server } utilisé : { $target }

## The panel heading over a turn's questions.

# The heading when the user answered none of the questions. $total is how many were asked.
tools-questions-unanswered = { $total ->
    [one] Vous avez laissé { $total } question sans réponse
   *[other] Vous avez laissé { $total } questions sans réponse
}
# The heading when the user answered all of them. $total is how many were asked.
tools-questions-answered-all = { $total ->
    [one] Vous avez répondu à { $total } question
   *[other] Vous avez répondu à { $total } questions
}
# The heading when the user answered some of them. $answered is how many, $total how many were asked.
tools-questions-answered-some = { $total ->
    [one] Réponses données : { $answered } sur { $total } question
   *[other] Réponses données : { $answered } sur { $total } questions
}
