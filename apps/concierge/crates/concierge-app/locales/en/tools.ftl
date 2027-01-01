## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## A tool call's line. Each pair is the present tense while it runs, then the past once it is done. $target is what the call acted on; its place in the line is the language's own.

# A tool call's whole line while a file is being read. $target is the file's name.
tools-reading = Reading { $target }
# A tool call's whole line once a file was read. $target is the file's name.
tools-read = Read { $target }
# A tool call's whole line while a file is being created. $target is the file's name.
tools-creating = Creating { $target }
# A tool call's whole line once a file was created. $target is the file's name.
tools-created = Created { $target }
# A tool call's whole line while a file is being changed. $target is the file's name.
tools-changing = Changing { $target }
# A tool call's whole line once a file was changed. $target is the file's name.
tools-changed = Changed { $target }
# A tool call's whole line while file names are being matched. $target is the pattern.
tools-looking-for = Looking for { $target }
# A tool call's whole line once file names were matched. $target is the pattern.
tools-looked-for = Looked for { $target }
# A tool call's whole line while text is being searched for. $target is the pattern.
tools-searching-for = Searching for { $target }
# A tool call's whole line once text was searched for. $target is the pattern.
tools-searched-for = Searched for { $target }
# A tool call's whole line while the web is being searched. $target is the query.
tools-searching-web-for = Searching the web for { $target }
# A tool call's whole line once the web was searched. $target is the query.
tools-searched-web-for = Searched the web for { $target }
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = Updating the task list
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = Updated the task list
# A tool call's whole line while a skill is in use; $target is the skill's name.
tools-using-skill = Using the skill { $target }
# A tool call's whole line once a skill was used; $target is the skill's name.
tools-used-skill = Used the skill { $target }
# A tool call's whole line while the agent asks a helper; $target is the helper's task.
tools-asking-helper = Asking a helper: { $target }
# A tool call's whole line once the agent asked a helper; $target is the helper's task.
tools-asked-helper = Asked a helper: { $target }
# Claude waits for the Subagents it started; the line has no target.
tools-waiting-for-subagents = Waiting for Subagents
tools-waited-for-subagents = Waited for Subagents
# Claude stops a Subagent it started.
tools-stopping-subagent = Stopping a Subagent
tools-stopped-subagent = Stopped a Subagent
# Claude lists the agents, such as Codex, that it can start as Subagents.
tools-listing-agents = Checking which agents it can start
tools-listed-agents = Checked which agents it can start
# The working row, while a Subagent is being started.
tools-under-way-subagent = Starting a Subagent
# A search pattern shown in quotes. $text is the pattern.
tools-quoted = “{ $text }”

## What the working row says a tool is doing.

# The working row while a shell command runs.
tools-under-way-command = Running a command
# The working row while a file is read.
tools-under-way-read = Reading a file
# The working row while a file is created.
tools-under-way-write = Creating a file
# The working row while a file is changed.
tools-under-way-edit = Changing a file
# The working row while files are searched.
tools-under-way-search-files = Searching your files
# The working row while the web is searched.
tools-under-way-search-web = Searching the web
# The working row while a web page is read.
tools-under-way-fetch = Reading a web page
# The working row while the task list is updated.
tools-under-way-task-list = Updating the task list
# The working row while a connected app's tool runs. $server is the app's name, such as Gmail.
tools-under-way-server = Using { $server }
# The working row while a tool with no special words runs. $tool is its name.
tools-under-way-tool = Running { $tool }

## An MCP tool's line. $target is the query, or the tool's name.

# A connected app's search, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-searching = Searching { $server } for { $target }
# A connected app's search, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-searched = Searched { $server } for { $target }
# A connected app's tool, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-using = Using { $server }: { $target }
# A connected app's tool, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-used = Used { $server }: { $target }

## The panel heading over a turn's questions.

# The heading when the user answered none of the questions. $total is how many were asked.
tools-questions-unanswered = { $total ->
    [one] You left { $total } question unanswered
   *[other] You left { $total } questions unanswered
}
# The heading when the user answered all of them. $total is how many were asked.
tools-questions-answered-all = { $total ->
    [one] You answered { $total } question
   *[other] You answered { $total } questions
}
# The heading when the user answered some of them. $answered is how many, $total how many were asked.
tools-questions-answered-some = { $total ->
    [one] You answered { $answered } of { $total } question
   *[other] You answered { $answered } of { $total } questions
}

