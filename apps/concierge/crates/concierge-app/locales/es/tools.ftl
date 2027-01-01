## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## A tool call's line. Each pair is the present tense while it runs, then the past once it is done. $target is what the call acted on; its place in the line is the language's own.

# A tool call's whole line while a file is being read. $target is the file's name.
tools-reading = Leyendo { $target }
# A tool call's whole line once a file was read. $target is the file's name.
tools-read = Leyó { $target }
# A tool call's whole line while a file is being created. $target is the file's name.
tools-creating = Creando { $target }
# A tool call's whole line once a file was created. $target is the file's name.
tools-created = Creó { $target }
# A tool call's whole line while a file is being changed. $target is the file's name.
tools-changing = Modificando { $target }
# A tool call's whole line once a file was changed. $target is the file's name.
tools-changed = Modificó { $target }
# A tool call's whole line while file names are being matched. $target is the pattern.
tools-looking-for = Buscando archivos por nombre: { $target }
# A tool call's whole line once file names were matched. $target is the pattern.
tools-looked-for = Buscó archivos por nombre: { $target }
# A tool call's whole line while text is being searched for. $target is the pattern.
tools-searching-for = Buscando { $target }
# A tool call's whole line once text was searched for. $target is the pattern.
tools-searched-for = Buscó { $target }
# A tool call's whole line while the web is being searched. $target is the query.
tools-searching-web-for = Buscando en la web: { $target }
# A tool call's whole line once the web was searched. $target is the query.
tools-searched-web-for = Buscó en la web: { $target }
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = Actualizando la lista de tareas
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = Actualizó la lista de tareas
# A tool call's whole line while a skill is in use; $target is the skill's name.
tools-using-skill = Usando la habilidad { $target }
# A tool call's whole line once a skill was used; $target is the skill's name.
tools-used-skill = Usó la habilidad { $target }
# A tool call's whole line while the agent asks a helper; $target is the helper's task.
tools-asking-helper = Consultando a un asistente: { $target }
# A tool call's whole line once the agent asked a helper; $target is the helper's task.
tools-asked-helper = Consultó a un asistente: { $target }
# Claude waits for the Subagents it started; the line has no target.
tools-waiting-for-subagents = Esperando a los subagentes
tools-waited-for-subagents = Esperó a los subagentes
# Claude stops a Subagent it started.
tools-stopping-subagent = Deteniendo un subagente
tools-stopped-subagent = Detuvo un subagente
# Claude lists the agents, such as Codex, that it can start as Subagents.
tools-listing-agents = Comprobando qué agentes puede iniciar
tools-listed-agents = Comprobó qué agentes puede iniciar
# The working row, while a Subagent is being started.
tools-under-way-subagent = Iniciando un subagente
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

## An MCP tool's line. $target is the query, or the tool's name.

# A connected app's search, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-searching = Buscando en { $server }: { $target }
# A connected app's search, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-searched = Buscó en { $server }: { $target }
# A connected app's tool, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-using = Usando { $server }: { $target }
# A connected app's tool, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-used = Usó { $server }: { $target }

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
