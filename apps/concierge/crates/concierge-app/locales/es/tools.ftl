## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## The verbs of a tool call's line. Each pair is the present tense while it runs, then the past once it is done; the line goes on with what it acted on.

# A tool call's verb while a file is being read.
tools-verb-reading = Leyendo
# A tool call's verb once a file was read.
tools-verb-read = Leyó
# A tool call's verb while a file is being created.
tools-verb-creating = Creando
# A tool call's verb once a file was created.
tools-verb-created = Creó
# A tool call's verb while a file is being changed.
tools-verb-changing = Modificando
# A tool call's verb once a file was changed.
tools-verb-changed = Modificó
# A tool call's verb while file names are being matched; the pattern follows.
tools-verb-looking-for = Buscando
# A tool call's verb once file names were matched; the pattern follows.
tools-verb-looked-for = Buscó
# A tool call's verb while text is being searched for; the pattern follows.
tools-verb-searching-for = Buscando
# A tool call's verb once text was searched for; the pattern follows.
tools-verb-searched-for = Buscó
# A tool call's verb while the web is being searched; the query follows.
tools-verb-searching-web-for = Buscando en la web:
# A tool call's verb once the web was searched; the query follows.
tools-verb-searched-web-for = Buscó en la web:
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = Actualizando la lista de tareas
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = Actualizó la lista de tareas
# A tool call's verb while a skill is in use; the skill's name follows.
tools-verb-using-skill = Usando la habilidad
# A tool call's verb once a skill was used; the skill's name follows.
tools-verb-used-skill = Usó la habilidad
# A tool call's verb while the agent asks a helper; the helper's task follows.
tools-verb-asking-helper = Consultando a un asistente:
# A tool call's verb once the agent asked a helper; the helper's task follows.
tools-verb-asked-helper = Consultó a un asistente:
# A search pattern shown in quotes. $text is the pattern.
tools-quoted = «{ $text }»

## What the working row says a tool is doing.

# The working row while a shell command runs.
tools-under-way-command = Ejecutando un comando
# The working row while a file is read.
tools-under-way-read = Leyendo un archivo
# The working row while a file is created.
tools-under-way-write = Creando un archivo
# The working row while a file is changed.
tools-under-way-edit = Modificando un archivo
# The working row while files are searched.
tools-under-way-search-files = Buscando en tus archivos
# The working row while the web is searched.
tools-under-way-search-web = Buscando en la web
# The working row while a web page is read.
tools-under-way-fetch = Leyendo una página web
# The working row while the task list is updated.
tools-under-way-task-list = Actualizando la lista de tareas
# The working row while a connected app's tool runs. $server is the app's name, such as Gmail.
tools-under-way-server = Usando { $server }
# The working row while a tool with no special words runs. $tool is its name.
tools-under-way-tool = Ejecutando { $tool }

## An MCP tool's line; the query or the tool's name follows.

# A connected app's search, while it runs. $server is the app's name.
tools-mcp-searching = Buscando en { $server }:
# A connected app's search, once it ran. $server is the app's name.
tools-mcp-searched = Buscó en { $server }:
# A connected app's tool, while it runs. $server is the app's name.
tools-mcp-using = Usando { $server }:
# A connected app's tool, once it ran. $server is the app's name.
tools-mcp-used = Usó { $server }:

## The panel heading over a turn's questions.

# The heading when the user answered none of the questions. $total is how many were asked.
tools-questions-unanswered = { $total ->
    [one] Dejaste { $total } pregunta sin responder
   *[other] Dejaste { $total } preguntas sin responder
}
# The heading when the user answered all of them. $total is how many were asked.
tools-questions-answered-all = { $total ->
    [one] Respondiste { $total } pregunta
   *[other] Respondiste { $total } preguntas
}
# The heading when the user answered some of them. $answered is how many, $total how many were asked.
tools-questions-answered-some = { $total ->
    [one] Respondiste { $answered } de { $total } pregunta
   *[other] Respondiste { $answered } de { $total } preguntas
}
