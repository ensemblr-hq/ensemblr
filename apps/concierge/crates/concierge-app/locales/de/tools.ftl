## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## The verbs of a tool call's line. Each pair is the present tense while it runs, then the past once it is done; the line goes on with what it acted on.

# A tool call's verb while a file is being read.
tools-verb-reading = Liest
# A tool call's verb once a file was read.
tools-verb-read = Gelesen
# A tool call's verb while a file is being created.
tools-verb-creating = Erstellt
# A tool call's verb once a file was created.
tools-verb-created = Erstellt
# A tool call's verb while a file is being changed.
tools-verb-changing = Ändert
# A tool call's verb once a file was changed.
tools-verb-changed = Geändert
# A tool call's verb while file names are being matched; the pattern follows.
tools-verb-looking-for = Sucht Dateien:
# A tool call's verb once file names were matched; the pattern follows.
tools-verb-looked-for = Dateien gesucht:
# A tool call's verb while text is being searched for; the pattern follows.
tools-verb-searching-for = Sucht nach
# A tool call's verb once text was searched for; the pattern follows.
tools-verb-searched-for = Gesucht nach
# A tool call's verb while the web is being searched; the query follows.
tools-verb-searching-web-for = Sucht im Web nach
# A tool call's verb once the web was searched; the query follows.
tools-verb-searched-web-for = Im Web gesucht nach
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = Aktualisiert die Aufgabenliste
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = Aufgabenliste aktualisiert
# A tool call's verb while a skill is in use; the skill's name follows.
tools-verb-using-skill = Nutzt den Skill
# A tool call's verb once a skill was used; the skill's name follows.
tools-verb-used-skill = Skill genutzt:
# A tool call's verb while the agent asks a helper; the helper's task follows.
tools-verb-asking-helper = Fragt einen Helfer:
# A tool call's verb once the agent asked a helper; the helper's task follows.
tools-verb-asked-helper = Helfer gefragt:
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

## An MCP tool's line; the query or the tool's name follows.

# A connected app's search, while it runs. $server is the app's name.
tools-mcp-searching = Sucht in { $server } nach
# A connected app's search, once it ran. $server is the app's name.
tools-mcp-searched = In { $server } gesucht nach
# A connected app's tool, while it runs. $server is the app's name.
tools-mcp-using = Nutzt { $server }:
# A connected app's tool, once it ran. $server is the app's name.
tools-mcp-used = { $server } genutzt:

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

