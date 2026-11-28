## Builder A's words (phase 11): the Plan and AFK toggles and their tooltips, the review bar, the Plan card, and the compute queue's panel.

# The Plan Mode toggle.
agent-modes-plan = 計畫模式
# The AFK toggle.
agent-modes-afk = 離開模式
# What Plan Mode does, in the toggle's tooltip (Ensemblr 0.2 ADR 0060: name the behaviour).
agent-modes-plan-does = 讀取資料並擬定計畫。你核准後才會寫入。
# What AFK does.
agent-modes-afk-does = 自動作業，不會詢問你。會開啟拉取請求，但不會合併。
# The review bar while a plan waits.
agent-modes-plan-ready-titled = 計畫等待審查 · { $title }
# Why the draft can't be sent while a plan waits, and what happens to it.
agent-modes-locked = 須先作出決定才能傳送。選擇核准時會一併送出你輸入的內容。
# The review bar while the user refines the plan.
agent-modes-refining = 正在修訂計畫，請傳送你希望調整的內容
# Opens the plan.
agent-modes-open-plan = 開啟計畫
# Open plan's tooltip.
agent-modes-open-plan-does = 顯示完整計畫
# Approves the plan.
agent-modes-approve = 核准
# Approve's tooltip.
agent-modes-approve-does = 關閉計畫模式，由代理程式實作計畫
# Asks for changes.
agent-modes-refine = 修訂
# Refine's tooltip.
agent-modes-refine-does = 寫下要調整的內容，代理程式會修訂整份計畫
# Hands the plan to a new chat.
agent-modes-hand-off = 交接
# Hand off's tooltip.
agent-modes-hand-off-does = 在這個工作區開啟新聊天來實作計畫
# Hand off on this chat's model.
agent-modes-same-model = 相同模型
# The Plan card's revision.
agent-modes-revision = 第 { $revision } 版
# Under a cut plan.
agent-modes-show-more = 顯示更多
# Under an opened plan.
agent-modes-show-less = 顯示較少
# The timeline's line for a decision on the plan. Case: approved.
agent-modes-decided-approved = 你已核准計畫
# The timeline's line for a decision on the plan. Case: refining.
agent-modes-decided-refining = 你已要求修訂計畫
# The timeline's line for a decision on the plan. Case: handed-off.
agent-modes-decided-handed-off = 你已將計畫交接給新的聊天
# The timeline's line for a decision on the plan. Case: dismissed.
agent-modes-decided-dismissed = 已關閉計畫模式，這份計畫已擱置
# The compute queue's panel.
agent-modes-queue = 運算佇列
# The panel's count badge, as the screen reader says it.
agent-modes-jobs = { $count } 項作業
# A job that waits for a slot.
agent-modes-queued = 佇列第 { $position } 項
# Runs a queued job now, past the slots.
agent-modes-start-now = 立即開始
# Cancels a job.
agent-modes-cancel = 取消
# Opens a job's log.
agent-modes-open-log = 開啟記錄
# A job's Workspace, `place`, on the Machine `machine` whose queue it is in, while the app has several Environments.
# Same as English.
agent-modes-on-machine = { $place } · { $machine }
# Show Compute Queue with nothing in it.
agent-modes-queue-empty = 運算佇列目前沒有作業。
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-workspace = 檔案位於工作區中的 { $path }。
# Where a file the app can't open yet is: `path` in the Workspace `place`.
agent-modes-file-at-in-place = 檔案位於 { $place } 中的 { $path }。

# A mode toggle's tooltip while the mode is on: its name, then what it does.
agent-modes-toggle-tip-on = { $name }：已開啟。{ $does }
# A mode toggle's tooltip while the mode is off: its name, then what it does.
agent-modes-toggle-tip-off = { $name }：已關閉。{ $does }

# The review bar while a plan waits and has no title.
agent-modes-plan-ready-untitled = 計畫等待審查

# A job that runs, with the time it has run as hours:minutes:seconds or minutes:seconds.
agent-modes-running = 已執行 { $time }
