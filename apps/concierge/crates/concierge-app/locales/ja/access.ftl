## Access levels, Grants, Approval modes and permission prompts. Access level and Grant names (Sandboxed, Folder access, Home access, Full access, Browser control, Computer use) are glossary terms and arrive as variables.

# The title of the question that comes first when a pick would start Never ask.
access-never-ask-title = 「確認なし」を使用しますか？

# What the question before Never ask says.
access-never-ask-detail =
    「確認なし」では、エージェントは確認せずにファイルを完全に削除します。誰も見ていないオートメーションでも同じです。アクセスレベルは引き続き、アクセスできる範囲を制限します。

# The button that goes ahead with Never ask. The other button is Cancel.
access-never-ask-confirm = 「確認なし」を使用

# The Access level picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-change-note = レベルを下げると、このタスクの { $agent } はすぐに停止します。上げた場合はターンの終了を待ちます。次のメッセージで、新しいレベルで再び開始します。

# The Grant picker's footer. $agent is the agent's name (Claude Code, Codex, Pi, Muse Code).
access-grant-change-note = オフにすると、このタスクの { $agent } はすぐに停止します。オンにした場合はターンの終了を待ちます。次のメッセージで再び開始します。

# Why something that widens a Task's reach can't be chosen while a Task uses the computer: its pointer could choose it.
access-held-back = タスクがコンピューターを使用中は選べません。

# A Grant below its floor, when the floor is the top level. $level is an Access level name.
access-grant-needs-top = { $level } が必要です。

# A Grant below its floor, when a higher level also works. $level is an Access level name.
access-grant-needs-higher = { $level } 以上が必要です。

# A Grant only Claude Code can use, in a Task on another agent.
access-grant-needs-claude-code = Claude Code が必要です。
# What the Browser control Grant does. $agent is the agent's name.
access-grant-browser = { $agent } がログイン済みの実際のブラウザを使用します。

# What the Computer use Grant does. $agent is the agent's name.
access-grant-computer = { $agent } が画面を見て、マウスとキーボードを操作します。ターンごとに許可が必要です。

# What the Sandboxed Access level allows. "Scratch", "Project" and "Memory" are glossary terms.
access-level-sandboxed = ファイルは、タスクの作業用領域と、プロジェクトのディレクトリおよびメモリのみ。

# What the Folder access level allows.
access-level-folder = 隔離されたシェルと、添付したフォルダ。

# What the Home access level allows.
access-level-home = シークレットを除くホームディレクトリと、開放されたネットワーク。

# What the Full access level allows.
access-level-full = 隔離なしで、あなたとして動作します。

# An Access level's description followed by the Grant it would switch off. $note is the description, $grants the Grant names.
access-switches-off = { $note } { $grants } をオフにします。

# An Access level's description followed by the reason it can't be chosen. $note is the description, $reason the reason.
access-level-held-back = { $note } { $reason }

# Two or more names joined into one list. $rest is the earlier names, $last the final one.
access-list-and = { $rest }、{ $last }

# The Grants button's label with no Grant on.
access-grants-none = 許可なし

# The Grants button's label with several Grants on. $count is how many.
access-grants-many = 許可{ $count }件

# The history line when Grants changed but none is named.
access-grants-changed = 許可を変更しました。

# The history line when Grants were switched on. $names is the Grant names.
access-grants-on = { $names } をオンにしました。

# The history line when Grants were switched off. $names is the Grant names.
access-grants-off = { $names } をオフにしました。

# The history line when some Grants were switched on and others off.
access-grants-on-off = { $on } をオンに、{ $off } をオフにしました。

# The Task header's one button: Access level and Approval mode. Keep it short.
access-reach = { $level } · { $approval }

# The Task header's one button with at least one Grant on. Keep it short.
access-reach-grants = { $level } · { $approval } · { $grants }

# The reach menu's row that opens the Access levels. Keep it short.
access-row-level = アクセスレベル：{ $level }

# The reach menu's row that opens the Approval modes. Keep it short.
access-row-approval = 承認モード：{ $approval }

# The reach menu's row that opens the Grants, with none on. Keep it short.
access-row-grants-none = 許可：なし

# The reach menu's row that opens the Grants, with one on. Keep it short.
access-row-grants-one = 許可：{ $grant }

# The reach menu's row that opens the Grants, with several on. Keep it short.
access-row-grants-many = 許可：{ $count }件オン

# A permission prompt's sentence when the agent wants to run a command. $agent is the agent's name.
access-asked-bash = { $agent } がコマンドを実行しようとしています

# A permission prompt's sentence when the agent wants to read a file.
access-asked-read = { $agent } がファイルを読み取ろうとしています

# A permission prompt's sentence when the agent wants to write a file.
access-asked-write = { $agent } がファイルを書き込もうとしています

# A permission prompt's sentence when the agent wants to change a file.
access-asked-edit = { $agent } がファイルを変更しようとしています

# A permission prompt's sentence when the agent wants to search the user's files.
access-asked-search-files = { $agent } がファイルを検索しようとしています

# A permission prompt's sentence when the agent wants to open a web page.
access-asked-web-fetch = { $agent } が Web ページを開こうとしています

# A permission prompt's sentence when the agent wants to search the web.
access-asked-web-search = { $agent } が Web を検索しようとしています

# A permission prompt's sentence for a tool with no everyday words. $shown is the tool's name.
access-asked-other = { $agent } が { $shown } を使用しようとしています

# Over a permission prompt or Questions: the Subagent that asks, by its Harness, such as "Codex".
access-asker = { $harness } のサブエージェント
# As above, with a few words on its work, such as "Check the totals".
access-asker-at-work = { $harness } のサブエージェント：{ $description }

# The third answer on a permanent-delete prompt in Auto, when the scope is too long for the button.
access-allow-for-task = このタスクの間は許可

# The third answer's button when it names its scope. $what is the program or tool; keep it short.
access-allow-every = このタスクの「{ $what }」をすべて許可

# The third answer's tooltip. $deleter is the deleting program or tool.
access-allow-every-note = このタスクでは、以降の「{ $deleter }」を確認なしですべて許可します。

# How a permission prompt ended: allowed once.
access-outcome-allowed = 許可しました

# How a permission prompt ended: allowed for the rest of the Task. $deleter is the program or tool.
access-outcome-allowed-for-task-named = このタスクの間は「{ $deleter }」を許可しました

# How a permission prompt ended: allowed for the rest of the Task, with no program named.
access-outcome-allowed-for-task = このタスクの間は許可しました

# How a permission prompt ended: denied.
access-outcome-denied = 拒否しました

# How a permission prompt ended: withdrawn.
access-outcome-withdrawn = 取り下げられました

# An Approval mode's name: Ask. Keep it short.
access-mode-ask = 確認する

# An Approval mode's name: Auto. Keep it short.
access-mode-auto = 自動

# An Approval mode's name: Never ask. Keep it short.
access-mode-never-ask = 確認しない

# Why a permission prompt asks: the Task's Approval mode is Ask, so every write, shell command and outbound action needs the user's answer. Shown on the prompt and its line in the history.
access-ask-reason-approval-mode = 承認モード「確認する」は、書き込み、シェルコマンド、外部への操作のたびに確認します。
# Why a permission prompt asks: the action deletes files for good.
access-ask-reason-permanent-delete = これはファイルを完全に削除します。
# Why a permission prompt asks: the action goes outside the Task's Access level.
access-ask-reason-outside-access-level = これはタスクのアクセスレベルの範囲外です。
# Why a permission prompt asks: the Connector the call uses is set to Ask first.
access-ask-reason-connector-asks-first = このコネクタは「先に確認」に設定されています。
