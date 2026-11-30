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
cutover-applying = 正在新增…

# Headline when the plan is ready.
cutover-ready = 可以新增

# Explains the ready plan.
cutover-ready-detail = 請先核對下方的計畫。如果有變更，請在套用前核對新計畫。

# Headline when Ensemblr 0.2 still runs.
cutover-blocked = Ensemblr 0.2 仍在執行

# Explains the blocked state.
cutover-blocked-detail = 請結束 Ensemblr 0.2，再重新檢查。

# Headline when there is nothing to move.
cutover-empty = 沒有可新增的項目

# Explains the empty state.
cutover-empty-detail = 你仍可套用此計畫，完成這個資料夾的核對。

# Headline when the scan failed.
cutover-failed = Ensemblr 未能完成核對

# Headline after the plan ran.
cutover-applied = 核對完成

# Headline when everything was already moved.
cutover-repeated = 未接管新的專案、工作區或工作階段。

# Button that scans again.
cutover-try-again = 再次檢查

# Why a ready plan can't run yet, beside its button.
cutover-only-release = 只有已安裝的 Ensemblr 才能執行此操作。

# Why the plan can't run: the daemon isn't connected yet, beside its button.
cutover-not-connected = 正在等候 Ensemblr 的背景服務程式。

# Summary row label.
cutover-projects = 專案

# Summary row label.
cutover-workspaces = 工作區

# Summary row label.
cutover-sessions = 可繼續的工作階段

# Summary row label: items left behind.
cutover-skipped = 保留在 Ensemblr 0.2

# Summary row label: kinds of data that are not moved.
cutover-not-migrated = 不沿用

# A row's verdict before a run: the item will be moved.
cutover-adopt = 將新增

# A row's verdict once cutover ran.
cutover-adopted = 已新增

# A row's verdict: the item is already here.
cutover-already-present = 已存在

# The result after a run. Each count is followed by its noun in its number.
cutover-applied-summary = 已新增 { $projects } 個專案、{ $workspaces } 個工作區及 { $sessions } 個可繼續的工作階段。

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

# Heading for confirming the suggested root folder.
cutover-root-title = 確認根資料夾

# Why the folder needs confirmation.
cutover-root-detail = 請確認 Ensemblr 0.2 使用的資料夾。若選擇其他資料夾，0.2 仍會使用原本的位置。

# Explains why the folder picker is unavailable.
cutover-environment-root = 此資料夾由環境變數指定。

# What Apply changes and what to close before continuing.
cutover-before-apply = 選擇「套用」後才會進行變更。Ensemblr 不會更動 0.2 的資料庫或工作區檔案。繼續前請結束 Ensemblr 0.2。

# Explains which root Ensemblr uses after Apply.
cutover-root-after-apply = 套用計畫後，即使沒有內容可匯入，Ensemblr 也會將此資料夾用作根資料夾。
cutover-fixed-root-recovery = Ensemblr 無法使用此根資料夾。請變更指定該資料夾的環境變數，再重新啟動 Ensemblr 及其常駐程式。

# Confirms the proposed folder and checks it.
cutover-confirm-root = 確認資料夾

# Opens the folder picker.
cutover-change-root = 選擇其他資料夾

# Returns to the root selection step.
cutover-review-root = 變更資料夾

# The proposed folder does not exist.
cutover-root-missing = Ensemblr 找不到此資料夾。請先還原資料夾，再確認。

# The confirmed folder was replaced during Apply.
cutover-root-changed = 套用期間此資料夾遭到取代。

# Some evidence about the old installation could not be read.
cutover-evidence = Ensemblr 未能檢查 0.2 安裝中的部分內容。請確認資料夾，查看可接管的內容。

# Recovery when some of the requested changes may already be in place.
cutover-review-again = 部分變更可能已生效。你可以安全地重新檢查並核對新計畫。
cutover-root-interrupted = 部分變更可能已經生效。請確認資料夾並檢查新計畫。繼續之前，請結束 Ensemblr 0.2。0.2 的資料庫和工作區檔案會保持原樣。

# Opens the confirmation for turning off future offers.
cutover-decline = 不再提示

# Heading of the permanent decline confirmation.
cutover-decline-title = 不再提示進行此核對？

# Explains how to open the review manually after declining.
cutover-decline-detail = 你仍可在應用程式選單或指令面板選擇「從 Ensemblr 0.2 移轉…」來開啟它。

# Turns off future offers.
cutover-decline-confirm = 不再提示

# Closes the permanent decline confirmation.
cutover-cancel = 取消

# Heading of the settings section.
cutover-settings = 設定

# The same settings file is already in use.
cutover-settings-shared = 兩個版本使用同一份設定檔。現有設定已生效。
cutover-settings-source = Ensemblr 0.2 的設定檔
cutover-settings-destination = 此版本的設定檔

# Explains why imported executable settings need review.
cutover-settings-run-later = 匯入的指令碼、指令和執行檔路徑之後可能會用於執行。請在套用前檢查這些值。

# Heading for settings that will be imported.
cutover-settings-imported = 將匯入的設定

# Heading for settings already set in the destination.
cutover-settings-kept = 已設好的設定

# Heading for settings the plan will skip.
cutover-settings-skipped = 將略過的設定

# A managed setting needs separate setup.
cutover-settings-managed = 由其他來源管理的設定。請在此版本中個別設定。

# This version cannot use the value.
cutover-settings-invalid = 此版本無法使用這個值。

# An existing setting conflicts with the proposed value.
cutover-settings-conflict = 與使用中的設定衝突。

# Counts of Projects, Workspaces and resumable Sessions found.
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

# Counts by outcome before or after Apply.
cutover-outcome-summary = { $adopt } { $tense ->
        [applied] 項已新增
       *[review] 項將新增
    } · { $present } 項已存在 · { $skipped } 項保留在 0.2 · { $omitted } 項不沿用{ $unknown ->
        [0] { "" }
        [one] { " · " }{ $unknown } 類其他資料不沿用，數量不明
       *[other] { " · " }{ $unknown } 類其他資料不沿用，數量不明
    }

# Heading for settings imported by Apply.
cutover-settings-imported-done = 已匯入的設定

# Heading for settings skipped by Apply.
cutover-settings-skipped-done = 已略過的設定
