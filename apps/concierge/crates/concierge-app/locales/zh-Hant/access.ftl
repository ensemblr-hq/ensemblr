## Access levels, Grants, Approval modes and permission prompts. Access level and Grant names (Sandboxed, Folder access, Home access, Full access, Browser control, Computer use) are glossary terms and arrive as variables.

# The title of the question that comes first when a pick would start Never ask.
access-never-ask-title = 要使用「一律不詢問」嗎？

# What the question before Never ask says.
access-never-ask-detail = 使用「一律不詢問」時，即使自動化無人監看，代理程式也會直接永久刪除檔案。存取範圍仍受存取層級限制。

# The button that goes ahead with Never ask. The other button is Cancel.
access-never-ask-confirm = 使用「一律不詢問」

# The Access level picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-change-note = 調低存取層級會立即停止此任務中的 { $agent }；調高則會等這一輪結束。送出下一則訊息時，會以新的存取層級重新啟動。

# The Grant picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-grant-change-note = 關閉授權會立即停止此任務中的 { $agent }；開啟授權則會等這一輪結束。送出下一則訊息時，會重新啟動。

# Why something that widens a Task's reach can't be chosen while a Task uses the computer: its pointer could choose it.
access-held-back = 任務正在使用你的電腦時無法變更。

# A Grant below its floor, when the floor is the top level. $level is an Access level name.
access-grant-needs-top = 需要「{ $level }」。

# A Grant below its floor, when a higher level also works. $level is an Access level name.
access-grant-needs-higher = 需要「{ $level }」或更高的存取層級。

# A Grant only Claude Code can use, in a Task on another agent.
access-grant-needs-claude-code = 需要 Claude Code。
# What the Browser control Grant does. $agent is the agent's name.
access-grant-browser = { $agent } 會使用你目前已登入的瀏覽器。

# What the Computer use Grant does. $agent is the agent's name.
access-grant-computer = 每輪經你允許後，{ $agent } 都能查看畫面並操作滑鼠與鍵盤。

# What the Sandboxed Access level allows. "Scratch", "Project" and "Memory" are glossary terms.
access-level-sandboxed = 只能存取任務暫存區，以及所屬專案的目錄和記憶中的檔案。

# What the Folder access level allows.
access-level-folder = 可使用隔離的 Shell 和附加的資料夾。

# What the Home access level allows.
access-level-home = 可存取家目錄中機密資料以外的內容，並自由連線。

# What the Full access level allows.
access-level-full = 以你的身分操作，無隔離限制。

# An Access level's description followed by the Grant it would switch off. $note is the description, $grants the Grant names.
access-switches-off = { $note } 會關閉 { $grants }。

# An Access level's description followed by the reason it can't be chosen. $note is the description, $reason the reason.
# Same as English.
access-level-held-back = { $note } { $reason }

# Two or more names joined into one list. $rest is the earlier names, $last the final one.
access-list-and = { $rest } 和 { $last }

# The Grants button's label with no Grant on.
access-grants-none = 無授權

# The Grants button's label with several Grants on. $count is how many.
access-grants-many = { $count } 項授權

# The history line when Grants changed but none is named.
access-grants-changed = 授權已變更。

# The history line when Grants were switched on. $names is the Grant names.
access-grants-on = 已開啟 { $names }。

# The history line when Grants were switched off. $names is the Grant names.
access-grants-off = 已關閉 { $names }。

# The history line when some Grants were switched on and others off.
access-grants-on-off = 已開啟 { $on }，並關閉 { $off }。

# The Task header's one button: Access level and Approval mode. Keep it short.
# Same as English.
access-reach = { $level } · { $approval }

# The Task header's one button with at least one Grant on. Keep it short.
# Same as English.
access-reach-grants = { $level } · { $approval } · { $grants }

# The reach menu's row that opens the Access levels. Keep it short.
access-row-level = 存取層級：{ $level }

# The reach menu's row that opens the Approval modes. Keep it short.
access-row-approval = 核准模式：{ $approval }

# The reach menu's row that opens the Grants, with none on. Keep it short.
access-row-grants-none = 授權：無

# The reach menu's row that opens the Grants, with one on. Keep it short.
access-row-grants-one = 授權：{ $grant }

# The reach menu's row that opens the Grants, with several on. Keep it short.
access-row-grants-many = 授權：已開啟 { $count } 項

# A permission prompt's sentence when the agent wants to run a command. $agent is the agent's name.
access-asked-bash = { $agent } 想執行指令

# A permission prompt's sentence when the agent wants to read a file.
access-asked-read = { $agent } 想讀取檔案

# A permission prompt's sentence when the agent wants to write a file.
access-asked-write = { $agent } 想寫入檔案

# A permission prompt's sentence when the agent wants to change a file.
access-asked-edit = { $agent } 想變更檔案

# A permission prompt's sentence when the agent wants to search the user's files.
access-asked-search-files = { $agent } 想搜尋你的檔案

# A permission prompt's sentence when the agent wants to open a web page.
access-asked-web-fetch = { $agent } 想開啟網頁

# A permission prompt's sentence when the agent wants to search the web.
access-asked-web-search = { $agent } 想搜尋網路

# A permission prompt's sentence for a tool with no everyday words. $shown is the tool's name.
access-asked-other = { $agent } 想使用 { $shown }

# Over a permission prompt or Questions: the Subagent that asks, by its Harness, such as "Codex".
access-asker = { $harness } 子代理程式
# As above, with a few words on its work, such as "Check the totals".
access-asker-at-work = { $harness } 子代理程式：{ $description }

# The third answer on a permanent-delete prompt in Auto, when the scope is too long for the button.
access-allow-for-task = 允許到此任務結束

# The third answer's button when it names its scope. $what is the program or tool; keep it short.
access-allow-every = 在此任務中一律允許「{ $what }」

# The third answer's tooltip. $deleter is the deleting program or tool.
access-allow-every-note = 此任務中之後的每個「{ $deleter }」都會直接允許，不再詢問。

# How a permission prompt ended: allowed once.
access-outcome-allowed = 已允許

# How a permission prompt ended: allowed for the rest of the Task. $deleter is the program or tool.
access-outcome-allowed-for-task-named = 已允許「{ $deleter }」，直到此任務結束

# How a permission prompt ended: allowed for the rest of the Task, with no program named.
access-outcome-allowed-for-task = 已允許，直到此任務結束

# How a permission prompt ended: denied.
access-outcome-denied = 已拒絕

# How a permission prompt ended: withdrawn.
access-outcome-withdrawn = 已撤回

# An Approval mode's name: Ask. Keep it short.
access-mode-ask = 詢問

# An Approval mode's name: Auto. Keep it short.
access-mode-auto = 自動

# An Approval mode's name: Never ask. Keep it short.
access-mode-never-ask = 一律不詢問

# Why a permission prompt asks: the Task's Approval mode is Ask, so every write, shell command and outbound action needs the user's answer. Shown on the prompt and its line in the history.
access-ask-reason-approval-mode = 核准模式「詢問」會在每次寫入、執行 shell 指令和對外操作前先徵求你的同意。
# Why a permission prompt asks: the action deletes files for good.
access-ask-reason-permanent-delete = 這會永久刪除檔案。
# Why a permission prompt asks: the action goes outside the Task's Access level.
access-ask-reason-outside-access-level = 這超出了任務的存取層級範圍。
# Why a permission prompt asks: the Connector the call uses is set to Ask first.
access-ask-reason-connector-asks-first = 此連接器設為「先詢問」。
