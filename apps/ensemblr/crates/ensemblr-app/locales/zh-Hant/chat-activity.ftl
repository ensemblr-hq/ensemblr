## The activity strip above the composer: the goal, the background work and the two popovers they open.

# The background trigger when the Harness lost contact and its tasks are unknown.
chat-activity-status-unknown = 狀態不明

# Why the trigger says [`STATUS_UNKNOWN`].
chat-activity-stale-tip = Ensemblr 已失去與代理程式執行工具的連線。目前顯示最後回報的狀態，下次回報時會更新。

# The lost-contact banner over the popover's list.
chat-activity-stale-banner = 以下是最後回報的狀態。Ensemblr 已失去與代理程式執行工具的連線，下次回報時會更新。

# The lost-contact banner at one line; [`STALE_BANNER`] is its tooltip.
chat-activity-stale-banner-short = 最後回報的狀態。已失去與代理程式執行工具的連線。

# The goal trigger's tooltip.
chat-activity-goal-tip = 顯示目標

# The goal trigger's tooltip while the status is the last one reported.
chat-activity-goal-stale-tip = 顯示目標。連線中斷後，代理程式執行工具尚未確認這個狀態。

# The goal popover's title.
chat-activity-goal = 目標
# The trigger's line while a goal is set. $objective is the goal, on one line.
chat-activity-goal-line = 目標：{ $objective }

# The background popover's title.
chat-activity-background = 背景工作
# The trigger's line while background work runs. $count is how many.
chat-activity-background-count = 背景工作 · { $count } 項

# The background trigger's label when nothing runs but its popover is still open for the last output.
chat-activity-none-running = 無執行中的工作

# The goal trigger's label where no goal shows: the Harness may or may not have one, so it names no state.
chat-activity-goal-trigger = 目標

# The popover when no task runs and none is on show.
chat-activity-no-tasks = 目前沒有背景工作。

# The detail of a sub-agent: where its work is. A Claude Code Subagent has no chat of its own; its messages sit in this conversation under the call that launched it.
chat-activity-subagent-output = 可在此對話中查看它的工作，內容顯示在啟動它的呼叫下方。

# The detail of a sub-agent beside its Show in conversation button, which already says where.
chat-activity-subagent-output-shown = 它的工作顯示在啟動它的呼叫下方。

# Scrolls the conversation to the call that launched a sub-agent.
chat-activity-show-in-conversation = 在對話中顯示

# [`SHOW_IN_CONVERSATION`]'s tooltip.
chat-activity-show-in-conversation-tip = 關閉此面板，並捲動到啟動子代理程式的呼叫

# The expanded output's collapser.
chat-activity-show-fewer-lines = 顯示較少行

# What a goal status means, for its tooltip. Case: GoalStatus::Active
chat-activity-goal-status-tip-the-harness-works-toward = 代理程式執行工具正在處理這個目標。

# What a goal status means, for its tooltip. Case: GoalStatus::Paused
chat-activity-goal-status-tip-the-goal-is-paused = 目標已暫停。選擇繼續即可接著處理。

# What a goal status means, for its tooltip. Case: GoalStatus::Blocked
chat-activity-goal-status-tip-the-harness-can-t = 代理程式執行工具目前無法繼續處理目標。

# What a goal status means, for its tooltip. Case: GoalStatus::UsageLimited
chat-activity-goal-status-tip-the-goal-stopped-on = 已達代理程式執行工具的用量上限，目標已停止。

# What a goal status means, for its tooltip. Case: GoalStatus::BudgetLimited
chat-activity-goal-status-tip-the-goal-stopped-on-2 = 已達詞元用量上限，目標已停止。

# What a goal status means, for its tooltip. Case: GoalStatus::Complete
chat-activity-goal-status-tip-the-harness-reports-the = 代理程式執行工具回報目標已達成。

# What a goal status means, for its tooltip. Case: GoalStatus::Other(_)
chat-activity-goal-status-tip-the-status-the-harness = 代理程式執行工具回報的狀態。

# The goal's labels in its popover.
chat-activity-objective = 目標內容

# The status row's label.
chat-activity-status = 狀態

# The usage row's label.
chat-activity-usage = 用量

# The last reason's label.
chat-activity-last-reason = 上次的原因

# The goal's actions.
chat-activity-edit = 編輯

# Clear the goal.
chat-activity-clear = 清除

# Pause the goal.
chat-activity-pause = 暫停

# Resume the goal.
chat-activity-resume = 繼續

# Open the editor with no goal set.
chat-activity-set-goal = 設定目標

# The Edit button's tooltip.
chat-activity-edit-tip = 變更目標內容

# The Clear button's tooltip.
chat-activity-clear-tip = 移除目標。代理程式執行工具會停止處理。

# The Pause button's tooltip.
chat-activity-pause-tip = 暫停處理目標，直到你選擇繼續

# The Resume button's tooltip.
chat-activity-resume-tip = 繼續處理目標

# Why a goal action is off: the Harness has no goal of its own.
chat-activity-no-goal-support = 無法在此修改這個代理程式執行工具的目標。

# Why a goal action is off: a change is on its way.
chat-activity-goal-pending = 正在傳送目標變更。

# The goal popover with no goal.
chat-activity-no-goal = 未設定目標

# The goal popover on a Harness that never reports a goal.
chat-activity-no-goal-unknown = Ensemblr 無法判斷是否已設定目標。你可以清除此聊天中已設定的目標。

# The label of Clear where the goal can't be seen: it names what it clears.
chat-activity-clear-goal = 清除目標

# Clear's tooltip where the goal can't be seen: it still sends the clear.
chat-activity-clear-unknown-tip = Ensemblr 無法判斷是否已設定目標。仍可傳送清除要求。

# The Set goal button's tooltip.
chat-activity-set-goal-tip = 為代理程式設定要達成的目標

# The editor's title over a goal that exists.
chat-activity-edit-title = 編輯目標

# The Save button's tooltip.
chat-activity-save-tip = 將這些內容設為目標

# The goal editor.
chat-activity-editor-objective-placeholder = 代理程式要達成什麼目標？

# The budget field's label.
chat-activity-budget = 詞元用量上限

# The budget field's placeholder.
chat-activity-budget-placeholder = 無上限

# The budget field's unit, after its digits.
chat-activity-tokens-unit = 詞元

# Save the goal.
chat-activity-save = 儲存目標

# Back out of the editor.
chat-activity-cancel = 取消

# The empty-objective message.
chat-activity-objective-required = 請輸入目標內容。

# The not-a-number message.
chat-activity-budget-invalid = 請以整數輸入詞元數量，或留空。

# A task's state, as a word. Case: BackgroundStatus::Running
chat-activity-state-running = 執行中

# A task's state, as a word. Case: BackgroundStatus::Paused
chat-activity-state-paused = 已暫停

# A task's state, as a word. Case: BackgroundStatus::Stopping
chat-activity-state-stopping = 正在停止…

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Running
chat-activity-state-stale-last-seen-running = 上次狀態：執行中

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Paused
chat-activity-state-stale-last-seen-paused = 上次狀態：已暫停

# A task's state after contact was lost: what it was last seen doing. Case: BackgroundStatus::Stopping
chat-activity-state-stale-last-seen-stopping = 上次狀態：正在停止

# No output has arrived.
chat-activity-no-output = 尚無輸出。

# The task has no output to read.
chat-activity-no-output-kind = 這類任務沒有可顯示的輸出。

# The tail is loading for the first time.
chat-activity-loading-output = 正在讀取輸出…

# The Harness can't read output.
chat-activity-no-read = 此代理程式執行工具無法顯示任務輸出。

# Nothing is selected.
chat-activity-select-a-task = 選取任務即可查看輸出。

# Opens a task's output tail.
chat-activity-show-output = 顯示輸出

# The Copy button.
chat-activity-copy = 複製

# The Copy button's tooltip.
chat-activity-copy-tip = 複製目前顯示的輸出

# The Copy button while earlier output was discarded: it copies the retained tail only.
chat-activity-copy-tail = 複製最後一段

# Why Copy is off.
chat-activity-copy-off = 目前沒有可複製的輸出。

# Why a stop or a goal change is off: Ensemblr lost contact with the Harness.
chat-activity-stale-off = 已失去與代理程式執行工具的連線。恢復連線後才可傳送。

# The footer's short reason while contact is lost: Stop is off.
chat-activity-stale-stop-note = 恢復與代理程式執行工具的連線後才可停止

# Why Stop is off: the task already ended.
chat-activity-task-ended = 這項任務已結束。

# The Stop button.
chat-activity-stop = 停止

# The Stop button, while the stop is on its way.
chat-activity-stopping = 正在停止…

# Why Stop is off: the Harness stops no single task.
chat-activity-no-stop-support = 此代理程式執行工具無法個別停止任務。

# Why Stop is off: the task has no stop of its own.
chat-activity-no-stop-task = 這項任務無法單獨停止。工作完成或工作階段結束時就會停止。

# Why Stop is off: a sub-agent ends with its turn.
chat-activity-no-stop-subagent = 子代理程式無法單獨停止。它會在這輪結束時停止。

# Why Stop is off: it already runs.
chat-activity-stop-pending = 正在傳送停止要求。

# The Harness declined the stop.
chat-activity-stop-refused = 代理程式執行工具拒絕停止這項任務。

# The stop's reply never came.
chat-activity-stop-unknown = 已送出停止要求，下次更新時才會知道結果。

# A running task's name in a counted list; the trigger joins these with a dot. $count is how many.
chat-activity-count-running = { $count } 項執行中
chat-activity-count-stopping = { $count } 項正在停止
chat-activity-count-paused = { $count } 項已暫停
# The background trigger's label after contact was lost. $what is what the strip last counted.
chat-activity-last-seen = 上次狀態：{ $what }
# The compact goal trigger's tooltip. $status is the goal's status, $objective its objective.
chat-activity-goal-compact-tip = 顯示目標。{ $status }：{ $objective }
# The compact background trigger's label. $count is how many tasks.
chat-activity-tasks = { $count } 項任務
# The background trigger's tooltip when nothing runs.
chat-activity-background-tip-none = 顯示最近的背景工作
# The background trigger's tooltip. $count is how many tasks.
chat-activity-background-tip = 顯示 { $count } 項背景任務
# The accessible name of the Stop button of a task. $name is the task.
chat-activity-stop-name = 停止 { $name }
# A long command output's expander. $count is how many lines it adds.
chat-activity-show-more-lines = 再顯示 { $count } 行
# A goal's status as the Harness reports it.
chat-activity-goal-active = 進行中
chat-activity-goal-paused = 已暫停
chat-activity-goal-blocked = 受阻
chat-activity-goal-usage-limited = 已達用量限制
chat-activity-goal-budget-limited = 已達詞元上限
chat-activity-goal-complete = 已完成
# Usage of a goal: Claude's iterations.
chat-activity-iterations = { $count } 次迭代
# Usage of a goal: Codex's tokens. $used is a compact count such as 1.2k.
chat-activity-tokens = { $used } 個詞元
# Usage of a goal: tokens against the budget. $used and $budget are compact counts.
chat-activity-tokens-of = 已使用 { $used } 個詞元，上限為 { $budget } 個
# A count in thousands. $number is such as 1.2 or 10; keep the suffix short.
# Same as English.
chat-activity-compact-thousands = { $number }k
# A count in millions. $number is such as 3.4; keep the suffix short.
# Same as English.
chat-activity-compact-millions = { $number }M
# A duration of whole seconds; keep it short.
chat-activity-elapsed-seconds = { $seconds } 秒
# A duration of whole minutes; keep it short.
chat-activity-elapsed-minutes = { $minutes } 分
# A duration of whole hours; keep it short.
chat-activity-elapsed-hours = { $hours } 小時
# A duration of hours and minutes; keep it short.
chat-activity-elapsed-hours-minutes = { $hours } 小時 { $minutes } 分
# A kind of background work, as a word.
chat-activity-kind-subagent = 子代理程式
# Same as English.
chat-activity-kind-shell = Shell
chat-activity-kind-monitor = 監看
chat-activity-kind-workflow = 工作流程
chat-activity-kind-mcp-task = MCP 任務
# The tool a task ran last. $tool is the tool's name.
chat-activity-last-tool = 上次使用的工具：{ $tool }
# The note that a task's output tail was cut. $shown and $total are sizes such as 8 KB.
chat-activity-cut = 共 { $total }，顯示最後 { $shown }。
# The same note when the harness didn't say how much output there was.
chat-activity-cut-unknown = 僅顯示輸出的結尾。
# A size in bytes.
# Same as English.
chat-activity-bytes = { $count } B
# A size in kilobytes. $number is such as 8 or 2.4.
# Same as English.
chat-activity-kilobytes = { $number } KB
# A size in megabytes. $number is such as 2.4.
# Same as English.
chat-activity-megabytes = { $number } MB
# The Copy button's tooltip while earlier output was discarded. $kept is the note on the cut, such as "Showing the last 8 KB of 3 MB".
chat-activity-copy-tail-tip = 複製目前顯示的輸出。{ $kept }，更早的輸出已清除。
# A stale row's age: how long ago the task started. $elapsed is such as 4m.
chat-activity-started-ago = 於 { $elapsed } 前開始
# The Stop button's tooltip for a task. $name is the task.
chat-activity-stop-tip = 停止「{ $name }」。目前這輪與其他任務會繼續執行。
# A failure of a request from the strip: the Harness can't do it.
chat-activity-failure-unsupported = 此代理程式執行工具不支援這項操作。
# A failure of a request from the strip: no Session is running.
chat-activity-failure-not-running = 工作階段未執行，無法送出要求。
# The popover's key hints, joined with dots; keep each short.
chat-activity-key-select = ↑↓ 選取
chat-activity-key-show-output = ↵ 顯示輸出
chat-activity-key-stop = ⌫ 停止
chat-activity-key-close = Esc 關閉
