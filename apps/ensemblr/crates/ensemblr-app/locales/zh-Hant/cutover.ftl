## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = 從 Ensemblr 0.2 移轉

# Closes the review.
cutover-close = 關閉

# Copies the review as a text report.
cutover-copy-report = 複製報告

# Button that runs the reviewed plan.
cutover-run = 執行移轉

# Leaves a review with nothing left to run.
cutover-done = 完成

# Shown while the old installation is scanned.
cutover-scanning = 正在檢查現有安裝…

# Shown while the plan runs.
cutover-applying = 正在移轉已檢查的項目…

# Headline when the plan is ready.
cutover-ready = 可開始移轉

# Explains the ready plan.
cutover-ready-detail = 請檢查下方每個項目。選擇執行移轉會照此計畫進行。若來源有變更，Ensemblr 會在寫入前停止。

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = 請先結束 Ensemblr 0.2。

# Explains the blocked state.
cutover-blocked-detail = 舊版應用程式和背景服務程式都停止後，Ensemblr 會再次檢查。

# Headline when there is nothing to move.
cutover-empty = 沒有可移轉的項目

# Explains the empty state.
cutover-empty-detail = Ensemblr 0.2 的資料夾中找不到專案、工作區或可繼續的工作階段。

# Headline when the scan failed.
cutover-failed = Ensemblr 無法檢查現有安裝。

# Headline after the plan ran.
cutover-applied = 移轉完成

# Headline when everything was already moved.
cutover-repeated = 所有項目都已就緒

# Button that scans again.
cutover-try-again = 再次檢查

# Why a ready plan can't run yet, beside its button.
cutover-only-release = 只有正式發佈版可以執行移轉。

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = 正在等候 Ensemblr 的背景服務程式。

# How to go back to Ensemblr 0.2 after cutover.
cutover-rollback = Ensemblr 0.2 的檔案仍在原處。若要切換回去，請結束此版本並重新開啟 0.2。

# The place items move from; a product name.
# Same as English.
cutover-source = Ensemblr 0.2

# The place items move to: this Release build; a channel name.
cutover-destination = 正式發佈版

# Summary row label.
cutover-projects = 專案

# Summary row label.
cutover-workspaces = 工作區

# Summary row label.
cutover-sessions = 可繼續的工作階段

# Summary row label: items left behind.
cutover-skipped = 保留在 Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = 未移轉

# A row's verdict before a run: the item will be moved.
cutover-adopt = 將移轉

# A row's verdict once cutover ran.
cutover-adopted = 已移轉

# A row's verdict: the item is already here.
cutover-already-present = 已存在

# The summary's labels, read after their number: "3 will move".
cutover-already-present-count = 項已存在

cutover-skipped-count = 項保留在 0.2

# The summary's two rows: what the scan found, and what happens to it.
cutover-found = 已找到

cutover-outcome = 結果

cutover-not-migrated-count = 項未移轉

# The summary's label for moved items, after a run: "3 moved".
cutover-adopt-count-moved = 項已移轉

# The summary's label for items that will move, before a run: "3 will move".
cutover-adopt-count-will = 項將移轉

# The noun after a number of Projects in the summary; singular.
cutover-project-one = 專案

# The noun after a number of Projects in the summary; plural.
cutover-project-other = 專案

# The noun after a number of Workspaces in the summary; singular.
cutover-workspace-one = 工作區

# The noun after a number of Workspaces in the summary; plural.
cutover-workspace-other = 工作區

# The noun after a number of resumable Sessions in the summary; singular.
cutover-session-one = 可繼續的工作階段

# The noun after a number of resumable Sessions in the summary; plural.
cutover-session-other = 可繼續的工作階段

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = 已移轉 { $projects } 個專案、{ $workspaces } 個工作區及 { $sessions } 個可繼續的工作階段。

# A kind of data cutover doesn't move.
cutover-not-migrated-board = 看板欄位及排列順序
cutover-not-migrated-pins = 釘選的工作區
cutover-not-migrated-chat-tabs = 已開啟的聊天分頁及順序
cutover-not-migrated-ui-preferences = 視窗和介面偏好設定

# One kind of data not moved, whose count Ensemblr 0.2 never kept; singular. Shown after a number of kinds.
cutover-not-counted-one = 類其他資料未移轉，數量不明

# The same, plural.
cutover-not-counted-other = 類其他資料未移轉，數量不明

# A row's count when Ensemblr 0.2 kept none.
cutover-observed-unknown = Ensemblr 0.2 未記錄數量

# A row's count in Ensemblr 0.2. { $count } is a number.
cutover-observed-count = 在 Ensemblr 0.2 中找到 { $count } 個

# Why an item is left in Ensemblr 0.2.
cutover-skip-unsafe-path = 路徑不安全
cutover-skip-missing = 路徑已不存在
cutover-skip-not-directory = 應為資料夾
cutover-skip-not-repository = 找不到支援的 Git 儲存庫
cutover-skip-broken-worktree = Git 工作樹已損毀
cutover-skip-branch-collision = 分支已由另一個工作區使用
cutover-skip-session-collision = 工作階段已屬於另一個工作區
cutover-skip-malformed-config = 無法安全讀取設定

# A Harness's name; product names, keep as is.
# Same as English.
cutover-harness-claude-code = Claude Code
# Same as English.
cutover-harness-codex = Codex
# Same as English.
cutover-harness-pi = Pi
cutover-harness-fake = 測試代理程式

# A skipped item 0.2's files don't name.
cutover-unreadable-item = 無法讀取的項目
