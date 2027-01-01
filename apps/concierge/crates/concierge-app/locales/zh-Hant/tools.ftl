## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## A tool call's line. Each pair is the present tense while it runs, then the past once it is done. $target is what the call acted on; its place in the line is the language's own.

# A tool call's whole line while a file is being read. $target is the file's name.
tools-reading = 正在讀取 { $target }
# A tool call's whole line once a file was read. $target is the file's name.
tools-read = 已讀取 { $target }
# A tool call's whole line while a file is being created. $target is the file's name.
tools-creating = 正在建立 { $target }
# A tool call's whole line once a file was created. $target is the file's name.
tools-created = 已建立 { $target }
# A tool call's whole line while a file is being changed. $target is the file's name.
tools-changing = 正在變更 { $target }
# A tool call's whole line once a file was changed. $target is the file's name.
tools-changed = 已變更 { $target }
# A tool call's whole line while file names are being matched. $target is the pattern.
tools-looking-for = 正在尋找 { $target }
# A tool call's whole line once file names were matched. $target is the pattern.
tools-looked-for = 已尋找 { $target }
# A tool call's whole line while text is being searched for. $target is the pattern.
tools-searching-for = 正在搜尋 { $target }
# A tool call's whole line once text was searched for. $target is the pattern.
tools-searched-for = 已搜尋 { $target }
# A tool call's whole line while the web is being searched. $target is the query.
tools-searching-web-for = 正在網路上搜尋 { $target }
# A tool call's whole line once the web was searched. $target is the query.
tools-searched-web-for = 已在網路上搜尋 { $target }
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = 正在更新待辦清單
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = 已更新待辦清單
# A tool call's whole line while a skill is in use; $target is the skill's name.
tools-using-skill = 正在使用技能 { $target }
# A tool call's whole line once a skill was used; $target is the skill's name.
tools-used-skill = 已使用技能 { $target }
# A tool call's whole line while the agent asks a helper; $target is the helper's task.
tools-asking-helper = 正在請子代理程式協助：{ $target }
# A tool call's whole line once the agent asked a helper; $target is the helper's task.
tools-asked-helper = 已請子代理程式協助：{ $target }
# Claude waits for the Subagents it started; the line has no target.
tools-waiting-for-subagents = 正在等待子代理程式
tools-waited-for-subagents = 已等待子代理程式
# Claude stops a Subagent it started.
tools-stopping-subagent = 正在停止子代理程式
tools-stopped-subagent = 已停止子代理程式
# Claude lists the agents, such as Codex, that it can start as Subagents.
tools-listing-agents = 正在查看可啟動的代理程式
tools-listed-agents = 已查看可啟動的代理程式
# The working row, while a Subagent is being started.
tools-under-way-subagent = 正在啟動子代理程式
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

## An MCP tool's line. $target is the query, or the tool's name.

# A connected app's search, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-searching = 正在 { $server } 中搜尋 { $target }
# A connected app's search, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-searched = 已在 { $server } 中搜尋 { $target }
# A connected app's tool, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-using = 正在使用 { $server }：{ $target }
# A connected app's tool, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-used = 已使用 { $server }：{ $target }

## The panel heading over a turn's questions.

# The heading when the user answered none of the questions. $total is how many were asked.
tools-questions-unanswered = 你有 { $total } 個問題未回答
# The heading when the user answered all of them. $total is how many were asked.
tools-questions-answered-all = 你回答了 { $total } 個問題
# The heading when the user answered some of them. $answered is how many, $total how many were asked.
tools-questions-answered-some = 共 { $total } 個問題，你回答了 { $answered } 個
