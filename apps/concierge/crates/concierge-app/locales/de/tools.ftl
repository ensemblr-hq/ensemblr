## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## A tool call's line. Each pair is the present tense while it runs, then the past once it is done. $target is what the call acted on; its place in the line is the language's own.

# A tool call's whole line while a file is being read. $target is the file's name.
tools-reading = Liest { $target }
# A tool call's whole line once a file was read. $target is the file's name.
tools-read = Gelesen: { $target }
# A tool call's whole line while a file is being created. $target is the file's name.
tools-creating = Erstellt { $target }
# A tool call's whole line once a file was created. $target is the file's name.
tools-created = Erstellt: { $target }
# A tool call's whole line while a file is being changed. $target is the file's name.
tools-changing = Ändert { $target }
# A tool call's whole line once a file was changed. $target is the file's name.
tools-changed = Geändert: { $target }
# A tool call's whole line while file names are being matched. $target is the pattern.
tools-looking-for = Sucht Dateien: { $target }
# A tool call's whole line once file names were matched. $target is the pattern.
tools-looked-for = Dateien gesucht: { $target }
# A tool call's whole line while text is being searched for. $target is the pattern.
tools-searching-for = Sucht nach { $target }
# A tool call's whole line once text was searched for. $target is the pattern.
tools-searched-for = Nach { $target } gesucht
# A tool call's whole line while the web is being searched. $target is the query.
tools-searching-web-for = Sucht im Web nach { $target }
# A tool call's whole line once the web was searched. $target is the query.
tools-searched-web-for = Im Web nach { $target } gesucht
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = Aktualisiert die Aufgabenliste
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = Aufgabenliste aktualisiert
# A tool call's whole line while a skill is in use; $target is the skill's name.
tools-using-skill = Nutzt den Skill { $target }
# A tool call's whole line once a skill was used; $target is the skill's name.
tools-used-skill = Skill genutzt: { $target }
# A tool call's whole line while the agent asks a helper; $target is the helper's task.
tools-asking-helper = Fragt einen Helfer: { $target }
# A tool call's whole line once the agent asked a helper; $target is the helper's task.
tools-asked-helper = Helfer gefragt: { $target }
# Claude waits for the Subagents it started; the line has no target.
tools-waiting-for-subagents = Wartet auf Subagents
tools-waited-for-subagents = Auf Subagents gewartet
# Claude stops a Subagent it started.
tools-stopping-subagent = Stoppt einen Subagent
tools-stopped-subagent = Subagent gestoppt
# Claude lists the agents, such as Codex, that it can start as Subagents.
tools-listing-agents = Prüft, welche Agenten starten können
tools-listed-agents = Geprüft, welche Agenten starten können
# The working row, while a Subagent is being started.
tools-under-way-subagent = Startet einen Subagent
# A search pattern shown in quotes. $text is the pattern.
tools-quoted = „{ $text }“

## What the working row says a tool is doing.

# The working row while a shell command runs.
tools-under-way-command = Führt einen Befehl aus
# The working row while a file is read.
tools-under-way-read = Liest eine Datei
# The working row while a file is created.
tools-under-way-write = Erstellt eine Datei
# The working row while a file is changed.
tools-under-way-edit = Ändert eine Datei
# The working row while files are searched.
tools-under-way-search-files = Durchsucht Ihre Dateien
# The working row while the web is searched.
tools-under-way-search-web = Sucht im Web
# The working row while a web page is read.
tools-under-way-fetch = Liest eine Webseite
# The working row while the task list is updated.
tools-under-way-task-list = Aktualisiert die Aufgabenliste
# The working row while a connected app's tool runs. $server is the app's name, such as Gmail.
tools-under-way-server = Nutzt { $server }
# The working row while a tool with no special words runs. $tool is its name.
tools-under-way-tool = Führt { $tool } aus

## An MCP tool's line. $target is the query, or the tool's name.

# A connected app's search, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-searching = Sucht in { $server } nach { $target }
# A connected app's search, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-searched = In { $server } nach { $target } gesucht
# A connected app's tool, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-using = Nutzt { $server }: { $target }
# A connected app's tool, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-used = { $server } genutzt: { $target }

## The panel heading over a turn's questions.

# The heading when the user answered none of the questions. $total is how many were asked.
tools-questions-unanswered = { $total ->
    [one] Sie haben { $total } Frage unbeantwortet gelassen
   *[other] Sie haben { $total } Fragen unbeantwortet gelassen
}
# The heading when the user answered all of them. $total is how many were asked.
tools-questions-answered-all = { $total ->
    [one] Sie haben { $total } Frage beantwortet
   *[other] Sie haben { $total } Fragen beantwortet
}
# The heading when the user answered some of them. $answered is how many, $total how many were asked.
tools-questions-answered-some = { $total ->
    [one] Sie haben { $answered } von { $total } Frage beantwortet
   *[other] Sie haben { $answered } von { $total } Fragen beantwortet
}

