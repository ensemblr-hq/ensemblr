## The Repository Settings panes: Git, Scripts, Actions, Security and the layers behind each value.

# Shown when no Project is picked in the Repository Settings list.
repo-settings-no-project = 從左側清單選擇專案，即可查看設定。
# Shown while the Project's settings load.
repo-settings-loading = 正在讀取專案設定…
# Over a pane, when the values come from a Workspace's branch. $branch is the branch name. Keep the `backticks` and the file name.
repo-settings-reading-branch = 設定值來自 `{ $branch }` 分支的 `.ensemblr/settings.toml`、你在此專案中的個人設定，以及 config.json。
# Over a pane, when the values come from the Project's checkout. Keep the `backticks` and the file name.
repo-settings-reading-checkout = 設定值來自專案工作目錄中的 `.ensemblr/settings.toml`、你在此專案中的個人設定，以及 config.json。
# Shown when the Project has no committed settings file. Keep the `backticks` and the file name.
repo-settings-no-file = 此專案未提交 `.ensemblr/settings.toml`，設定值來自你在此專案中的個人設定和 config.json。
# Shown when settings.toml doesn't parse. $line and $column say where. Keep the `backticks` and the file name.
repo-settings-unparseable = 無法解析 `.ensemblr/settings.toml`（第 { $line } 行，第 { $column } 欄）。修正前會忽略其中的設定，也不會寫入此檔案。

# A layer's name, as a row says where its value comes from. Keep file names as they are.
# Same as English.
repo-settings-source-worktreeinclude = .worktreeinclude
# Same as English.
repo-settings-source-committed = settings.toml
repo-settings-source-personal = 你的設定值
repo-settings-source-user-rule = config.json 規則
# Same as English.
repo-settings-source-user-default = config.json
repo-settings-source-built-in = 預設值

# Where a layered row's effective value comes from, in "In effect: value · from".
repo-settings-in-effect-default = 預設
repo-settings-in-effect-override = 你的覆寫值
# What a layered row leads with. $value is the value in effect, $from where it comes from.
repo-settings-in-effect = 生效值：{ $value } · { $from }

# The small label over the user's own field on a layered row.
repo-settings-your-override = 你的覆寫值
# Over a Setup or Archive field: it edits the file the repository shares.
repo-settings-script-shared = 在 settings.toml 共用
# The disclosure that hides the list of layers of a key.
repo-settings-layers-hide = 隱藏來源
# The disclosure that lists every layer of a key. $count is the number of layers.
repo-settings-layers-show = 已在 { $count } 處設定
# A layer's own name in the list of layers.
repo-settings-layer-yours = 你的設定
# One layer in that list. $source is the layer's name, $value its value.
repo-settings-layer-line = { $source }：{ $value }
# The layer whose value is in effect, in that list.
repo-settings-layer-line-winning = { $source }：{ $value }（生效中）

# A setting's value shown as a word.
repo-settings-value-on = 開啟
repo-settings-value-off = 關閉
# An empty list of values.
repo-settings-value-nothing = 無
# How many variables a setting holds. $count is the number.
repo-settings-variables = { $count } 個變數

# Section titles of the Git pane.
repo-settings-branches = 分支
repo-settings-archive-and-merge = 封存與合併
repo-settings-upstream = 推送與議題
repo-settings-new-workspaces = 新工作區

# Git pane rows: each setting's label, then the line under it.
repo-settings-git-branch-from = 分支來源
repo-settings-git-branch-from-hint = 新工作區會從此分支建立。
repo-settings-git-branch-prefix = 分支名稱前綴
repo-settings-git-branch-prefix-hint = 每個工作區建立的分支都以此前綴命名。
repo-settings-git-remote = 遠端儲存庫
repo-settings-git-remote-hint = 工作區擷取和推送的遠端儲存庫。
repo-settings-git-delete-branch = 封存時刪除分支
repo-settings-git-delete-branch-hint = 封存工作區時，會刪除該工作區建立的本機分支。遠端分支會保留。
repo-settings-git-archive-after-merge = 合併後封存
repo-settings-git-archive-after-merge-hint = 工作區的拉取請求或合併請求合併後，會封存該工作區。
# The Git pane's forge row: its label, then the line under it. Say that the host decides when it is left on automatic.
repo-settings-git-forge = 程式碼代管平台
repo-settings-git-forge-hint = 當主機位址無法判斷時，此儲存庫所在的程式碼代管平台。自行代管的 GitLab 需要在此選擇 GitLab，或已用 glab 登入。
# The forge row's choices: the name, then the line under it. Keep each short.
repo-settings-git-forge-auto = 自動
repo-settings-git-forge-auto-line = 依主機判斷
# Same as English.
repo-settings-git-forge-github = GitHub
repo-settings-git-forge-github-line = 拉取請求，透過 gh
# Same as English.
repo-settings-git-forge-gitlab = GitLab
repo-settings-git-forge-gitlab-line = 合併請求，透過 glab
repo-settings-git-forge-none = 無
repo-settings-git-forge-none-line = 沒有拉取請求或合併請求
# The forge section's title in the Git pane.
repo-settings-forge = 程式碼代管平台
repo-settings-git-update-base = 合併後更新基底
repo-settings-git-update-base-hint = 合併後會快轉本機基底分支。有獨立提交的分支會維持原狀。
repo-settings-git-set-upstream = 推送時設定上游
repo-settings-git-set-upstream-hint = 在新工作區執行 git push，不加其他參數，就會設定該分支的上游。
repo-settings-git-upstream-issues = 上游議題
repo-settings-git-upstream-issues-hint = 衍生儲存庫使用來源儲存庫的議題。
repo-settings-git-files-to-copy = 要複製的檔案
repo-settings-git-files-to-copy-hint = 建立工作區時，從工作目錄複製這些被忽略的檔案。用逗號分隔萬用字元模式。

# What a text field shows while it is empty and has nothing to fall back to.
repo-settings-not-set = 未設定
# Branch from's first choice. $branch is the branch the layers below set.
repo-settings-branch-from-default = 預設（{ $branch }）
repo-settings-branch-from-default-hint = 使用 settings.toml 或 config.json 指定的分支。
repo-settings-branch-from-project-default = 專案的預設分支
repo-settings-branch-from-project-default-hint = 遠端儲存庫指定的預設分支。
# The first choice of a switch a layer below may decide.
repo-settings-follow-on = 預設（開啟）
repo-settings-follow-off = 預設（關閉）
repo-settings-follow = 預設
repo-settings-follow-hint = 使用 settings.toml、config.json 或預設值。
# A switch's own choices.
repo-settings-switch-on = 開啟
repo-settings-switch-off = 關閉
repo-settings-switch-hint = 僅套用於此專案，不論 config.json 如何設定。
repo-settings-committed-switch-hint = 已寫入工作區的 settings.toml。

# The Scripts pane: the row that names the Workspace written to, then its line.
repo-settings-writes-to = 寫入位置
repo-settings-writes-to-hint = 設定變更會寫入所選工作區的 settings.toml，待該分支合併後套用至專案。

# A Workspace picker with none chosen.
repo-settings-choose-workspace = 選擇工作區
# The default run script picker with none set.
repo-settings-no-default-script = 無
# A Workspace in that picker. $branch is its branch name; a long one is cut to 30 characters, so keep this short.
repo-settings-on-branch = 在 { $branch } 分支上
# Title shown when there is no live Workspace to write scripts onto.
repo-settings-no-workspace-title = 沒有可寫入的工作區
# Why there is no Workspace to write to. Keep the `backticks` and the file name.
repo-settings-no-workspace = 指令碼會儲存在工作區的 `.ensemblr/settings.toml`，待該分支合併後套用至專案。Ensemblr 不會寫入專案本身的工作目錄。
# Button: make a Workspace and stay here to write to it.
repo-settings-new-workspace = 建立用於指令碼的工作區
# The same button while the Workspace is being made.
repo-settings-creating-workspace = 正在建立…
# Section title for the lifecycle scripts.
repo-settings-lifecycle = 生命週期
# The setup script's row: label, then the line under it.
repo-settings-setup = 設定
repo-settings-setup-hint = 開啟工作區時會執行。所依賴的項目未變更時則略過。
# The archive script's row: label, then the line under it.
repo-settings-archive = 封存
repo-settings-archive-hint = 在工作區封存前執行。
# A command field's empty text.
repo-settings-no-command = 未設定指令
# The run mode row: label, then the line under it.
repo-settings-run-mode = 指令碼執行位置
repo-settings-run-mode-hint = 執行指令碼能否在多個工作區同時執行。
# A run mode's name, then the line under it.
repo-settings-run-mode-concurrent = 可同時在多個工作區執行
repo-settings-run-mode-concurrent-hint = 啟動指令碼時，其他工作區中的指令碼會繼續執行。
repo-settings-run-mode-nonconcurrent = 一次限一個工作區
repo-settings-run-mode-nonconcurrent-hint = 啟動指令碼時，會停止此專案其他工作區中正在執行的執行指令碼。
# The "run after setup" row: label, then the line under it.
repo-settings-auto-run = 設定後執行
repo-settings-auto-run-hint = 完成設定後啟動預設的執行指令碼。

# Section title of the Run scripts list.
repo-settings-run-scripts = 執行指令碼
# The line under that title. "Run tab" is the Dock's tab of that name.
repo-settings-run-scripts-line = 底部面板的「執行」分頁會啟動這些指令。
# Shown when the Project has no run script yet.
repo-settings-no-run-scripts = 尚無執行指令碼。
# A run script's line when it is the default and has places. $places is a comma-separated list of places.
repo-settings-run-script-default-available = 預設指令碼。可在 { $places } 使用。
# A run script's line when it is the default.
repo-settings-run-script-default = 預設指令碼。
# A run script's line. $places is a comma-separated list of places.
repo-settings-run-script-available = 可在 { $places } 使用。
# The default script's row: label, then the line under it.
repo-settings-default-script = 預設指令碼
repo-settings-default-script-hint = 底部面板會優先啟動這個指令碼。「設定後執行」也會啟動它。
# The icon picker's tooltip. $icon is the icon's name, such as "Shield check".
repo-settings-icon-tip = 圖示：{ $icon }
# Remove a run script (a button's accessible label). $name is the script's name.
repo-settings-remove = 移除 { $name }
# The question before removing a run script. $name is the script's name.
repo-settings-remove-question = 要移除 { $name } 嗎？
# The remove button.
repo-settings-remove-button = 移除
# Shown when a new script has no name.
repo-settings-needs-name = 請輸入指令碼名稱。
# Shown when a new script has no command.
repo-settings-needs-command = 請輸入指令碼要執行的指令。
# Shown when a new script's name is already used.
repo-settings-name-taken = 已有同名的執行指令碼。
# Shown when a request is made while the computer that holds the Project isn't connected.
repo-settings-not-connected = 存放此專案的電腦尚未連線，未讀取或儲存任何內容。
# Shown when the settings file changed since it was read.
repo-settings-scripts-changed = 檔案在讀取後有變動，未儲存任何內容。請重新修改。
# The line under the question before removing a run script. Keep the file name.
repo-settings-remove-script-line = 會從此專案的 settings.toml 移除。若要還原，請重新新增。
# The new script's name field label.
repo-settings-new-name = 名稱
# The new script's command field label.
repo-settings-new-command = 指令
# The button that adds the new script.
repo-settings-add = 新增
# The new script's row: label, then the line under it. "dev" is an example script name.
repo-settings-add-script = 新增執行指令碼
repo-settings-add-script-hint = 輸入名稱（例如 dev）和要執行的指令。

# Settings file pane: the section about edits made in the checkout.
repo-settings-stranded-section = 工作目錄中的變更
# The checkout's file has edits that are on no branch. Keep the `backticks` and the file name.
repo-settings-stranded = 工作目錄中的 `.ensemblr/settings.toml` 有尚未寫入任何分支的變更。將變更發佈到工作區，待該分支合併後套用至專案。
# Nothing is stranded in the checkout. Keep the `backticks` and the file name.
repo-settings-not-stranded = 工作目錄中的 `.ensemblr/settings.toml` 和上次提交相同，沒有可發佈的變更。
# The Workspace picker's row here: label, then the line under it.
repo-settings-publish-to = 發佈到
repo-settings-publish-to-hint = 工作目錄中的變更會寫入所選工作區的 settings.toml。
# Button: preview the merge.
repo-settings-preview = 預覽合併

# Button: publish the checkout's edits onto a Workspace. $workspace is its name.
repo-settings-publish = 發佈到 { $workspace }
# What the preview's diff is. $workspace is the Workspace's name. Keep the file name.
repo-settings-preview-heading = { $workspace } 的 settings.toml 將變更以下幾行：
# The merge changes nothing. $workspace is the Workspace's name.
repo-settings-nothing-to-merge = { $workspace } 已有這些設定，無需合併。
# The merge conflicts. $count is the number of conflicts, $workspace the Workspace's name.
repo-settings-conflicted = 合併有 { $count } 處衝突，兩個檔案均未變更。請手動編輯 { $workspace } 的檔案。
# Published, with where the old file is. $workspace is the Workspace's name, $path where its file from before is kept. Keep the `backticks`.
repo-settings-published = 已發佈到 { $workspace }。原始檔案位於 `{ $path }`。
# The restore row: label, then the line under it.
repo-settings-restore = 還原工作目錄中的副本
repo-settings-restore-hint = 變更已存入分支後，將工作目錄中的檔案還原到上次提交的版本。
# The restore button.
repo-settings-restore-button = 還原
# The question before restoring. Keep the `backticks` and the file name.
repo-settings-restore-question = 要將工作目錄中的 `.ensemblr/settings.toml` 還原到上次提交的版本嗎？系統會先備份目前編輯的檔案。
# The restore dialog's confirm button.
repo-settings-restore-confirm = 還原
# The restore dialog's cancel button.
repo-settings-cancel = 取消
# Restored, with where the edited copy is. $path is that copy's path. Keep the `backticks`.
repo-settings-restored = 已還原。工作目錄中編輯過的副本位於 `{ $path }`。

# Actions pane: the line over the prompts. Keep the file name.
repo-settings-actions-line = 你的個人提示詞只會在你執行動作時使用。團隊成員會使用 settings.toml 中的共用提示詞。
# Actions pane: the prompts' section title.
repo-settings-prompts = 動作提示詞
# A prompt's label, then the line under it.
repo-settings-prompt-code-review = 程式碼審查
repo-settings-prompt-code-review-hint = 用於「審查」按鈕。
repo-settings-prompt-create-pr = 建立拉取請求或合併請求
repo-settings-prompt-create-pr-hint = 用於「建立拉取請求或合併請求」。
repo-settings-prompt-fix-errors = 修正錯誤
repo-settings-prompt-fix-errors-hint = 用於「修正錯誤」。
repo-settings-prompt-resolve-conflicts = 解決衝突
repo-settings-prompt-resolve-conflicts-hint = 用於「解決衝突」。
repo-settings-prompt-branch-rename = 分支名稱
repo-settings-prompt-branch-rename-hint = 引導代理程式為分支命名。
repo-settings-prompt-general = 每個新聊天
repo-settings-prompt-general-hint = 加在此專案中每個新聊天的第一則訊息之前。
# The committed text's label. Keep the file name.
repo-settings-shared = 在 settings.toml 共用
# The chip of a prompt whose committed text applies. Keep the file name.
repo-settings-from-settings-toml = 來自 settings.toml
# Where the shared text comes from instead, when it isn't committed. $source is a layer's name.
repo-settings-shared-from = 來自 { $source }
# Shown when a prompt has no shared text.
repo-settings-no-shared = 沒有共用提示詞。

# The user's own text's label.
repo-settings-yours-label = 你的提示詞
# The user's own text's empty field.
repo-settings-yours-placeholder = 此動作的個人提示詞
# Says that the user's own text wins over the shared text.
repo-settings-yours-wins = 你的提示詞只會為你取代共用提示詞。

# Security pane: the section title.
repo-settings-permission-mode = 權限模式
# The line under it.
repo-settings-permission-line = 此專案的代理程式在此電腦上執行動作時，需要詢問的範圍。個別工作區的模式優先。
# The choice that follows the lower layers. Keep the file name.
repo-settings-follow-config = 依照 config.json
# The same choice naming the mode it gives now. $mode is a Permission mode's name.
repo-settings-follow-config-mode = 依照 config.json：{ $mode }
repo-settings-follow-config-hint = config.json 為此專案指定的模式。
# A Permission mode's name, then the line under it.
repo-settings-mode-workspace-trusted = 信任工作區
repo-settings-mode-workspace-trusted-hint = 可直接在工作區內作業。超出工作區時會先詢問。
repo-settings-mode-approval-required = 需要核准
repo-settings-mode-approval-required-hint = 每次寫入都會先詢問。
repo-settings-mode-read-only = 唯讀
repo-settings-mode-read-only-hint = 代理程式無法變更任何內容。

# Environment pane: the variables in effect.
repo-settings-variables-in-effect = 目前生效
# The line under them.
repo-settings-variables-in-effect-line = 此專案的代理程式、執行指令碼和終端機可用的變數，以及個別來源。
# Shown when the Project has no variables.
repo-settings-no-variables = 此專案沒有變數。
# A variable that is the user's own.
repo-settings-variable-yours = 你的設定
# A variable's source. $source is a layer's name.
repo-settings-variable-from = 來自 { $source }
# A variable's source when a higher layer hides the user's own. $from is the text of the source above.
repo-settings-variable-shadowed = { $from }（優先於你的設定）
# The user's own variables, as a section title.
repo-settings-yours = 你的設定
# The line under them. Keep NAME=value and the file names as they are.
repo-settings-yours-line = 此處設定僅適用於此電腦上的此專案，每行填一個 NAME=value。同名時，settings.toml 優先，其次是此處設定，最後是 config.json。
# A line that isn't NAME=value. $line is its number. Keep NAME=value as it is.
repo-settings-bad-variable = 第 { $line } 行不符合 NAME=value 格式。名稱限用英文字母、數字和底線（_）。未儲存任何內容。
