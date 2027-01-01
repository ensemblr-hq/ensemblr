## Access levels, Grants, Approval modes and permission prompts. Access level and Grant names (Sandboxed, Folder access, Home access, Full access, Browser control, Computer use) are glossary terms and arrive as variables.

# The title of the question that comes first when a pick would start Never ask.
access-never-ask-title = 要使用「从不询问」吗？

# What the question before Never ask says.
access-never-ask-detail = 启用后，智能体会直接永久删除文件，即使自动化无人值守也是如此。访问范围仍受访问级别限制。

# The button that goes ahead with Never ask. The other button is Cancel.
access-never-ask-confirm = 使用「从不询问」

# The Access level picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-change-note = 降低访问级别会立即停止此任务中的 { $agent }；提高级别则等本轮结束。发送下一条消息时，将按新的级别重新启动。

# The Grant picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-grant-change-note = 关闭授权会立即停止此任务中的 { $agent }；开启授权则等本轮结束。发送下一条消息时，它将重新启动。

# Why something that widens a Task's reach can't be chosen while a Task uses the computer: its pointer could choose it.
access-held-back = 任务正在使用你的计算机时无法更改。

# A Grant below its floor, when the floor is the top level. $level is an Access level name.
access-grant-needs-top = 需要{ $level }。

# A Grant below its floor, when a higher level also works. $level is an Access level name.
access-grant-needs-higher = 需要{ $level }或更高的访问级别。

# A Grant only Claude Code can use, in a Task on another agent.
access-grant-needs-claude-code = 需要 Claude Code。
# What the Browser control Grant does. $agent is the agent's name.
access-grant-browser = { $agent } 会使用你真实且已登录的浏览器。

# What the Computer use Grant does. $agent is the agent's name.
access-grant-computer = 每轮获得你的允许后，{ $agent } 可以查看屏幕并操作鼠标和键盘。

# What the Sandboxed Access level allows. "Scratch", "Project" and "Memory" are glossary terms.
access-level-sandboxed = 只能访问任务暂存区，以及所属项目的目录和记忆中的文件。

# What the Folder access level allows.
access-level-folder = 可使用受限的 Shell，并访问附加的文件夹。

# What the Home access level allows.
access-level-home = 可访问主目录中除机密外的内容，并可联网。

# What the Full access level allows.
access-level-full = 以你的身份操作，访问范围不受限制。

# An Access level's description followed by the Grant it would switch off. $note is the description, $grants the Grant names.
access-switches-off = { $note }将关闭{ $grants }。

# An Access level's description followed by the reason it can't be chosen. $note is the description, $reason the reason.
# Same as English.
access-level-held-back = { $note } { $reason }

# Two or more names joined into one list. $rest is the earlier names, $last the final one.
access-list-and = { $rest }和{ $last }

# The Grants button's label with no Grant on.
access-grants-none = 无授权

# The Grants button's label with several Grants on. $count is how many.
access-grants-many = { $count } 项授权

# The history line when Grants changed but none is named.
access-grants-changed = 授权已更改。

# The history line when Grants were switched on. $names is the Grant names.
access-grants-on = 已开启{ $names }。

# The history line when Grants were switched off. $names is the Grant names.
access-grants-off = 已关闭{ $names }。

# The history line when some Grants were switched on and others off.
access-grants-on-off = 已开启{ $on }并关闭{ $off }。

# The Task header's one button: Access level and Approval mode. Keep it short.
# Same as English.
access-reach = { $level } · { $approval }

# The Task header's one button with at least one Grant on. Keep it short.
# Same as English.
access-reach-grants = { $level } · { $approval } · { $grants }

# The reach menu's row that opens the Access levels. Keep it short.
access-row-level = 访问级别：{ $level }

# The reach menu's row that opens the Approval modes. Keep it short.
access-row-approval = 审批模式：{ $approval }

# The reach menu's row that opens the Grants, with none on. Keep it short.
access-row-grants-none = 授权：无

# The reach menu's row that opens the Grants, with one on. Keep it short.
access-row-grants-one = 授权：{ $grant }

# The reach menu's row that opens the Grants, with several on. Keep it short.
access-row-grants-many = 授权：已开启 { $count } 项

# A permission prompt's sentence when the agent wants to run a command. $agent is the agent's name.
access-asked-bash = { $agent } 想运行命令

# A permission prompt's sentence when the agent wants to read a file.
access-asked-read = { $agent } 想读取文件

# A permission prompt's sentence when the agent wants to write a file.
access-asked-write = { $agent } 想写入文件

# A permission prompt's sentence when the agent wants to change a file.
access-asked-edit = { $agent } 想修改文件

# A permission prompt's sentence when the agent wants to search the user's files.
access-asked-search-files = { $agent } 想搜索你的文件

# A permission prompt's sentence when the agent wants to open a web page.
access-asked-web-fetch = { $agent } 想打开网页

# A permission prompt's sentence when the agent wants to search the web.
access-asked-web-search = { $agent } 想搜索网络

# A permission prompt's sentence for a tool with no everyday words. $shown is the tool's name.
access-asked-other = { $agent } 想使用 { $shown }

# Over a permission prompt or Questions: the Subagent that asks, by its Harness, such as "Codex".
access-asker = { $harness } 子智能体
# As above, with a few words on its work, such as "Check the totals".
access-asker-at-work = { $harness } 子智能体：{ $description }

# The third answer on a permanent-delete prompt in Auto, when the scope is too long for the button.
access-allow-for-task = 在此任务中始终允许

# The third answer's button when it names its scope. $what is the program or tool; keep it short.
access-allow-every = 允许此任务中的所有「{ $what }」操作

# The third answer's tooltip. $deleter is the deleting program or tool.
access-allow-every-note = 此任务中后续的「{ $deleter }」操作均无需询问。

# How a permission prompt ended: allowed once.
access-outcome-allowed = 已允许

# How a permission prompt ended: allowed for the rest of the Task. $deleter is the program or tool.
access-outcome-allowed-for-task-named = 已允许此任务后续的「{ $deleter }」操作

# How a permission prompt ended: allowed for the rest of the Task, with no program named.
access-outcome-allowed-for-task = 已在此任务中设为始终允许

# How a permission prompt ended: denied.
access-outcome-denied = 已拒绝

# How a permission prompt ended: withdrawn.
access-outcome-withdrawn = 已撤回

# An Approval mode's name: Ask. Keep it short.
access-mode-ask = 询问

# An Approval mode's name: Auto. Keep it short.
access-mode-auto = 自动

# An Approval mode's name: Never ask. Keep it short.
access-mode-never-ask = 从不询问

# Why a permission prompt asks: the Task's Approval mode is Ask, so every write, shell command and outbound action needs the user's answer. Shown on the prompt and its line in the history.
access-ask-reason-approval-mode = 审批模式「询问」会在每次写入、运行 shell 命令和对外操作前先征求你的同意。
# Why a permission prompt asks: the action deletes files for good.
access-ask-reason-permanent-delete = 这会永久删除文件。
# Why a permission prompt asks: the action goes outside the Task's Access level.
access-ask-reason-outside-access-level = 这超出了任务的访问级别范围。
# Why a permission prompt asks: the Connector the call uses is set to Ask first.
access-ask-reason-connector-asks-first = 此连接器设为「先询问」。
