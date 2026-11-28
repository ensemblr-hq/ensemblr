## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## The verbs of a tool call's line. Each pair is the present tense while it runs, then the past once it is done; the line goes on with what it acted on.

# A tool call's verb while a file is being read.
tools-verb-reading = Lettura di
# A tool call's verb once a file was read.
tools-verb-read = Letto
# A tool call's verb while a file is being created.
tools-verb-creating = Creazione di
# A tool call's verb once a file was created.
tools-verb-created = Creato
# A tool call's verb while a file is being changed.
tools-verb-changing = Modifica di
# A tool call's verb once a file was changed.
tools-verb-changed = Modificato
# A tool call's verb while file names are being matched; the pattern follows.
tools-verb-looking-for = Ricerca di
# A tool call's verb once file names were matched; the pattern follows.
tools-verb-looked-for = Ha cercato
# A tool call's verb while text is being searched for; the pattern follows.
tools-verb-searching-for = Ricerca di
# A tool call's verb once text was searched for; the pattern follows.
tools-verb-searched-for = Ha cercato
# A tool call's verb while the web is being searched; the query follows.
tools-verb-searching-web-for = Ricerca sul web di
# A tool call's verb once the web was searched; the query follows.
tools-verb-searched-web-for = Ha cercato sul web
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = Aggiornamento dell’elenco delle attività
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = Elenco delle attività aggiornato
# A tool call's verb while a skill is in use; the skill's name follows.
tools-verb-using-skill = Uso della competenza
# A tool call's verb once a skill was used; the skill's name follows.
tools-verb-used-skill = Ha usato la competenza
# A tool call's verb while the agent asks a helper; the helper's task follows.
tools-verb-asking-helper = Richiesta di aiuto:
# A tool call's verb once the agent asked a helper; the helper's task follows.
tools-verb-asked-helper = Ha chiesto aiuto:
# A search pattern shown in quotes. $text is the pattern.
tools-quoted = «{ $text }»

## What the working row says a tool is doing.

# The working row while a shell command runs.
tools-under-way-command = Esecuzione di un comando
# The working row while a file is read.
tools-under-way-read = Lettura di un file
# The working row while a file is created.
tools-under-way-write = Creazione di un file
# The working row while a file is changed.
tools-under-way-edit = Modifica di un file
# The working row while files are searched.
tools-under-way-search-files = Ricerca nei tuoi file
# The working row while the web is searched.
tools-under-way-search-web = Ricerca sul web
# The working row while a web page is read.
tools-under-way-fetch = Lettura di una pagina web
# The working row while the task list is updated.
tools-under-way-task-list = Aggiornamento dell’elenco delle attività
# The working row while a connected app's tool runs. $server is the app's name, such as Gmail.
tools-under-way-server = Uso di { $server }
# The working row while a tool with no special words runs. $tool is its name.
tools-under-way-tool = Esecuzione di { $tool }

## An MCP tool's line; the query or the tool's name follows.

# A connected app's search, while it runs. $server is the app's name.
tools-mcp-searching = Ricerca tramite { $server } di
# A connected app's search, once it ran. $server is the app's name.
tools-mcp-searched = Ha cercato tramite { $server }
# A connected app's tool, while it runs. $server is the app's name.
tools-mcp-using = Uso di { $server }:
# A connected app's tool, once it ran. $server is the app's name.
tools-mcp-used = Ha usato { $server }:

## The panel heading over a turn's questions.

# The heading when the user answered none of the questions. $total is how many were asked.
tools-questions-unanswered = { $total ->
    [one] Hai lasciato { $total } domanda senza risposta
   *[other] Hai lasciato { $total } domande senza risposta
}
# The heading when the user answered all of them. $total is how many were asked.
tools-questions-answered-all = { $total ->
    [one] Hai risposto a { $total } domanda
   *[other] Hai risposto a { $total } domande
}
# The heading when the user answered some of them. $answered is how many, $total how many were asked.
tools-questions-answered-some = { $total ->
    [one] Hai risposto a { $answered } domanda su { $total }
   *[other] Hai risposto a { $answered } domande su { $total }
}
