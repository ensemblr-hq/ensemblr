## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## A tool call's line. Each pair is the present tense while it runs, then the past once it is done. $target is what the call acted on; its place in the line is the language's own.

# A tool call's whole line while a file is being read. $target is the file's name.
tools-reading = Lettura di { $target }
# A tool call's whole line once a file was read. $target is the file's name.
tools-read = Letto { $target }
# A tool call's whole line while a file is being created. $target is the file's name.
tools-creating = Creazione di { $target }
# A tool call's whole line once a file was created. $target is the file's name.
tools-created = Creato { $target }
# A tool call's whole line while a file is being changed. $target is the file's name.
tools-changing = Modifica di { $target }
# A tool call's whole line once a file was changed. $target is the file's name.
tools-changed = Modificato { $target }
# A tool call's whole line while file names are being matched. $target is the pattern.
tools-looking-for = Ricerca di file per nome: { $target }
# A tool call's whole line once file names were matched. $target is the pattern.
tools-looked-for = Ha cercato file per nome: { $target }
# A tool call's whole line while text is being searched for. $target is the pattern.
tools-searching-for = Ricerca di { $target }
# A tool call's whole line once text was searched for. $target is the pattern.
tools-searched-for = Ha cercato { $target }
# A tool call's whole line while the web is being searched. $target is the query.
tools-searching-web-for = Ricerca sul web di { $target }
# A tool call's whole line once the web was searched. $target is the query.
tools-searched-web-for = Ha cercato sul web { $target }
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = Aggiornamento dell’elenco delle attività
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = Elenco delle attività aggiornato
# A tool call's whole line while a skill is in use; $target is the skill's name.
tools-using-skill = Uso della competenza { $target }
# A tool call's whole line once a skill was used; $target is the skill's name.
tools-used-skill = Ha usato la competenza { $target }
# A tool call's whole line while the agent asks a helper; $target is the helper's task.
tools-asking-helper = Richiesta a un sottoagente: { $target }
# A tool call's whole line once the agent asked a helper; $target is the helper's task.
tools-asked-helper = Ha chiesto a un sottoagente: { $target }
# Claude waits for the Subagents it started; the line has no target.
tools-waiting-for-subagents = In attesa dei sottoagenti
tools-waited-for-subagents = Ha atteso i sottoagenti
# Claude stops a Subagent it started.
tools-stopping-subagent = Interruzione di un sottoagente
tools-stopped-subagent = Ha interrotto un sottoagente
# Claude lists the agents, such as Codex, that it can start as Subagents.
tools-listing-agents = Controllo degli agenti disponibili
tools-listed-agents = Ha controllato gli agenti disponibili
# The working row, while a Subagent is being started.
tools-under-way-subagent = Avvio di un sottoagente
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

## An MCP tool's line. $target is the query, or the tool's name.

# A connected app's search, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-searching = Ricerca di { $target } in { $server }
# A connected app's search, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-searched = Ha cercato { $target } in { $server }
# A connected app's tool, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-using = Uso di { $server }: { $target }
# A connected app's tool, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-used = Ha usato { $server }: { $target }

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
