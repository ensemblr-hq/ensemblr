## What an agent's tools did, in the present and past tense, as the timeline and the permission card say it.

## A tool call's line. Each pair is the present tense while it runs, then the past once it is done. $target is what the call acted on; its place in the line is the language's own.

# A tool call's whole line while a file is being read. $target is the file's name.
tools-reading = { $target } を読み取り中
# A tool call's whole line once a file was read. $target is the file's name.
tools-read = { $target } を読み取りました
# A tool call's whole line while a file is being created. $target is the file's name.
tools-creating = { $target } を作成中
# A tool call's whole line once a file was created. $target is the file's name.
tools-created = { $target } を作成しました
# A tool call's whole line while a file is being changed. $target is the file's name.
tools-changing = { $target } を変更中
# A tool call's whole line once a file was changed. $target is the file's name.
tools-changed = { $target } を変更しました
# A tool call's whole line while file names are being matched. $target is the pattern.
tools-looking-for = ファイル名 { $target } を探しています
# A tool call's whole line once file names were matched. $target is the pattern.
tools-looked-for = ファイル名 { $target } を探しました
# A tool call's whole line while text is being searched for. $target is the pattern.
tools-searching-for = テキスト { $target } を検索中
# A tool call's whole line once text was searched for. $target is the pattern.
tools-searched-for = テキスト { $target } を検索しました
# A tool call's whole line while the web is being searched. $target is the query.
tools-searching-web-for = { $target } を Web で検索中
# A tool call's whole line once the web was searched. $target is the query.
tools-searched-web-for = { $target } を Web で検索しました
# A tool call's whole line while the task list is being updated.
tools-verb-updating-task-list = タスクリストを更新中
# A tool call's whole line once the task list was updated.
tools-verb-updated-task-list = タスクリストを更新しました
# A tool call's whole line while a skill is in use; $target is the skill's name.
tools-using-skill = スキル { $target } を使用中
# A tool call's whole line once a skill was used; $target is the skill's name.
tools-used-skill = スキル { $target } を使用しました
# A tool call's whole line while the agent asks a helper; $target is the helper's task.
tools-asking-helper = ヘルパーに依頼中：{ $target }
# A tool call's whole line once the agent asked a helper; $target is the helper's task.
tools-asked-helper = ヘルパーに依頼しました：{ $target }
# Claude waits for the Subagents it started; the line has no target.
tools-waiting-for-subagents = サブエージェントを待機中
tools-waited-for-subagents = サブエージェントを待ちました
# Claude stops a Subagent it started.
tools-stopping-subagent = サブエージェントを停止中
tools-stopped-subagent = サブエージェントを停止しました
# Claude lists the agents, such as Codex, that it can start as Subagents.
tools-listing-agents = 起動できるエージェントを確認中
tools-listed-agents = 起動できるエージェントを確認しました
# The working row, while a Subagent is being started.
tools-under-way-subagent = サブエージェントを起動中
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

## An MCP tool's line. $target is the query, or the tool's name.

# A connected app's search, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-searching = { $server } で { $target } を検索中
# A connected app's search, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-searched = { $server } で { $target } を検索しました
# A connected app's tool, while it runs. $server is the app's name, $target the query or the tool.
tools-mcp-using = { $server } の { $target } を使用中
# A connected app's tool, once it ran. $server is the app's name, $target the query or the tool.
tools-mcp-used = { $server } の { $target } を使用しました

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

