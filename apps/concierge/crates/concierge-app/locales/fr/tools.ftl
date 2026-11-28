## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## The verbs of a tool call's line. Each pair is the present tense while it runs, then the past once it is done; the line goes on with what it acted on.

# A tool call's verb while a file is being read.
tools-verb-reading = Lecture de
# A tool call's verb once a file was read.
tools-verb-read = Fichier lu :
# A tool call's verb while a file is being created.
tools-verb-creating = Création de
# A tool call's verb once a file was created.
tools-verb-created = Fichier créé :
# A tool call's verb while a file is being changed.
tools-verb-changing = Modification de
# A tool call's verb once a file was changed.
tools-verb-changed = Fichier modifié :
# A tool call's verb while file names are being matched; the pattern follows.
tools-verb-looking-for = Recherche de noms de fichiers :
# A tool call's verb once file names were matched; the pattern follows.
tools-verb-looked-for = Noms de fichiers recherchés :
# A tool call's verb while text is being searched for; the pattern follows.
tools-verb-searching-for = Recherche de
# A tool call's verb once text was searched for; the pattern follows.
tools-verb-searched-for = Texte recherché :
# A tool call's verb while the web is being searched; the query follows.
tools-verb-searching-web-for = Recherche sur le web :
# A tool call's verb once the web was searched; the query follows.
tools-verb-searched-web-for = Recherche web terminée :
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = Mise à jour de la liste de tâches
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = Liste de tâches mise à jour
# A tool call's verb while a skill is in use; the skill's name follows.
tools-verb-using-skill = Utilisation de la compétence
# A tool call's verb once a skill was used; the skill's name follows.
tools-verb-used-skill = Compétence utilisée :
# A tool call's verb while the agent asks a helper; the helper's task follows.
tools-verb-asking-helper = Demande à un assistant :
# A tool call's verb once the agent asked a helper; the helper's task follows.
tools-verb-asked-helper = Demande faite à un assistant :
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

## An MCP tool's line; the query or the tool's name follows.

# A connected app's search, while it runs. $server is the app's name.
tools-mcp-searching = Recherche dans { $server } :
# A connected app's search, once it ran. $server is the app's name.
tools-mcp-searched = Recherche terminée dans { $server } :
# A connected app's tool, while it runs. $server is the app's name.
tools-mcp-using = Utilisation de { $server } :
# A connected app's tool, once it ran. $server is the app's name.
tools-mcp-used = { $server } utilisé :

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
