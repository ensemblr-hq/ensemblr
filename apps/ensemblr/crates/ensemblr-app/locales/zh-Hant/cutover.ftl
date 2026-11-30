## The one-time Release cutover review: moving from Ensemblr 0.2.

# Title of the cutover review.
cutover-title = 從 Ensemblr 0.2 移轉

# Closes the review.
cutover-close = 暫不處理

# Copies the review as a text report.
cutover-copy-report = 複製報告

# Button that runs the reviewed plan.
cutover-run = 套用

# Leaves a review with nothing left to run.
cutover-done = 完成

# Shown while the old installation is scanned.
cutover-scanning = 正在檢查現有安裝…

# Shown while the plan runs.
cutover-applying = 正在移轉已檢查的項目…

# Headline when the plan is ready.
cutover-ready = 可開始移轉

# Explains the ready plan.
cutover-ready-detail = 請先核對下方的計畫。如果有變更，請在套用前核對新計畫。

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 仍在執行

# Explains the blocked state.
cutover-blocked-detail = 請結束 Ensemblr 0.2 並停止其常駐程式，然後重新檢查。

# Headline when there is nothing to move.
cutover-empty = 沒有可移轉的項目

# Explains the empty state.
cutover-empty-detail = 你仍可套用此計畫，完成這個資料夾的核對。

# Headline when the scan failed.
cutover-failed = Ensemblr 未能完成核對

# Headline after the plan ran.
cutover-applied = 移轉完成

# Headline when everything was already moved.
cutover-repeated = 未接管新的專案、工作區或工作階段。

# Button that scans again.
cutover-try-again = 再次檢查

# Why a ready plan can't run yet, beside its button.
cutover-only-release = 只有正式發佈版可以執行移轉。

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = 正在等候 Ensemblr 的背景服務程式。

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

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = 已移轉 { $projects } 個專案、{ $workspaces } 個工作區及 { $sessions } 個可繼續的工作階段。

# A kind of data cutover doesn't move.
cutover-not-migrated-board = 看板欄位及排列順序
cutover-not-migrated-pins = 釘選的工作區
cutover-not-migrated-chat-tabs = 已開啟的聊天分頁及順序
cutover-not-migrated-ui-preferences = 視窗和介面偏好設定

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

cutover-root-title = 確認工作區資料夾

cutover-root-detail = 請確認 Ensemblr 0.2 使用的資料夾。若選擇其他資料夾，0.2 仍會使用原本的位置。

cutover-environment-root = 此資料夾由環境變數指定。

cutover-before-apply = 選擇「套用」後才會進行變更。Ensemblr 不會更動 0.2 的資料庫或工作區檔案。繼續前請結束 0.2 並停止其常駐程式。

cutover-linux-settings = 在 Linux 上，兩個版本的 Ensemblr 共用同一個設定檔。

cutover-confirm-root = 確認資料夾

cutover-change-root = 選擇其他資料夾

cutover-review-root = 變更資料夾

cutover-root-missing = Ensemblr 找不到此資料夾。請先還原資料夾，再確認。

cutover-root-changed = 套用期間此資料夾遭到取代。請重新確認資料夾並核對新計畫。

cutover-evidence = Ensemblr 未能檢查 0.2 安裝中的部分內容。請確認資料夾，查看可接管的內容。

cutover-review-again = 部分變更可能已生效。你可以安全地重新檢查並核對新計畫。

cutover-decline = 不再提示

cutover-decline-title = 不再提示進行此核對？

cutover-decline-detail = 你仍可在應用程式選單或指令選擇區選擇「從 Ensemblr 0.2 移轉…」來開啟它。

cutover-decline-confirm = 不再提示

cutover-cancel = 取消

cutover-settings = 設定

cutover-settings-shared = 現有設定已生效。

cutover-settings-run-later = 匯入的指令碼、指令和執行檔路徑之後可能會用於執行。請在套用前檢查這些值。

cutover-settings-imported = 將匯入的設定

cutover-settings-kept = 已設好的設定

cutover-settings-skipped = 將略過的設定

cutover-settings-managed = 由其他來源管理的設定。請在此版本中個別設定。

cutover-settings-invalid = 此版本無法使用這個值。

cutover-settings-conflict = 與使用中的設定衝突。

cutover-found-summary = { $projects } { $projects ->
        [one] 專案
       *[other] 專案
    } · { $workspaces } { $workspaces ->
        [one] 工作區
       *[other] 工作區
    } · { $sessions } { $sessions ->
        [one] 可繼續的工作階段
       *[other] 可繼續的工作階段
    }

cutover-outcome-summary = { $adopt } { $tense ->
        [applied] 項已移轉
       *[review] 項將移轉
    } · { $present } 項已存在 · { $skipped } 項保留在 0.2 · { $omitted } 項未移轉{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } 類其他資料未移轉，數量不明
       *[other] { " · " }{ $unknown } 類其他資料未移轉，數量不明
    }

cutover-settings-imported-done = 已匯入的設定

cutover-settings-skipped-done = 已略過的設定
