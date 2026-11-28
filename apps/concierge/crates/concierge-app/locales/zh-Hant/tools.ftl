## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## The verbs of a tool call's line. Each pair is the present tense while it runs, then the past once it is done; the line goes on with what it acted on.

# A tool call's verb while a file is being read.
tools-verb-reading = 正在讀取
# A tool call's verb once a file was read.
tools-verb-read = 已讀取
# A tool call's verb while a file is being created.
tools-verb-creating = 正在建立
# A tool call's verb once a file was created.
tools-verb-created = 已建立
# A tool call's verb while a file is being changed.
tools-verb-changing = 正在變更
# A tool call's verb once a file was changed.
tools-verb-changed = 已變更
# A tool call's verb while file names are being matched; the pattern follows.
tools-verb-looking-for = 正在尋找
# A tool call's verb once file names were matched; the pattern follows.
tools-verb-looked-for = 已尋找
# A tool call's verb while text is being searched for; the pattern follows.
tools-verb-searching-for = 正在搜尋
# A tool call's verb once text was searched for; the pattern follows.
tools-verb-searched-for = 已搜尋
# A tool call's verb while the web is being searched; the query follows.
tools-verb-searching-web-for = 正在搜尋網路：
# A tool call's verb once the web was searched; the query follows.
tools-verb-searched-web-for = 已搜尋網路：
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = 正在更新待辦清單
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = 已更新待辦清單
# A tool call's verb while a skill is in use; the skill's name follows.
tools-verb-using-skill = 正在使用技能
# A tool call's verb once a skill was used; the skill's name follows.
tools-verb-used-skill = 已使用技能
# A tool call's verb while the agent asks a helper; the helper's task follows.
tools-verb-asking-helper = 正在請子代理程式協助：
# A tool call's verb once the agent asked a helper; the helper's task follows.
tools-verb-asked-helper = 已請子代理程式協助：
# A search pattern shown in quotes. $text is the pattern.
tools-quoted = 「{ $text }」

## What the working row says a tool is doing.

# The working row while a shell command runs.
tools-under-way-command = 正在執行指令
# The working row while a file is read.
tools-under-way-read = 正在讀取檔案
# The working row while a file is created.
tools-under-way-write = 正在建立檔案
# The working row while a file is changed.
tools-under-way-edit = 正在變更檔案
# The working row while files are searched.
tools-under-way-search-files = 正在搜尋你的檔案
# The working row while the web is searched.
tools-under-way-search-web = 正在搜尋網路
# The working row while a web page is read.
tools-under-way-fetch = 正在讀取網頁
# The working row while the task list is updated.
tools-under-way-task-list = 正在更新待辦清單
# The working row while a connected app's tool runs. $server is the app's name, such as Gmail.
tools-under-way-server = 正在使用 { $server }
# The working row while a tool with no special words runs. $tool is its name.
tools-under-way-tool = 正在執行 { $tool }

## An MCP tool's line; the query or the tool's name follows.

# A connected app's search, while it runs. $server is the app's name.
tools-mcp-searching = 正在 { $server } 中搜尋
# A connected app's search, once it ran. $server is the app's name.
tools-mcp-searched = 已在 { $server } 中搜尋
# A connected app's tool, while it runs. $server is the app's name.
tools-mcp-using = 正在使用 { $server }：
# A connected app's tool, once it ran. $server is the app's name.
tools-mcp-used = 已使用 { $server }：

## The panel heading over a turn's questions.

# The heading when the user answered none of the questions. $total is how many were asked.
tools-questions-unanswered = 你有 { $total } 個問題未回答
# The heading when the user answered all of them. $total is how many were asked.
tools-questions-answered-all = 你回答了 { $total } 個問題
# The heading when the user answered some of them. $answered is how many, $total how many were asked.
tools-questions-answered-some = 共 { $total } 個問題，你回答了 { $answered } 個
