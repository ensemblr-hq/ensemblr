## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## The verbs of a tool call's line. Each pair is the present tense while it runs, then the past once it is done; the line goes on with what it acted on.

# A tool call's verb while a file is being read.
tools-verb-reading = 読み取り中
# A tool call's verb once a file was read.
tools-verb-read = 読み取り済み
# A tool call's verb while a file is being created.
tools-verb-creating = 作成中
# A tool call's verb once a file was created.
tools-verb-created = 作成済み
# A tool call's verb while a file is being changed.
tools-verb-changing = 変更中
# A tool call's verb once a file was changed.
tools-verb-changed = 変更済み
# A tool call's verb while file names are being matched; the pattern follows.
tools-verb-looking-for = ファイル名を探しています：
# A tool call's verb once file names were matched; the pattern follows.
tools-verb-looked-for = ファイル名を探しました：
# A tool call's verb while text is being searched for; the pattern follows.
tools-verb-searching-for = テキストを検索中：
# A tool call's verb once text was searched for; the pattern follows.
tools-verb-searched-for = テキストを検索しました：
# A tool call's verb while the web is being searched; the query follows.
tools-verb-searching-web-for = Web を検索中：
# A tool call's verb once the web was searched; the query follows.
tools-verb-searched-web-for = Web を検索しました：
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = タスクリストを更新中
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = タスクリストを更新しました
# A tool call's verb while a skill is in use; the skill's name follows.
tools-verb-using-skill = スキルを使用中：
# A tool call's verb once a skill was used; the skill's name follows.
tools-verb-used-skill = スキルを使用しました：
# A tool call's verb while the agent asks a helper; the helper's task follows.
tools-verb-asking-helper = ヘルパーに依頼中：
# A tool call's verb once the agent asked a helper; the helper's task follows.
tools-verb-asked-helper = ヘルパーに依頼しました：
# A search pattern shown in quotes. $text is the pattern.
tools-quoted = 「{ $text }」

## What the working row says a tool is doing.

# The working row while a shell command runs.
tools-under-way-command = コマンドを実行中
# The working row while a file is read.
tools-under-way-read = ファイルを読み取り中
# The working row while a file is created.
tools-under-way-write = ファイルを作成中
# The working row while a file is changed.
tools-under-way-edit = ファイルを変更中
# The working row while files are searched.
tools-under-way-search-files = ファイルを検索中
# The working row while the web is searched.
tools-under-way-search-web = Web を検索中
# The working row while a web page is read.
tools-under-way-fetch = Web ページを読み取り中
# The working row while the task list is updated.
tools-under-way-task-list = タスクリストを更新中
# The working row while a connected app's tool runs. $server is the app's name, such as Gmail.
tools-under-way-server = { $server } を使用中
# The working row while a tool with no special words runs. $tool is its name.
tools-under-way-tool = { $tool } を実行中

## An MCP tool's line; the query or the tool's name follows.

# A connected app's search, while it runs. $server is the app's name.
tools-mcp-searching = { $server } を検索中：
# A connected app's search, once it ran. $server is the app's name.
tools-mcp-searched = { $server } を検索しました：
# A connected app's tool, while it runs. $server is the app's name.
tools-mcp-using = { $server } を使用中：
# A connected app's tool, once it ran. $server is the app's name.
tools-mcp-used = { $server } を使用しました：

## The panel heading over a turn's questions.

# The heading when the user answered none of the questions. $total is how many were asked.
tools-questions-unanswered = { $total ->
   *[other] { $total }件の質問に回答しませんでした
}
# The heading when the user answered all of them. $total is how many were asked.
tools-questions-answered-all = { $total ->
   *[other] { $total }件の質問に回答しました
}
# The heading when the user answered some of them. $answered is how many, $total how many were asked.
tools-questions-answered-some = { $total ->
   *[other] { $total }件中{ $answered }件の質問に回答しました
}

