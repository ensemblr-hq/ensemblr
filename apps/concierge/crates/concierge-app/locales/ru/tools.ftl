## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## The verbs of a tool call's line. Each pair is the present tense while it runs, then the past once it is done; the line goes on with what it acted on.

# A tool call's verb while a file is being read.
tools-verb-reading = Читаю
# A tool call's verb once a file was read.
tools-verb-read = Прочитал
# A tool call's verb while a file is being created.
tools-verb-creating = Создаю
# A tool call's verb once a file was created.
tools-verb-created = Создал
# A tool call's verb while a file is being changed.
tools-verb-changing = Меняю
# A tool call's verb once a file was changed.
tools-verb-changed = Изменил
# A tool call's verb while file names are being matched; the pattern follows.
tools-verb-looking-for = Ищу файлы:
# A tool call's verb once file names were matched; the pattern follows.
tools-verb-looked-for = Искал файлы:
# A tool call's verb while text is being searched for; the pattern follows.
tools-verb-searching-for = Ищу
# A tool call's verb once text was searched for; the pattern follows.
tools-verb-searched-for = Искал
# A tool call's verb while the web is being searched; the query follows.
tools-verb-searching-web-for = Ищу в интернете
# A tool call's verb once the web was searched; the query follows.
tools-verb-searched-web-for = Искал в интернете
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = Обновляю список задач
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = Обновил список задач
# A tool call's verb while a skill is in use; the skill's name follows.
tools-verb-using-skill = Использую навык
# A tool call's verb once a skill was used; the skill's name follows.
tools-verb-used-skill = Использовал навык
# A tool call's verb while the agent asks a helper; the helper's task follows.
tools-verb-asking-helper = Спрашиваю помощника:
# A tool call's verb once the agent asked a helper; the helper's task follows.
tools-verb-asked-helper = Спросил помощника:
# A search pattern shown in quotes. $text is the pattern.
tools-quoted = «{ $text }»

## What the working row says a tool is doing.

# The working row while a shell command runs.
tools-under-way-command = Выполняю команду
# The working row while a file is read.
tools-under-way-read = Читаю файл
# The working row while a file is created.
tools-under-way-write = Создаю файл
# The working row while a file is changed.
tools-under-way-edit = Меняю файл
# The working row while files are searched.
tools-under-way-search-files = Ищу в ваших файлах
# The working row while the web is searched.
tools-under-way-search-web = Ищу в интернете
# The working row while a web page is read.
tools-under-way-fetch = Читаю веб-страницу
# The working row while the task list is updated.
tools-under-way-task-list = Обновляю список задач
# The working row while a connected app's tool runs. $server is the app's name, such as Gmail.
tools-under-way-server = Использую { $server }
# The working row while a tool with no special words runs. $tool is its name.
tools-under-way-tool = Выполняю { $tool }

## An MCP tool's line; the query or the tool's name follows.

# A connected app's search, while it runs. $server is the app's name.
tools-mcp-searching = Ищу в { $server }
# A connected app's search, once it ran. $server is the app's name.
tools-mcp-searched = Искал в { $server }
# A connected app's tool, while it runs. $server is the app's name.
tools-mcp-using = Использую { $server }:
# A connected app's tool, once it ran. $server is the app's name.
tools-mcp-used = Использовал { $server }:

## The panel heading over a turn's questions.

# The heading when the user answered none of the questions. $total is how many were asked.
tools-questions-unanswered = { $total ->
    [one] Вы оставили без ответа { $total } вопрос
    [few] Вы оставили без ответа { $total } вопроса
    [many] Вы оставили без ответа { $total } вопросов
   *[other] Вы оставили без ответа { $total } вопроса
}
# The heading when the user answered all of them. $total is how many were asked.
tools-questions-answered-all = { $total ->
    [one] Вы ответили на { $total } вопрос
    [few] Вы ответили на { $total } вопроса
    [many] Вы ответили на { $total } вопросов
   *[other] Вы ответили на { $total } вопроса
}
# The heading when the user answered some of them. $answered is how many, $total how many were asked.
tools-questions-answered-some = Вопросы с ответом: { $answered } из { $total }

