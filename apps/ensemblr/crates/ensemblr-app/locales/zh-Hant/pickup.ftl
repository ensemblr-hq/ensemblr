## Issue pickup in Repository → Scripts (ADR 0275): its rows, its Add and Edit dialog, the ready marker's menu and a run's record. Tracker names, branches, Workspace names, spans and file names stay as written.

# The section's title.
pickup-title = 議題自動接手
# What the section is for.
pickup-intro = 啟動代理程式處理已就緒的議題。
pickup-empty = 此專案不自動接手議題。
pickup-loading = 正在讀取自動接手設定…
# Button that opens the dialog for a new pickup.
pickup-add = 新增自動接手
pickup-edit = 編輯
# Menu item of a row.
pickup-remove = 移除…
# Menu item on a pickup the Workspace removes: puts the block back.
pickup-keep = 保留
# Button that opens the menu of statuses and labels.
pickup-choose = 選擇
# Tooltip of a row's ⋯ button.
pickup-more = 更多
# A refused write: somebody else changed settings.toml meanwhile.
pickup-file-changed = 檔案在讀取後有變動，未儲存任何內容。請重新修改。
pickup-file-unwritable = 未儲存任何內容。寫入會遺失 settings.toml 中的部分內容，請直接在檔案中修改。

# The card of teams and projects whose issues are picked up.
pickup-scope-title = 議題來源
pickup-scope-linear-teams = Linear 團隊
pickup-scope-linear-teams-hint = 也決定此處待處理欄顯示哪些 Linear 議題。
pickup-scope-linear-teams-all = 這些專案的所有團隊
pickup-scope-linear-projects = Linear 專案
pickup-scope-linear-projects-all = 這些團隊的所有專案
pickup-scope-kaneo-projects = Kaneo 專案
# A list of teams or projects with nothing in it. $tracker is Linear or Kaneo.
pickup-scope-none = 無：不自動接手 { $tracker } 議題
pickup-scope-add-team = 新增團隊
pickup-scope-add-linear-project = 新增 Linear 專案
pickup-scope-add-kaneo-project = 新增 Kaneo 專案
# Tooltip of a chip's × button. $name is the team or project.
pickup-scope-remove-tip = 移除 { $name }
# Under a list that the Workspace changes. $entries is the list on the base branch.
pickup-scope-merged = 基底分支上：{ $entries }
pickup-scope-merged-none = 基底分支上：無
# Under a list of the file that isn't used, because the user picked links for the tracker in Repository → Issues. $tracker is Linear or Kaneo.
pickup-scope-picked = 未使用：改用在「{ settings-pane-issues }」中為 { $tracker } 所做的選擇。
pickup-scope-from-app = 在「{ settings-pane-issues }」中選擇。
# Tooltip of a chip no connected account knows.
pickup-scope-unknown = 沒有已連線的帳號包含此項目。
pickup-scope-repository = 儲存庫

# Before the ready status or label of a row, which follows it.
pickup-row-marked = 帶有以下標記的議題
# $active is how many picked-up Sessions are at work, $limit how many are allowed.
pickup-row-at-work = { $active } / { $limit } 個正在處理
# $limit is the most Sessions at once, 1 to 10.
pickup-row-at-most = 同時最多 { $limit } 個
pickup-row-batched = 所有已就緒的議題共用一個工作階段
pickup-row-unbatched = 每個議題一個工作階段
# $ago is a span such as 4m. $started and $left are counts of issues.
pickup-row-latest = 最近一次在 { $ago } 前：啟動 { $started } 個，略過 { $left } 個
# $ago is a span such as 4m.
pickup-row-latest-none = 最近一次在 { $ago } 前：沒有已就緒的議題
pickup-row-latest-checked = 最近一次在 { $ago } 前：檢查了能否封存
pickup-row-changed = 狀態或提示詞在開啟後已變更。請檢查並重新開啟。
# Under a pickup that is off because what is picked under Repository → Issues is no longer what it was when the user turned it on.
pickup-row-links-changed = 在「{ settings-pane-issues }」中所做的選擇在開啟後已變更。請檢查並重新開啟。
pickup-repository-changed = 開啟時議題來自 { $approved }，現在來自 { $now }。如需使用，請重新開啟。
pickup-repository-gone = 開啟時議題來自 { $approved }，現在不讀取任何儲存庫。請重新開啟。
pickup-repository-new = 開啟時未讀取任何儲存庫，現在議題來自 { $now }。如需使用，請重新開啟。
pickup-row-not-merged = 尚未合併
# Over the keys the Workspace changes. $branch is the Workspace's branch.
pickup-row-after-merge = { $branch } 合併後：
# A pickup the Workspace removes. $branch is its branch.
pickup-row-removed = { $branch } 會移除此項目。合併前仍會執行。
# Tooltip of the switch of a pickup that isn't merged.
pickup-row-switch-not-merged = 請先合併：僅執行基底分支上的設定。

pickup-skip-linear = 不自動接手 Linear 議題：請至少指定一個團隊或專案。
pickup-skip-kaneo = 不自動接手 Kaneo 議題：請至少指定一個專案。
# $tracker is Linear or Kaneo. The pick made in Repository → Issues is damaged on that Machine.
pickup-skip-links-unreadable = 不自動接手 { $tracker } 議題：無法讀取在「{ settings-pane-issues }」中所做的選擇。
# $key is a Linear team's key.
pickup-skip-team-ambiguous = { $key } 在多個 Linear 組織中代表團隊，因此已略過。請從清單選擇正確的團隊。
# $key is a Kaneo project's key.
pickup-skip-project-ambiguous = { $key } 在多個 Kaneo 組織中代表專案，因此已略過。請從清單選擇正確的專案。
pickup-forge-unknown = 無法辨識此儲存庫的程式碼代管平台。如果只使用 Linear 或 Kaneo，請設定 git.forge = "none"。
pickup-skip-unknown-link = 已連接的 { $tracker } 帳戶中沒有 { $name }，因此不會從中接手議題。
pickup-skip-unknown-marker = 沒有名為 { $marker } 的標籤或未關閉狀態（{ $trackers }），因此沒有就緒的議題。

pickup-form-add-title = 新增議題自動接手
# $name is the pickup.
pickup-form-edit-title = 編輯 { $name }
pickup-form-name = 名稱
pickup-form-status = 就緒狀態
pickup-form-label = 就緒標籤
pickup-form-status-or-label = 就緒狀態或標籤
pickup-form-prompt = 提示詞
pickup-form-prompt-hint = 議題連結會加在其後。
# Field label: how often it looks for issues.
pickup-form-every = 執行間隔
# Field label: the most Sessions at once.
pickup-form-at-most = 最多
# After the At most field.
pickup-form-at-most-unit = 個議題同時處理
pickup-form-at-most-unit-batched = 個工作階段同時執行
pickup-form-batch = 合併處理已就緒的議題
pickup-form-batch-help = 由一個工作階段處理所有已就緒的議題，每次最多 { $count } 個。
# $workspace is the Workspace whose settings.toml is written.
pickup-form-saved-in = 儲存到 { $workspace }。待該分支合併後才會生效。
pickup-form-turns-off = 合併後會關閉，直到你重新開啟。
pickup-form-stale = 開啟此對話框後，檔案已變更。請關閉後重新開啟。
pickup-form-add = 新增
pickup-form-save = 儲存
pickup-form-saving = 正在儲存…

pickup-problem-name = 請使用字母、數字和連字號，最多 64 個字元。
pickup-problem-name-taken = 其他自動化已使用此名稱。
pickup-problem-marker = 請輸入狀態或標籤。
pickup-problem-prompt = 請輸入提示詞。
pickup-problem-goal = 提示詞不能是 /goal 指令。只有你能設定目標。
pickup-problem-every = 請輸入整數並附上 s、m 或 h，例如 15m。
pickup-problem-every-short = 最短間隔為 1m。
pickup-problem-at-most = 請輸入 1 到 10 之間的數字。

# A group of the ready marker's menu. $forge is GitHub or GitLab.
pickup-choices-labels = { $forge } 標籤
pickup-choices-reading = 正在讀取狀態…
pickup-choices-reading-labels = 正在讀取標籤…
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-choices-failed = 目前無法讀取 { $tracker }。仍可手動輸入名稱。
pickup-choices-no-team = 請先指定團隊。
pickup-choices-no-project = 請先指定專案。
# $tracker is Linear or Kaneo. Every link was removed under Repository → Issues, which counts instead of the file.
pickup-choices-none-picked = 不自動接手 { $tracker } 議題：在「{ settings-pane-issues }」中未選擇任何內容。
pickup-choices-no-status = { $tracker } 中沒有此名稱的未關閉狀態。
pickup-choices-no-label = { $tracker } 中沒有此名稱的標籤。
# $teams is a list of team or project keys.
pickup-choices-partly = 並非所有團隊都有：{ $teams } 中缺少此項目。
pickup-choices-partly-projects = 並非所有專案都有：{ $projects } 中缺少。

pickup-remove-title = 要移除 { $name } 嗎？
# $workspace is the Workspace whose settings.toml is written.
pickup-remove-body = 將從 { $workspace } 的 settings.toml 移除。待該分支合併前，自動接手仍會執行。
pickup-remove-body-unmerged = 將從 { $workspace } 的 settings.toml 移除。
pickup-remove-ok = 移除

pickup-run-show = 檢視執行
# $name is the pickup.
pickup-run-title = { $name } 的最近一次執行
pickup-run-started = 已啟動
pickup-run-left-out = 已略過
# A reason issues were left out; their identifiers follow it.
pickup-run-taken = 已有工作區
pickup-run-over-limit = 超過上限
# $reason says why.
pickup-run-not-created = 未建立其工作區：{ $reason }
pickup-run-interrupted = 啟動前已停止
# After the first identifiers of a long list.
pickup-run-more = 以及另外 { $count } 個
pickup-run-more-left-out = { $count ->
       *[other] 另有 { $count } 個議題被略過。
    }
pickup-run-none-ready = 沒有已就緒的議題。
pickup-run-archive-check = 已檢查完成的工作區能否封存。新議題等到下一個間隔。
pickup-run-looking = 正在尋找已就緒的議題…
# After an issue whose agent never started. $reason says why.
pickup-run-not-started = 其代理程式未啟動：{ $reason }
pickup-run-starting = 正在啟動其代理程式…
# Where an issue's Workspace name would be once it is gone.
pickup-run-gone = 工作區已移除
pickup-run-archived = { $workspace }（已封存）
pickup-run-not-connected = 尚未在該處登入 { $tracker }。
pickup-run-truncated = { $tracker } 的議題數量超過單次執行的讀取上限。
# $tracker is Linear, Kaneo, GitHub or GitLab.
pickup-run-unread = 無法讀取 { $tracker }。
# $tool is gh or glab.
pickup-run-unread-missing = 無法讀取 { $tracker }：尚未安裝 { $tool }。
pickup-run-unread-signed-out = 無法讀取 { $tracker }：{ $tool } 尚未登入。
pickup-run-unread-limited = 無法讀取 { $tracker }：正在限制請求。