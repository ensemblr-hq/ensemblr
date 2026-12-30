## Phase 15's command labels, Settings pane names, theme names, and what a
## settings refusal or notice says.

# Menu and palette label: opens the Settings window.
settings-command-open-settings = 設定…
# Menu and palette label: closes the Settings window.
settings-command-close-settings = 關閉設定
# Menu and palette label: opens Repository Settings.
settings-command-open-repo-settings = 儲存庫設定…
# Menu and palette label: opens the command palette.
settings-command-show-palette = 指令面板…
# Menu and palette label: runs the setup wizard.
settings-command-run-setup-wizard = 設定精靈…
# Menu and palette label: checks the setup again.
settings-command-recheck-setup = 重新檢查設定
# Menu and palette label: copies the diagnostics bundle to the clipboard.
settings-command-copy-diagnostics = 複製診斷套件
# Menu and palette label: opens the file config.json; keep config.json as it is.
settings-command-open-config-file = 開啟 config.json
# Menu and palette label: opens the Workspace in the user's primary editor.
settings-command-open-in-primary = 在編輯器開啟
# Menu and palette label: opens the Open in menu.
settings-command-open-in-menu = 開啟方式…
# Palette label for opening in a specific app.
settings-command-open-in-target = 開啟方式
# Menu and palette label: copies the Workspace's path.
settings-command-copy-path = 複製路徑
# Menu and palette label: opens a repository from GitHub, GitLab or any git address as a Project.
settings-command-open-hosted-project = 開啟儲存庫…
# Menu and palette label: starts a Quick Start Project.
settings-command-quick-start = 快速開始…

# View's submenu of Settings panes.
settings-submenu-settings = 設定
# View's submenu of themes.
settings-submenu-appearance = 外觀

# A Settings pane's name, in the nav and after "Settings:" in the palette.
settings-pane-about = 關於
settings-pane-general = 一般
settings-pane-models = 模型
settings-pane-harnesses = 代理程式執行工具
# The panes of environment variables. Not "Environments", so they don't read as the Environments pane of Machines.
settings-pane-variables = 變數
# Same as English.
settings-pane-git = Git
settings-pane-appearance = 外觀
settings-pane-integrations = 整合
# The app menu's item that opens the Integrations pane.
settings-pane-integrations-menu = 整合…
# The pane of Machines (Environments).
settings-pane-environments = 環境
settings-pane-diagnostics = 診斷
settings-pane-shortcuts = 快速鍵
settings-pane-experimental = 實驗性功能
settings-pane-secrets = 機密資料

# The Repository pane that says which Linear and Kaneo issues belong to the repository.
settings-pane-issues = 議題
settings-pane-scripts = 指令碼
settings-pane-settings-file = 設定檔
settings-pane-actions = 動作
settings-pane-security = 安全性

# A theme's name. "Match System" follows the operating system's light or dark setting.
settings-theme-system = 跟隨系統
settings-theme-light = 淺色
settings-theme-dark = 深色

# A refusal, shown in a toast or under the row it is about.
settings-failure-locked = 此設定由管理者指定，無法在此變更。
settings-failure-invalid = 此設定不接受該值，已保留原值。
settings-failure-not-writable = 代理程式無法變更此設定。你可以在設定中修改。
settings-failure-config-changed = Ensemblr 儲存時，config.json 持續變動，未儲存任何內容。請再試一次。
# $variable is the name of an environment variable.
settings-failure-root-from-environment = { $variable } 已指定根資料夾，無法在此變更。
settings-failure-unknown-open-target = 找不到該應用程式。請重新整理清單，再選擇其他應用程式。
settings-failure-launch-failed = 應用程式未啟動。
# $status is the exit status number.
settings-failure-launch-exited = 應用程式未啟動，結束狀態碼為 { $status }。
settings-failure-preview-stale = 預覽後設定已有變更。請重新預覽合併結果。
# $count is the number of conflicts.
settings-failure-merge-conflicted = 合併有 { $count } 處衝突，兩個檔案均未變更。請手動解決衝突。
settings-failure-root-settings-staged = 專案的 settings.toml 有已暫存或衝突的變更，因此未還原。
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-failure-publish-failed = { $forge ->
    [github] GitHub 未建立儲存庫，未新增任何內容。
    [gitlab] GitLab 未建立儲存庫，未新增任何內容。
   *[other] 託管服務未建立儲存庫，未新增任何內容。
}

# Why a file wasn't written. $path is the file's path.
settings-write-permission-denied = Ensemblr 沒有寫入 { $path } 的權限。
settings-write-no-space = 磁碟空間已滿，未寫入 { $path }。
settings-write-read-only = { $path } 位於唯讀磁碟。
settings-write-other = Ensemblr 無法寫入 { $path }。請查看 Ensemblr 的記錄。

# Why a folder can't be the root.
settings-root-relative = 請使用完整路徑選擇資料夾。
settings-root-not-a-directory = 所選路徑指向檔案。請選擇資料夾。
settings-root-not-writable = Ensemblr 無法寫入該資料夾。
# $entries is the number of other items in the folder.
settings-root-unmanaged-content = 該資料夾已有 { $entries } 個其他項目。請選擇空白資料夾或 Ensemblr 曾使用的資料夾。
settings-root-forbidden = 該資料夾屬於其他應用程式，例如 Concierge。請選擇其他資料夾。

# A notice: why a new Project wasn't published to GitHub.
settings-notice-publish-gh-missing = 尚未安裝 gh，專案暫時留在此電腦。
settings-notice-publish-gh-signed-out = gh 尚未登入，專案暫時留在此電腦。
# A notice: why a new Project wasn't published to GitLab.
settings-notice-publish-glab-missing = 尚未安裝 glab，專案暫時留在此電腦。
settings-notice-publish-glab-signed-out = glab 尚未登入，專案暫時留在此電腦。
settings-notice-publish-owner-refused = 該擁有者無法新增儲存庫，專案暫時留在此電腦。
# $forge is github, gitlab or other: the forge of the owner the repository was created under.
settings-notice-publish-failed = { $forge ->
    [github] GitHub 拒絕建立儲存庫，專案暫時留在此電腦。
    [gitlab] 專案暫時留在此電腦：未能完成發佈到 GitLab。儲存庫可能已在那裡建立，請先檢查再重試。
   *[other] 託管服務拒絕建立儲存庫，專案暫時留在此電腦。
}
# A notice after the root moved. $count is the number of repositories in the new root's repos folder that aren't Projects yet.
settings-notice-unregistered-clones = 新根資料夾的 repos 中有 { $count } 個儲存庫尚未加入專案清單。請使用「開啟專案…」新增。
# Open repository's title.
settings-open-title = 開啟儲存庫
# The label above its address field.
settings-open-address = 儲存庫位址
# Its address field's placeholder. Say that owner/name, a group path, a host path or any git URL all work.
settings-open-filter = 搜尋儲存庫，或貼上位址
# The label above its list, which holds the repositories of every forge the user is signed in to.
settings-open-recent = 你的儲存庫
# What the list says while the forges answer.
settings-open-loading = 正在載入你的儲存庫…
# What the list says when nothing matches the address.
settings-open-no-results = 沒有符合的儲存庫。貼上位址即可複製。
# The pill of a project only the host's signed-in users see. Keep it short.
settings-gitlab-internal = 內部
# What the list says when the user isn't signed in to any forge. Calm, never an error: gh and glab are the tools.
settings-open-signed-out = 請用 gh 或 glab 登入以列出你的儲存庫。你仍可貼上位址來複製。
# Quick start: the label above the owner select, which lists the owners of every forge the user is signed in to.
settings-quick-start-owner = 擁有者
# Same as English.
settings-forge-mark = { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] Git
} · { $host }
# The owner select while a forge is asked for its owners. $forge is `github` or `gitlab`.
settings-quick-start-loading = { $forge ->
    [gitlab] 正在向 GitLab 查詢你的群組…
   *[github] 正在向 GitHub 取得你的帳號…
}
# The owner select's only choice when no forge is signed in.
settings-quick-start-this-computer = 僅限這台電腦
# Quick start's note under it. Neither forge is signed in; `gh` and `glab` are the commands.
settings-quick-start-local-only = 用 gh 或 glab 登入後，快速開始也能發布該專案。
# A GitLab namespace the user owns, among the owners. $path is the namespace.
settings-quick-start-gitlab-you = { $path }（你）
settings-command-open-repo-automations = 儲存庫自動化…

# A Settings page: what agents remember.
settings-pane-memory = 記憶
