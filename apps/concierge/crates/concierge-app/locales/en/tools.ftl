## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## The verbs of a tool call's line. Each pair is the present tense while it runs, then the past once it is done; the line goes on with what it acted on.

# A tool call's verb while a file is being read.
tools-verb-reading = Reading
# A tool call's verb once a file was read.
tools-verb-read = Read
# A tool call's verb while a file is being created.
tools-verb-creating = Creating
# A tool call's verb once a file was created.
tools-verb-created = Created
# A tool call's verb while a file is being changed.
tools-verb-changing = Changing
# A tool call's verb once a file was changed.
tools-verb-changed = Changed
# A tool call's verb while file names are being matched; the pattern follows.
tools-verb-looking-for = Looking for
# A tool call's verb once file names were matched; the pattern follows.
tools-verb-looked-for = Looked for
# A tool call's verb while text is being searched for; the pattern follows.
tools-verb-searching-for = Searching for
# A tool call's verb once text was searched for; the pattern follows.
tools-verb-searched-for = Searched for
# A tool call's verb while the web is being searched; the query follows.
tools-verb-searching-web-for = Searching the web for
# A tool call's verb once the web was searched; the query follows.
tools-verb-searched-web-for = Searched the web for
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = Updating the task list
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = Updated the task list
# A tool call's verb while a skill is in use; the skill's name follows.
tools-verb-using-skill = Using the skill
# A tool call's verb once a skill was used; the skill's name follows.
tools-verb-used-skill = Used the skill
# A tool call's verb while the agent asks a helper; the helper's task follows.
tools-verb-asking-helper = Asking a helper:
# A tool call's verb once the agent asked a helper; the helper's task follows.
tools-verb-asked-helper = Asked a helper:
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

## An MCP tool's line; the query or the tool's name follows.

# A connected app's search, while it runs. $server is the app's name.
tools-mcp-searching = Searching { $server } for
# A connected app's search, once it ran. $server is the app's name.
tools-mcp-searched = Searched { $server } for
# A connected app's tool, while it runs. $server is the app's name.
tools-mcp-using = Using { $server }:
# A connected app's tool, once it ran. $server is the app's name.
tools-mcp-used = Used { $server }:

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

