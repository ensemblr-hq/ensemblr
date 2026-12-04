## The shell's words: the title band, History, the empty and error states (phase 7, Builder A).

# The product's name, beside its mark when nothing else is named.
# Same as English.
shell-product = Ensemblr
# What the breadcrumb calls a view that isn't one Workspace. Case: workspace.
shell-view-workspace = 工作區
# What the breadcrumb calls a view that isn't one Workspace. Case: board.
shell-view-board = 看板
# What the breadcrumb calls a view that isn't one Workspace. Case: history.
shell-view-history = 歷史記錄
# What the breadcrumb calls a view that isn't one Workspace. Case: linear.
# Same as English.
shell-view-linear = Linear
# What the breadcrumb calls a view that isn't one Workspace. Case: cutover.
shell-view-cutover = 核對
# What the breadcrumb calls a view that isn't one Workspace. Case: settings.
shell-view-settings = 設定
# What the breadcrumb calls a view that isn't one Workspace. Case: onboarding.
shell-view-onboarding = 初始設定
# A disabled command's tooltip: what it is, and why it can't run now.
shell-disabled = { $label }：{ $reason }
# The Linux title band's menu button.
shell-main-menu = 選單
# The welcome screen's line under the wordmark, with no Project yet.
shell-welcome-first = 讓多個程式設計代理程式並行作業，各自使用獨立的工作樹。
# The line with Projects but no Workspace shown.
shell-welcome-again = 從側邊欄選擇工作區，或新增其他專案。
# The failure's action: connect again now.
shell-retry = 重試
# The centre when the daemon can't be reached; the app keeps trying.
shell-unreachable = 無法連線至 Ensemblr 的背景服務程式。
# Unreachable next.
shell-unreachable-next = Ensemblr 會繼續重試。狀況未變時，會逐漸拉長重試間隔。
# The button that copies the path a refusal shows, and what it says once it has.
shell-copy-path = 複製路徑
# Path copied.
shell-path-copied = 已複製。
# Said once a command is copied.
shell-copied = 已複製
# The local history couldn't be opened: what the screen says.
shell-history-unreadable = Ensemblr 無法開啟本機歷史記錄。
# History unreadable next.
shell-history-unreadable-next = 資料庫檔案已損毀或無法讀取。「復原說明」會指出檔案位置。將此檔案移到別處後再重試，Ensemblr 就會建立空白的歷史記錄。儲存庫及其工作樹會維持原狀。
# Shows the database file in the file manager.
shell-recovery-help = 復原說明
# The disclosure over the log's last lines.
shell-details = 詳細資料
# Hide details.
shell-hide-details = 隱藏詳細資料
# The buttons beside Retry when the daemon left a log: open it, and copy what the screen says with the log's end, to paste in a report.
shell-open-log = 開啟記錄
# Copy diagnostics.
shell-copy-diagnostics = 複製診斷資料
# Diagnostics copied.
shell-diagnostics-copied = 已複製。
# The no-daemon screen as text: what it says, the log's path and end.
shell-diagnostics = 記錄：{ $display }
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-reason = 錯誤：{ $why }。請修正後重試。
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-forbidden-place-next = 結束 Ensemblr，將 { $dirs } 指向專用資料夾或取消設定，再重新開啟 Ensemblr。
# The words for why the daemon can't be reached; `tail`, the log's last lines, names the reason when the daemon stopped without one.
shell-down-places-next = 確認已設定 HOME，且 { $dirs } 為絕對路徑，然後結束並重新開啟 Ensemblr。
# The centre when the daemon speaks another protocol version.
shell-incompatible = 執行中的背景服務程式來自其他版本的 Ensemblr。
# Incompatible next.
shell-incompatible-next = 請在終端機執行此指令停止它，再重試。Ensemblr 會啟動版本相符的背景服務程式。
# The command that stops it. The app can't ask it to stop: it refuses this version's handshake.
# Same as English.
shell-stop-old-daemon = pkill -x ensemblr-daemon
# An archived Workspace's changes when it changed nothing.
shell-no-changes = 沒有變更
# The button that widens History back to every Project.
shell-every-project = 顯示所有專案
# History with nothing archived.
shell-nothing-archived = 尚無封存項目
# Nothing archived line.
shell-nothing-archived-line = 已封存的工作區會保留分支和工作成果。你可以在此還原。
shell-lock = 鎖定以防批次刪除
shell-unlock = 解除鎖定
shell-locked-no-tick = 已鎖定，不會被批次刪除。解除鎖定後即可選取。
# The box over History's rows, with none ticked.
shell-select-all = 全選
# The same box once some are ticked.
shell-selected = 已選取 { $count } 個
# The button that deletes the ticked Workspaces, after asking.
shell-delete-selected = 刪除 { $count } 個
# Its dialog's title, for more than one; one alone asks as its row's Delete does.
shell-delete-many-title = 要刪除 { $count } 個工作區嗎？
# Its body.
shell-delete-many-body = 這些工作區封存的工作成果、工作樹及其建立的分支都將永久刪除。

# The right panel's tab for the agents; keep it short.
shell-right-panel-tab-agents = 代理程式
# The right panel's tab for every file in the Workspace; keep it short.
shell-right-panel-tab-all-files = 所有檔案
# The right panel's tab for the changes; keep it short.
shell-right-panel-tab-changes = 變更
# The right panel's tab for the pull request's checks; keep it short.
shell-right-panel-tab-checks = 檢查
# The dock's tab that runs the setup script; keep it short.
shell-dock-tab-setup = 設定指令碼
# The dock's tab that runs the run script; keep it short.
shell-dock-tab-run = 執行
# The dock's tab for a terminal; keep it short.
shell-dock-tab-terminal = 終端機

# Why the daemon is down, in the no-daemon screen: it is the generic next step.
shell-down-log-says = 請查看記錄中的原因，修正後重試。
# The no-daemon screen's headline when the daemon stopped as it started.
shell-down-stopped = Ensemblr 的背景服務程式在啟動時停止。
# What to do when Ensemblr couldn't run the daemon at all.
shell-down-not-run = Ensemblr 無法執行背景服務程式。請確認已安裝，再重試。
# The no-daemon screen's headline when the daemon refused the folder it was given.
shell-down-forbidden-place = 背景服務程式無法使用此資料夾。此資料夾屬於其他 Ensemblr 發佈管道、Ensemblr 0.2 或 Concierge。
# The no-daemon screen's headline when something else sits where the daemon's socket goes.
shell-down-socket-occupied = 背景服務程式的通訊端位置已被其他項目占用。
# What to do when something else sits where the daemon's socket goes.
shell-down-socket-occupied-next = 請移動或刪除該項目後重試。
# The no-daemon screen's headline when the daemon couldn't listen on its socket.
shell-down-listen = 背景服務程式無法在其通訊端監聽。
# The no-daemon screen's headline when the daemon couldn't prepare one of its folders.
shell-down-directory = 背景服務程式無法準備其中一個資料夾。
# What to do when the daemon couldn't prepare one of its folders.
shell-down-directory-next = 請查看記錄中的資料夾和錯誤，修正後重試。
# The no-daemon screen's headline when the daemon couldn't start watching files.
shell-down-watch = 背景服務程式無法開始監看檔案。
# The no-daemon screen's headline when the daemon couldn't read an environment variable.
shell-down-environment = 背景服務程式無法讀取其中一個環境變數。
# What to do when the daemon couldn't read an environment variable.
shell-down-environment-next = 記錄中列出了該變數。請修正或取消設定，然後結束並重新開啟 Ensemblr。
# The no-daemon screen's headline when the daemon couldn't work out where to keep its files.
shell-down-places = 背景服務程式無法判斷要將檔案存放於何處。

# A Workspace with no changes against its Base branch, in the title band.
shell-changes-none = 尚無變更
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-files = { $files } 個檔案
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added = +{ $added } · { $files } 個檔案
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-removed = −{ $removed } · { $files } 個檔案
# A Workspace's changes against its Base branch: `+412 −38 · 9 files`, leaving out a side that is zero.
shell-changes-added-removed = +{ $added } −{ $removed } · { $files } 個檔案
# History's title line: how many Workspaces are archived.
shell-archived = { $count } 個已封存的工作區
# History's title line narrowed to one Project.
shell-archived-in = { $project } 有 { $count } 個已封存的工作區
