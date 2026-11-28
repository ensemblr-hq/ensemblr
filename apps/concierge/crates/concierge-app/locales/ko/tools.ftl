## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## The verbs of a tool call's line. Each pair is the present tense while it runs, then the past once it is done; the line goes on with what it acted on.

# A tool call's verb while a file is being read.
tools-verb-reading = 읽는 중
# A tool call's verb once a file was read.
tools-verb-read = 읽음
# A tool call's verb while a file is being created.
tools-verb-creating = 생성 중
# A tool call's verb once a file was created.
tools-verb-created = 생성함
# A tool call's verb while a file is being changed.
tools-verb-changing = 변경 중
# A tool call's verb once a file was changed.
tools-verb-changed = 변경함
# A tool call's verb while file names are being matched; the pattern follows.
tools-verb-looking-for = 찾는 중 ·
# A tool call's verb once file names were matched; the pattern follows.
tools-verb-looked-for = 찾아봄 ·
# A tool call's verb while text is being searched for; the pattern follows.
tools-verb-searching-for = 검색 중 ·
# A tool call's verb once text was searched for; the pattern follows.
tools-verb-searched-for = 검색함 ·
# A tool call's verb while the web is being searched; the query follows.
tools-verb-searching-web-for = 웹에서 검색 중 ·
# A tool call's verb once the web was searched; the query follows.
tools-verb-searched-web-for = 웹에서 검색함 ·
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = 작업 목록 업데이트 중
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = 작업 목록 업데이트함
# A tool call's verb while a skill is in use; the skill's name follows.
tools-verb-using-skill = 스킬 사용 중 ·
# A tool call's verb once a skill was used; the skill's name follows.
tools-verb-used-skill = 스킬 사용함 ·
# A tool call's verb while the agent asks a helper; the helper's task follows.
tools-verb-asking-helper = 하위 에이전트에게 요청 중 ·
# A tool call's verb once the agent asked a helper; the helper's task follows.
tools-verb-asked-helper = 하위 에이전트에게 요청함 ·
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

## An MCP tool's line; the query or the tool's name follows.

# A connected app's search, while it runs. $server is the app's name.
tools-mcp-searching = { $server }에서 검색 중 ·
# A connected app's search, once it ran. $server is the app's name.
tools-mcp-searched = { $server }에서 검색함 ·
# A connected app's tool, while it runs. $server is the app's name.
tools-mcp-using = { $server } 사용 중 ·
# A connected app's tool, once it ran. $server is the app's name.
tools-mcp-used = { $server } 사용함 ·

## The panel heading over a turn's questions.

# The heading when the user answered none of the questions. $total is how many were asked.
tools-questions-unanswered = 질문 { $total }개에 답하지 않았어요
# The heading when the user answered all of them. $total is how many were asked.
tools-questions-answered-all = 질문 { $total }개에 답했어요
# The heading when the user answered some of them. $answered is how many, $total how many were asked.
tools-questions-answered-some = 질문 { $total }개 중 { $answered }개에 답했어요
