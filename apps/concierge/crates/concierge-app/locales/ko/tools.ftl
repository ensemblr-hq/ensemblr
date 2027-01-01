## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## A tool call's line. Each pair is the present tense while it runs, then the past once it is done. $target is what the call acted on; its place in the line is the language's own.

# A tool call's whole line while a file is being read. $target is the file's name.
tools-reading = { $target } 읽는 중
# A tool call's whole line once a file was read. $target is the file's name.
tools-read = { $target } 읽음
# A tool call's whole line while a file is being created. $target is the file's name.
tools-creating = { $target } 생성 중
# A tool call's whole line once a file was created. $target is the file's name.
tools-created = { $target } 생성함
# A tool call's whole line while a file is being changed. $target is the file's name.
tools-changing = { $target } 변경 중
# A tool call's whole line once a file was changed. $target is the file's name.
tools-changed = { $target } 변경함
# A tool call's whole line while file names are being matched. $target is the pattern.
tools-looking-for = 파일 이름 { $target } 찾는 중
# A tool call's whole line once file names were matched. $target is the pattern.
tools-looked-for = 파일 이름 { $target } 찾아봄
# A tool call's whole line while text is being searched for. $target is the pattern.
tools-searching-for = { $target } 검색 중
# A tool call's whole line once text was searched for. $target is the pattern.
tools-searched-for = { $target } 검색함
# A tool call's whole line while the web is being searched. $target is the query.
tools-searching-web-for = 웹에서 { $target } 검색 중
# A tool call's whole line once the web was searched. $target is the query.
tools-searched-web-for = 웹에서 { $target } 검색함
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = 작업 목록 업데이트 중
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = 작업 목록 업데이트함
# A tool call's whole line while a skill is in use; $target is the skill's name.
tools-using-skill = 스킬 { $target } 사용 중
# A tool call's whole line once a skill was used; $target is the skill's name.
tools-used-skill = 스킬 { $target } 사용함
# A tool call's whole line while the agent asks a helper; $target is the helper's task.
tools-asking-helper = 하위 에이전트에게 요청 중 · { $target }
# A tool call's whole line once the agent asked a helper; $target is the helper's task.
tools-asked-helper = 하위 에이전트에게 요청함 · { $target }
# Claude waits for the Subagents it started; the line has no target.
tools-waiting-for-subagents = 하위 에이전트 기다리는 중
tools-waited-for-subagents = 하위 에이전트를 기다림
# Claude stops a Subagent it started.
tools-stopping-subagent = 하위 에이전트 중지 중
tools-stopped-subagent = 하위 에이전트 중지함
# Claude lists the agents, such as Codex, that it can start as Subagents.
tools-listing-agents = 시작할 수 있는 에이전트 확인 중
tools-listed-agents = 시작할 수 있는 에이전트 확인함
# The working row, while a Subagent is being started.
tools-under-way-subagent = 하위 에이전트 시작 중
# A search pattern shown in quotes. $text is the pattern.
tools-quoted = '{ $text }'

## What the working row says a tool is doing.

# The working row while a shell command runs.
tools-under-way-command = 명령 실행 중
# The working row while a file is read.
tools-under-way-read = 파일 읽는 중
# The working row while a file is created.
tools-under-way-write = 파일 생성 중
# The working row while a file is changed.
tools-under-way-edit = 파일 변경 중
# The working row while files are searched.
tools-under-way-search-files = 파일 검색 중
# The working row while the web is searched.
tools-under-way-search-web = 웹 검색 중
# The working row while a web page is read.
tools-under-way-fetch = 웹 페이지 읽는 중
# The working row while the task list is updated.
tools-under-way-task-list = 작업 목록 업데이트 중
# The working row while a connected app's tool runs. $server is the app's name, such as Gmail.
tools-under-way-server = { $server } 사용 중
# The working row while a tool with no special words runs. $tool is its name.
tools-under-way-tool = { $tool } 실행 중

## An MCP tool's line. $target is the query, or the tool's name.

# A connected app's search, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-searching = { $server }에서 { $target } 검색 중
# A connected app's search, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-searched = { $server }에서 { $target } 검색함
# A connected app's tool, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-using = { $server } 사용 중 · { $target }
# A connected app's tool, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-used = { $server } 사용함 · { $target }

## The panel heading over a turn's questions.

# The heading when the user answered none of the questions. $total is how many were asked.
tools-questions-unanswered = 질문 { $total }개에 답하지 않았어요
# The heading when the user answered all of them. $total is how many were asked.
tools-questions-answered-all = 질문 { $total }개에 답했어요
# The heading when the user answered some of them. $answered is how many, $total how many were asked.
tools-questions-answered-some = 질문 { $total }개 중 { $answered }개에 답했어요
